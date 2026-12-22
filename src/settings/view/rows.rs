//! The rows of a table editing a list of the file, one row per entry: a row being typed
//! is kept until it can be written.

use std::ops::{Deref, DerefMut};

use crate::i18n::Msg;
use crate::settings::model::{Change, SettingsModel};

/// What a row holds as typed, and the list it is an entry of.
pub(super) trait TableRow: Default {
    /// An entry of the list in the file.
    type Item: Clone + PartialEq + std::fmt::Debug;

    /// The row showing `item`.
    fn from_item(item: &Self::Item) -> Self;
    /// The entry typed, or what keeps it from being written.
    fn parse(&self) -> Result<Self::Item, Msg>;
    /// Whether nothing is typed yet.
    fn is_blank(&self) -> bool;
    /// The change writing `items`, `None` when they are the ones of the file.
    fn write(model: &SettingsModel, items: &[Self::Item]) -> Option<Change>;
}

#[derive(Debug)]
pub(super) struct Row<R: TableRow> {
    /// Keeps the widgets of the row apart when rows are removed.
    pub(super) id: u64,
    fields: R,
    /// The last valid entry of the row, the one in the file; `None` for a row never
    /// written.
    saved: Option<R::Item>,
}

impl<R: TableRow> Deref for Row<R> {
    type Target = R;

    fn deref(&self) -> &R {
        &self.fields
    }
}

impl<R: TableRow> DerefMut for Row<R> {
    fn deref_mut(&mut self) -> &mut R {
        &mut self.fields
    }
}

#[derive(Debug)]
pub(super) struct Rows<R: TableRow> {
    pub(super) rows: Vec<Row<R>>,
    /// The entries of the file the rows were last matched with.
    seen: Option<Vec<R::Item>>,
    /// The entries last asked to be written: their reload keeps the rows as typed.
    pending: Option<Vec<R::Item>>,
    next_id: u64,
}

impl<R: TableRow> Default for Rows<R> {
    fn default() -> Self {
        Self {
            rows: Vec::new(),
            seen: None,
            pending: None,
            next_id: 0,
        }
    }
}

impl<R: TableRow> Rows<R> {
    /// Matches the rows with `items`, the ones of the file: an outside change rebuilds
    /// them, keeping those never written.
    pub(super) fn sync(&mut self, items: &[R::Item]) {
        if self.seen.as_deref() == Some(items) {
            return;
        }
        if self.pending.take().as_deref() != Some(items) {
            let unsaved: Vec<Row<R>> = self
                .rows
                .drain(..)
                .filter(|row| row.saved.is_none())
                .collect();
            for item in items {
                self.push(R::from_item(item), Some(item.clone()));
            }
            self.rows.extend(unsaved);
        }
        self.seen = Some(items.to_vec());
    }

    pub(super) fn add(&mut self) {
        self.push(R::default(), None);
    }

    fn push(&mut self, fields: R, saved: Option<R::Item>) {
        self.rows.push(Row {
            id: self.next_id,
            fields,
            saved,
        });
        self.next_id += 1;
    }

    /// The change writing the rows: a row that cannot be written keeps its entry of the
    /// file, or is left out when it has none.
    pub(super) fn commit(&mut self, model: &SettingsModel) -> Option<Change> {
        for row in &mut self.rows {
            if let Ok(item) = row.fields.parse() {
                row.saved = Some(item);
            }
        }
        let items: Vec<R::Item> = self.rows.iter().filter_map(|r| r.saved.clone()).collect();
        let change = R::write(model, &items)?;
        self.pending = Some(items);
        Some(change)
    }
}
