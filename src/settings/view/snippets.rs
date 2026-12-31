//! The snippets section: the selector of the location (the global folder, a project or
//! a folder the user added), the search, the tree of categories with their snippets, the
//! warnings of the files of the location, and the form of a snippet.
//!
//! The files are never shown: a category is a folder, a snippet lives in its own file
//! and the view only tells where it is put.

use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

use egui::{
    Align, Button, CollapsingHeader, Color32, ComboBox, Frame, Grid, Layout, Margin, TextEdit,
    TextStyle, Ui,
};

use super::marks::Marks;
use super::{BOX_MARGIN, Edits, FIELD_WIDTH, View, error_label, field_hint, warn_label};
use crate::i18n::{
    self, Lang, Msg, SettingsField as Field, SettingsMsg, SnippetHint, SnippetLabel, TerminalMsg,
    UiText,
};
use crate::renderer::egui_layer::text::{Style, Texts};
use crate::settings::link::{SNIPPET_EDITOR_GUIDE, SNIPPET_FORM_GUIDE};
use crate::settings::model::{Input, SettingsModel};
use crate::settings::search::Query;
use crate::settings::snippets::{
    Category, Draft, FolderError, NameProblem, ParamDraft, Root, RootKind, RootLabel, SnippetOp,
    categories, check_name, destinations, filter, folders_holding, root_labels,
};
use crate::snippets::compare_names;
use crate::snippets::tree::{Notice, Tree};

/// Width of the multi-line command field, in points.
const COMMAND_WIDTH: f32 = FIELD_WIDTH * 2.0;
/// Rows of the command field.
const COMMAND_ROWS: usize = 4;
/// Width of the label column of the snippet form, in points. Both grids of the form use it
/// so that their fields line up.
const FORM_LABEL_WIDTH: f32 = 150.0;
/// Widest the selector of the location grows, in points; a longer name is cut.
const SELECTOR_WIDTH: f32 = FIELD_WIDTH * 1.5;
/// Longest first line of a command shown under the name of a snippet, in characters.
const COMMAND_PREVIEW: usize = 80;

/// What a typed name is for.
#[derive(Debug, Clone, PartialEq)]
enum NameTarget {
    /// A category created in this folder.
    NewFolder(PathBuf),
    RenameFolder(PathBuf),
}

/// A name being typed, with its error.
#[derive(Debug)]
struct Naming {
    target: NameTarget,
    text: String,
    error: Option<NameProblem>,
    /// Whether the field still has to take the focus.
    focus: bool,
}

/// A category being moved, with the one picked as its new parent.
#[derive(Debug)]
struct Moving {
    folder: PathBuf,
    to: PathBuf,
}

/// A deletion waiting for its confirmation.
#[derive(Debug, Clone, PartialEq)]
enum Confirm {
    Folder(PathBuf),
    Snippet { file: PathBuf, name: String },
}

/// State of the section kept between frames.
#[derive(Debug, Default)]
pub struct SnippetsUi {
    /// The folder being typed in the field that adds one.
    pub(super) folder: String,
    pub(super) folder_error: Option<FolderError>,
    /// Whether the field adding a location is open.
    pub(super) adding: bool,
    /// The `dir` of the location shown; the first one when it is gone.
    pub(super) selected: Option<PathBuf>,
    /// Whether the location picked is the current directory: the one shown then follows
    /// the active pane, whatever `selected` says.
    pub(super) follow_current: bool,
    /// What is typed in the search field.
    pub(super) search: String,
    naming: Option<Naming>,
    moving: Option<Moving>,
    confirm: Option<Confirm>,
    /// The snippet form.
    pub(super) draft: Option<Draft>,
    pub(super) draft_error: Option<NameProblem>,
    /// The folder a new snippet is shown in: the category its button is in.
    anchor: Option<PathBuf>,
    /// The folders of the tree the user closed, kept when the section is left.
    pub(super) closed: BTreeSet<PathBuf>,
    /// What the user had before the search of the settings showed the snippets it finds,
    /// given back with it.
    before_search: Option<BeforeSearch>,
}

/// What a search of the settings changes in the section.
#[derive(Debug, Clone)]
struct BeforeSearch {
    selected: Option<PathBuf>,
    follow_current: bool,
    search: String,
    closed: BTreeSet<PathBuf>,
}

/// What the drawing of a location needs besides the state.
struct Ctx<'a> {
    lang: Lang,
    marks: &'a Marks,
    /// The location shown, with its whole tree.
    root: &'a Root,
    /// Whether a search reduces the tree: the categories are then all open.
    searching: bool,
}

impl SnippetsUi {
    /// Drops what is pending: a name, a move, a deletion, a form. The folders the user
    /// closed and the location shown stay.
    pub fn clear(&mut self) {
        self.give_back();
        let closed = std::mem::take(&mut self.closed);
        let selected = self.selected.take();
        let follow_current = self.follow_current;
        *self = Self {
            closed,
            selected,
            follow_current,
            ..Self::default()
        };
    }

    /// Whether a name, a move, a deletion or a form waits for the user.
    pub(super) fn pending(&self) -> bool {
        self.naming.is_some()
            || self.moving.is_some()
            || self.confirm.is_some()
            || self.draft.is_some()
    }

    /// Shows the snippets of `roots` whose name holds `query`: in the location shown, or
    /// else in the first one that has some, their folders open. What an earlier search
    /// changed is given back first.
    pub(super) fn adapt(&mut self, roots: &[Root], query: Option<&Query>) {
        self.give_back();
        let Some(query) = query else {
            return;
        };
        let holding = |root: &Root| {
            let folders = folders_holding(&root.tree, |name| query.found_in(name));
            (!folders.is_empty()).then(|| (root.dir.clone(), folders))
        };
        let shown = roots.get(self.shown_index(roots)).and_then(holding);
        let Some((dir, folders)) = shown.or_else(|| roots.iter().find_map(holding)) else {
            return;
        };
        self.before_search = Some(BeforeSearch {
            selected: self.selected.replace(dir),
            follow_current: std::mem::take(&mut self.follow_current),
            search: std::mem::take(&mut self.search),
            closed: self.closed.clone(),
        });
        self.closed.retain(|folder| !folders.contains(folder));
    }

    /// Gives back what the search of the settings changed.
    fn give_back(&mut self) {
        if let Some(before) = self.before_search.take() {
            self.selected = before.selected;
            self.follow_current = before.follow_current;
            self.search = before.search;
            self.closed = before.closed;
        }
    }

    /// The place in `roots` of the location shown.
    fn shown_index(&self, roots: &[Root]) -> usize {
        let found = if self.follow_current {
            roots.iter().position(|root| root.current)
        } else {
            self.selected
                .as_ref()
                .and_then(|dir| roots.iter().position(|root| &root.dir == dir))
        };
        found.unwrap_or(0)
    }

    /// Closes the folder `key` when open, opens it otherwise; a search of the settings
    /// gives it back so.
    pub(super) fn toggle(&mut self, key: &Path) {
        let open = self.closed.remove(key);
        if !open {
            self.closed.insert(key.to_path_buf());
        }
        if let Some(before) = &mut self.before_search {
            if open {
                before.closed.remove(key);
            } else {
                before.closed.insert(key.to_path_buf());
            }
        }
    }

    /// Dismisses what is pending, for `Escape`; `false` when nothing was.
    pub fn escape(&mut self) -> bool {
        let pending = self.pending();
        self.naming = None;
        self.moving = None;
        self.confirm = None;
        self.draft = None;
        self.draft_error = None;
        self.anchor = None;
        pending
    }

    fn start_naming(&mut self, target: NameTarget, text: String) {
        self.escape();
        self.naming = Some(Naming {
            target,
            text,
            error: None,
            focus: true,
        });
    }

    fn start_deleting(&mut self, confirm: Confirm) {
        self.escape();
        self.confirm = Some(confirm);
    }

    /// Opens the form of a new snippet, shown in `category`.
    pub(super) fn start_snippet(&mut self, category: PathBuf) {
        self.escape();
        self.anchor = Some(category.clone());
        self.draft = Some(Draft::new(category));
    }

    /// Opens the form of the snippet `name` of `file`, in `category`.
    fn start_editing(&mut self, file: &Path, category: &Path, snippet: &crate::snippets::Snippet) {
        self.escape();
        self.draft = Some(Draft::of(
            file.to_path_buf(),
            category.to_path_buf(),
            snippet,
        ));
    }

    /// Starts the move of `folder` into the first folder it can go to, if any.
    pub(super) fn start_moving(&mut self, root: &Root, folder: &Path) {
        if let Some(first) = destinations(&root.tree, folder).into_iter().next() {
            self.escape();
            self.moving = Some(Moving {
                folder: folder.to_path_buf(),
                to: first.path,
            });
        }
    }

    /// Takes the typed name: a valid one gives its operation, a refused one stays shown
    /// with its error. A rename to the same name changes nothing.
    fn confirm_naming(&mut self, edits: &mut Edits) {
        let Some(naming) = &mut self.naming else {
            return;
        };
        let (parent, current): (PathBuf, Option<&PathBuf>) = match &naming.target {
            NameTarget::NewFolder(parent) => (parent.clone(), None),
            NameTarget::RenameFolder(folder) => (parent_of(folder), Some(folder)),
        };
        match check_name(&parent, &naming.text, current.map(PathBuf::as_path)) {
            Ok(name) => {
                let unchanged = current.is_some_and(|path| {
                    path.file_name()
                        .is_some_and(|stem| stem.to_string_lossy() == name)
                });
                if !unchanged {
                    edits.snippet_ops.push(match &naming.target {
                        NameTarget::NewFolder(parent) => SnippetOp::CreateFolder {
                            parent: parent.clone(),
                            name,
                        },
                        NameTarget::RenameFolder(folder) => SnippetOp::RenameFolder {
                            folder: folder.clone(),
                            name,
                        },
                    });
                }
                self.naming = None;
            }
            Err(problem) => naming.error = Some(problem),
        }
    }

    /// Deletes what was confirmed.
    fn confirm_delete(&mut self, edits: &mut Edits) {
        edits
            .snippet_ops
            .extend(self.confirm.take().map(|target| match target {
                Confirm::Folder(folder) => SnippetOp::DeleteFolder(folder),
                Confirm::Snippet { file, name } => SnippetOp::DeleteSnippet { file, name },
            }));
    }

    /// The name field of a creation or a rename that `here` selects, with its buttons and
    /// its error; `Enter` confirms.
    fn naming_row(
        &mut self,
        ui: &mut Ui,
        lang: Lang,
        here: impl Fn(&NameTarget) -> bool,
        edits: &mut Edits,
    ) {
        let label = |msg: Msg| i18n::text(lang, &msg);
        let Some(naming) = self.naming.as_mut().filter(|naming| here(&naming.target)) else {
            return;
        };
        let (mut confirm, mut cancel) = (false, false);
        ui.horizontal(|ui| {
            ui.show_label(label(Msg::Settings(SettingsMsg::SnippetLabel(
                SnippetLabel::Name,
            ))));
            let response =
                ui.add(TextEdit::singleline(&mut naming.text).desired_width(FIELD_WIDTH));
            if std::mem::take(&mut naming.focus) {
                response.request_focus();
            }
            confirm =
                response.lost_focus() && ui.input(|input| input.key_pressed(egui::Key::Enter));
            confirm |= ui
                .show_button(label(Msg::Settings(SettingsMsg::Confirm)))
                .clicked();
            cancel = ui
                .show_button(label(Msg::Terminal(TerminalMsg::Cancel)))
                .clicked();
        });
        if let Some(problem) = naming.error {
            error_label(ui, label(name_msg(problem)));
        }
        if cancel {
            self.naming = None;
        } else if confirm {
            self.confirm_naming(edits);
        }
    }

    /// The choice of the new parent of the category `folder`, with its buttons.
    fn move_row(&mut self, ui: &mut Ui, cx: &Ctx, folder: &Path, edits: &mut Edits) {
        let label = |msg: Msg| i18n::text(cx.lang, &msg);
        let Some(moving) = self
            .moving
            .as_mut()
            .filter(|moving| moving.folder == folder)
        else {
            return;
        };
        let choices = destinations(&cx.root.tree, folder);
        let (mut confirm, mut cancel) = (false, false);
        ui.horizontal(|ui| {
            ui.show_label(label(Msg::Settings(SettingsMsg::SnippetsMove)));
            let selected = choices
                .iter()
                .find(|choice| choice.path == moving.to)
                .map(|choice| category_text(cx.lang, choice))
                .unwrap_or_default();
            ComboBox::from_id_salt(("snippet_move", folder))
                .width(FIELD_WIDTH)
                .selected_text(selected)
                .show_ui(ui, |ui| {
                    for choice in &choices {
                        let picked = ui.show_selectable(
                            choice.path == moving.to,
                            category_text(cx.lang, choice),
                        );
                        if picked.clicked() {
                            moving.to = choice.path.clone();
                        }
                    }
                });
            confirm = ui
                .show_button(label(Msg::Settings(SettingsMsg::Confirm)))
                .clicked();
            cancel = ui
                .show_button(label(Msg::Terminal(TerminalMsg::Cancel)))
                .clicked();
        });
        if confirm {
            edits.snippet_ops.push(SnippetOp::MoveFolder {
                folder: folder.to_path_buf(),
                parent: moving.to.clone(),
            });
            self.moving = None;
        } else if cancel {
            self.moving = None;
        }
    }

    /// The confirmation of the deletion that `here` selects.
    fn confirm_row(
        &mut self,
        ui: &mut Ui,
        lang: Lang,
        here: impl Fn(&Confirm) -> bool,
        name: &str,
        edits: &mut Edits,
    ) {
        let label = |msg: Msg| i18n::text(lang, &msg);
        if !self.confirm.as_ref().is_some_and(here) {
            return;
        }
        warn_label(
            ui,
            label(Msg::Settings(SettingsMsg::SnippetsConfirmDelete {
                name: name.to_owned(),
            })),
        );
        ui.horizontal(|ui| {
            if ui
                .show_button(label(Msg::Settings(SettingsMsg::Delete)))
                .clicked()
            {
                self.confirm_delete(edits);
            }
            if ui
                .show_button(label(Msg::Terminal(TerminalMsg::Cancel)))
                .clicked()
            {
                self.confirm = None;
            }
        });
    }

    /// The field adding a folder to `snippets.folders`, with what it accepts.
    fn add_folder_row(
        &mut self,
        ui: &mut Ui,
        lang: Lang,
        model: &SettingsModel,
        edits: &mut Edits,
    ) {
        let label = |msg: Msg| i18n::text(lang, &msg);
        ui.horizontal(|ui| {
            let response =
                ui.add(TextEdit::singleline(&mut self.folder).desired_width(FIELD_WIDTH));
            let enter =
                response.lost_focus() && ui.input(|input| input.key_pressed(egui::Key::Enter));
            if ui
                .show_button(label(Msg::Settings(SettingsMsg::Add)))
                .clicked()
                || enter
            {
                match model.add_snippet_folder(&self.folder) {
                    Ok(change) => {
                        edits.changes.extend(change);
                        self.folder.clear();
                        self.folder_error = None;
                        self.adding = false;
                    }
                    Err(error) => self.folder_error = Some(error),
                }
            }
        });
        ui.horizontal_wrapped(|ui| {
            ui.show_label(
                label(Msg::Settings(SettingsMsg::SnippetsAddFolderHint))
                    .weak()
                    .small(),
            );
            let more = label(Msg::Terminal(TerminalMsg::HelpLearnMore)).small();
            if ui.show_link(more).clicked() {
                edits.guide = Some(SNIPPET_EDITOR_GUIDE);
            }
        });
        if self.folder_error == Some(FolderError::Missing) {
            error_label(ui, label(Msg::Settings(SettingsMsg::SnippetsFolderMissing)));
        }
    }

    /// The location shown: the selector and the button adding one, then the path of the
    /// location, the field adding one when it is open, the search and the tree.
    fn location(
        &mut self,
        ui: &mut Ui,
        lang: Lang,
        model: &SettingsModel,
        marks: &Marks,
        edits: &mut Edits,
    ) {
        let label = |msg: Msg| i18n::text(lang, &msg);
        let roots = model.snippet_roots();
        let home = model.snippet_env().home.as_deref();
        let index = self.shown_index(roots);
        let labels = root_labels(roots);
        ui.horizontal(|ui| {
            if let Some(current) = labels.get(index) {
                let mut picked = index;
                // A long name is cut rather than pushing the button away.
                ui.scope(|ui| {
                    ui.set_max_width(SELECTOR_WIDTH);
                    ComboBox::from_id_salt("snippet_root")
                        .width(FIELD_WIDTH)
                        .truncate()
                        .selected_text(selected_root_text(ui, lang, current, home))
                        .show_ui(ui, |ui| {
                            for (at, root_label) in labels.iter().enumerate() {
                                let text = root_text(lang, root_label, home);
                                if ui.show_selectable(at == index, text).clicked() {
                                    picked = at;
                                }
                            }
                        });
                });
                if picked != index {
                    self.escape();
                    self.selected = Some(roots[picked].dir.clone());
                    self.follow_current = roots[picked].current;
                    if let Some(before) = &mut self.before_search {
                        before.selected.clone_from(&self.selected);
                        before.follow_current = self.follow_current;
                    }
                }
            }
            if ui
                .show_button(label(Msg::Settings(SettingsMsg::SnippetsAddFolder)))
                .clicked()
            {
                self.adding = !self.adding;
            }
        });
        if self.adding {
            ui.add_space(6.0);
            self.add_folder_row(ui, lang, model, edits);
        }
        let Some(root) = roots.get(index) else {
            return;
        };
        ui.add_space(6.0);
        ui.horizontal(|ui| {
            ui.show_label(UiText::user(shown_path(&root.base, home)).weak().small());
            if let Some(entry) = &root.configured
                && small_button(ui, label(Msg::Settings(SettingsMsg::Remove)))
            {
                edits.changes.push(model.remove_snippet_folder(entry));
            }
        });
        if root.current && !root.dir.is_dir() {
            ui.show_label(
                label(Msg::Settings(SettingsMsg::SnippetsCurrentPending))
                    .weak()
                    .small(),
            );
        }
        ui.add_space(12.0);
        if !root.dir.is_dir() && root.kind == RootKind::Folder {
            warn_label(ui, label(Msg::Settings(SettingsMsg::SnippetsFolderMissing)));
            return;
        }
        self.toolbar(ui, lang, root, edits);
        ui.add_space(6.0);
        let searching = self.draft.is_none() && !self.search.trim().is_empty();
        let shown = if searching {
            filter(&root.tree, &self.search)
        } else {
            root.tree.clone()
        };
        let cx = Ctx {
            lang,
            marks,
            root,
            searching,
        };
        self.tree(ui, &cx, &shown, edits);
        self.warnings(ui, &cx);
    }

    /// The search field and the buttons of the root.
    fn toolbar(&mut self, ui: &mut Ui, lang: Lang, root: &Root, edits: &mut Edits) {
        let label = |msg: Msg| i18n::text(lang, &msg);
        ui.horizontal_wrapped(|ui| {
            let typed = ui.add(
                TextEdit::singleline(&mut self.search)
                    .hint_text(label(Msg::Settings(SettingsMsg::SnippetsSearch)))
                    .desired_width(FIELD_WIDTH),
            );
            if typed.changed()
                && let Some(before) = &mut self.before_search
            {
                before.search.clone_from(&self.search);
            }
            if small_button(ui, label(Msg::Settings(SettingsMsg::SnippetsNewCategory))) {
                self.start_naming(NameTarget::NewFolder(root.tree.path.clone()), String::new());
            }
            if small_button(ui, label(Msg::Settings(SettingsMsg::SnippetsNewSnippet))) {
                self.start_snippet(root.tree.path.clone());
            }
        });
        let path = &root.tree.path;
        self.naming_row(
            ui,
            lang,
            |target| matches!(target, NameTarget::NewFolder(parent) if parent == path),
            edits,
        );
    }

    /// The tree of the location: its categories, then the snippets that are in none.
    fn tree(&mut self, ui: &mut Ui, cx: &Ctx, tree: &Tree, edits: &mut Edits) {
        for folder in &tree.folders {
            self.category(ui, cx, folder, edits);
        }
        self.uncategorized(ui, cx, tree, edits);
        if tree.is_empty() && self.draft.is_none() {
            ui.show_label(
                i18n::text(cx.lang, &Msg::Settings(SettingsMsg::SnippetsEmpty))
                    .weak()
                    .small(),
            );
        }
    }

    /// Whether the form of a new snippet is shown in the folder `path`.
    fn new_form_in(&self, path: &Path) -> bool {
        self.draft
            .as_ref()
            .is_some_and(|draft| draft.source.is_none())
            && self.anchor.as_deref() == Some(path)
    }

    /// The header of a group of the tree: open on its own while searching or while a new
    /// snippet is typed in it, otherwise as the user left it.
    fn group(
        &mut self,
        ui: &mut Ui,
        cx: &Ctx,
        title: UiText,
        key: &Path,
        forced: bool,
        body: impl FnOnce(&mut Self, &mut Ui),
    ) {
        let forced = cx.searching || forced;
        let open = forced || !self.closed.contains(key);
        let shown = CollapsingHeader::new(title)
            .id_salt(key)
            // The first time, without unfolding.
            .default_open(open)
            .open(Some(open))
            .show(ui, |ui| body(self, ui));
        cx.marks.folding(open, shown.openness);
        if !forced && shown.header_response.clicked() {
            self.toggle(key);
            ui.ctx().request_repaint();
        }
    }

    /// A category: its buttons, its subcategories, then its snippets.
    fn category(&mut self, ui: &mut Ui, cx: &Ctx, tree: &Tree, edits: &mut Edits) {
        let forced = self.new_form_in(&tree.path);
        self.group(
            ui,
            cx,
            UiText::user(file_name(&tree.path)),
            &tree.path,
            forced,
            |this, ui| {
                this.category_actions(ui, cx, tree, edits);
                for folder in &tree.folders {
                    this.category(ui, cx, folder, edits);
                }
                this.snippet_rows(ui, cx, tree, edits);
                if this.new_form_in(&tree.path) {
                    this.form(ui, cx, edits);
                }
            },
        );
    }

    /// The snippets that are in no category: under their own header, which is there as
    /// soon as one exists or a new one is typed.
    fn uncategorized(&mut self, ui: &mut Ui, cx: &Ctx, tree: &Tree, edits: &mut Edits) {
        let forced = self.new_form_in(&tree.path);
        if tree.files.is_empty() && !forced {
            return;
        }
        let key = ("snippets_root", &tree.path);
        ui.push_id(key, |ui| {
            self.group(
                ui,
                cx,
                i18n::text(cx.lang, &Msg::Settings(SettingsMsg::SnippetsNoCategory)),
                &tree.path,
                forced,
                |this, ui| {
                    this.snippet_rows(ui, cx, tree, edits);
                    if this.new_form_in(&tree.path) {
                        this.form(ui, cx, edits);
                    }
                },
            );
        });
    }

    /// The buttons of a category, then its naming row, its move and its confirmation.
    fn category_actions(&mut self, ui: &mut Ui, cx: &Ctx, tree: &Tree, edits: &mut Edits) {
        let label = |msg: Msg| i18n::text(cx.lang, &msg);
        let path = &tree.path;
        ui.horizontal_wrapped(|ui| {
            if small_button(ui, label(Msg::Settings(SettingsMsg::SnippetsNewSnippet))) {
                self.start_snippet(path.clone());
            }
            if small_button(ui, label(Msg::Settings(SettingsMsg::SnippetsSubcategory))) {
                self.start_naming(NameTarget::NewFolder(path.clone()), String::new());
            }
            if small_button(ui, label(Msg::Settings(SettingsMsg::Rename))) {
                self.start_naming(NameTarget::RenameFolder(path.clone()), file_name(path));
            }
            if !destinations(&cx.root.tree, path).is_empty()
                && small_button(ui, label(Msg::Settings(SettingsMsg::SnippetsMove)))
            {
                self.start_moving(cx.root, path);
            }
            if small_button(ui, label(Msg::Settings(SettingsMsg::Delete))) {
                self.start_deleting(Confirm::Folder(path.clone()));
            }
        });
        self.naming_row(
            ui,
            cx.lang,
            |target| {
                matches!(
                    target,
                    NameTarget::NewFolder(p) | NameTarget::RenameFolder(p) if p == path
                )
            },
            edits,
        );
        self.move_row(ui, cx, path, edits);
        self.confirm_row(
            ui,
            cx.lang,
            |c| *c == Confirm::Folder(path.clone()),
            &file_name(path),
            edits,
        );
    }

    /// The snippets of the files of a folder: a name with the start of its command, and
    /// the buttons; the one being edited shows its form instead.
    fn snippet_rows(&mut self, ui: &mut Ui, cx: &Ctx, tree: &Tree, edits: &mut Edits) {
        let label = |msg: Msg| i18n::text(cx.lang, &msg);
        let mut rows: Vec<_> = tree
            .files
            .iter()
            .flat_map(|file| file.snippets.iter().map(move |snippet| (file, snippet)))
            .collect();
        rows.sort_by(|(_, a), (_, b)| compare_names(&a.name, &b.name));
        for (file, snippet) in rows {
            let editing = self.draft.as_ref().is_some_and(|draft| {
                draft.source.as_ref() == Some(&file.path)
                    && draft.current.as_deref() == Some(&snippet.name)
            });
            if editing {
                self.form(ui, cx, edits);
                continue;
            }
            ui.push_id((&file.path, &snippet.name), |ui| {
                ui.separator();
                ui.horizontal(|ui| {
                    ui.vertical(|ui| {
                        let name = cx.marks.text(UiText::user(&snippet.name));
                        cx.marks.label(ui, name);
                        let line = preview(&snippet.command);
                        if !line.is_empty() {
                            ui.show_label(UiText::user(line).weak().small());
                        }
                    });
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        if small_button(ui, label(Msg::Settings(SettingsMsg::Delete))) {
                            self.start_deleting(Confirm::Snippet {
                                file: file.path.clone(),
                                name: snippet.name.clone(),
                            });
                        }
                        if small_button(ui, label(Msg::Settings(SettingsMsg::Edit))) {
                            self.start_editing(&file.path, &tree.path, snippet);
                        }
                    });
                });
                let wanted = Confirm::Snippet {
                    file: file.path.clone(),
                    name: snippet.name.clone(),
                };
                self.confirm_row(ui, cx.lang, |c| *c == wanted, &snippet.name, edits);
            });
        }
    }

    /// What is wrong in the files of the location, one line each with the path of the
    /// file: the only place a file name is shown, as a file that cannot be read has no
    /// snippet to show.
    fn warnings(&self, ui: &mut Ui, cx: &Ctx) {
        let mut found = Vec::new();
        collect_notices(&cx.root.tree, &mut found);
        if found.is_empty() {
            return;
        }
        ui.add_space(12.0);
        ui.show_label(i18n::text(cx.lang, &Msg::Settings(SettingsMsg::SnippetsWarnings)).strong());
        for (path, notice) in found {
            let shown = path.strip_prefix(&cx.root.dir).unwrap_or(path);
            let text = format!(
                "{}: {}",
                shown.display(),
                notice_text(cx.lang, notice).into_string()
            );
            if notice.is_error() {
                error_label(ui, UiText::user(text));
            } else {
                warn_label(ui, UiText::user(text));
            }
        }
    }

    /// The form of the snippet being edited.
    #[expect(clippy::too_many_lines, reason = "egui layout of one form")]
    fn form(&mut self, ui: &mut Ui, cx: &Ctx, edits: &mut Edits) {
        let lang = cx.lang;
        let label = |msg: Msg| i18n::text(lang, &msg);
        let field = |kind: SnippetLabel| label(Msg::Settings(SettingsMsg::SnippetLabel(kind)));
        let Some(mut draft) = self.draft.take() else {
            return;
        };
        let error = self.draft_error;
        let choices = categories(&cx.root.tree);
        let (mut save, mut cancel) = (false, false);
        Frame::group(ui.style())
            .inner_margin(Margin::same(BOX_MARGIN))
            .show(ui, |ui| {
                ui.set_width(ui.available_width());
                Grid::new("snippet_form")
                    .num_columns(2)
                    .min_col_width(FORM_LABEL_WIDTH)
                    .spacing([16.0, 6.0])
                    .show(ui, |ui| {
                        ui.show_label(field(SnippetLabel::Name));
                        ui.vertical(|ui| {
                            ui.add(
                                TextEdit::singleline(&mut draft.name).desired_width(FIELD_WIDTH),
                            );
                            hint(ui, lang, SnippetHint::Name);
                        });
                        ui.end_row();
                        ui.show_label(field(SnippetLabel::Category));
                        let selected = choices
                            .iter()
                            .find(|choice| choice.path == draft.category)
                            .map(|choice| category_text(lang, choice))
                            .unwrap_or_default();
                        ComboBox::from_id_salt("snippet_form_category")
                            .width(FIELD_WIDTH)
                            .selected_text(selected)
                            .show_ui(ui, |ui| {
                                for choice in &choices {
                                    let text = category_text(lang, choice);
                                    let picked =
                                        ui.show_selectable(choice.path == draft.category, text);
                                    if picked.clicked() {
                                        draft.category = choice.path.clone();
                                    }
                                }
                            });
                        ui.end_row();
                        ui.show_label(field(SnippetLabel::Command));
                        ui.vertical(|ui| {
                            let command = ui.add(
                                TextEdit::multiline(&mut draft.command)
                                    .font(TextStyle::Monospace)
                                    .desired_rows(COMMAND_ROWS)
                                    .desired_width(COMMAND_WIDTH),
                            );
                            if command.changed() {
                                draft.sync_params();
                            }
                            hint(ui, lang, SnippetHint::Command);
                        });
                        ui.end_row();
                        ui.show_label(field(SnippetLabel::Description));
                        ui.vertical(|ui| {
                            ui.add(
                                TextEdit::singleline(&mut draft.description)
                                    .desired_width(FIELD_WIDTH),
                            );
                            hint(ui, lang, SnippetHint::Description);
                        });
                        ui.end_row();
                    });
                ui.add_space(6.0);
                ui.show_label(field(SnippetLabel::Params).strong());
                if draft.params.is_empty() {
                    ui.show_label(
                        label(Msg::Settings(SettingsMsg::SnippetParamsHint))
                            .weak()
                            .small(),
                    );
                } else {
                    hint(ui, lang, SnippetHint::Params);
                    params_grid(ui, lang, &mut draft.params);
                }
                ui.add_space(6.0);
                CollapsingHeader::new(label(Msg::Settings(SettingsMsg::SnippetsAdvanced)))
                    .id_salt("snippet_form_advanced")
                    .default_open(false)
                    .show_unindented(ui, |ui| advanced_fields(ui, lang, &mut draft));
                if let Some(problem) = error {
                    ui.add_space(4.0);
                    error_label(ui, label(name_msg(problem)));
                }
                ui.add_space(6.0);
                ui.horizontal(|ui| {
                    save = ui
                        .show_button(label(Msg::Settings(SettingsMsg::SnippetSave)))
                        .clicked();
                    cancel = ui
                        .show_button(label(Msg::Terminal(TerminalMsg::Cancel)))
                        .clicked();
                    let more = label(Msg::Terminal(TerminalMsg::HelpLearnMore)).small();
                    if ui.show_link(more).clicked() {
                        edits.guide = Some(SNIPPET_FORM_GUIDE);
                    }
                });
            });
        if cancel {
            self.draft_error = None;
            self.anchor = None;
            return;
        }
        if save {
            match draft.op(&cx.root.tree) {
                Ok(op) => {
                    edits.snippet_ops.push(op);
                    self.draft_error = None;
                    self.anchor = None;
                    return;
                }
                Err(problem) => self.draft_error = Some(problem),
            }
        }
        self.draft = Some(draft);
    }
}

/// The optional fields of the form: tags, then author, URL and e-mail.
fn advanced_fields(ui: &mut Ui, lang: Lang, draft: &mut Draft) {
    let field =
        |kind: SnippetLabel| i18n::text(lang, &Msg::Settings(SettingsMsg::SnippetLabel(kind)));
    Grid::new("snippet_form_advanced_fields")
        .num_columns(2)
        .min_col_width(FORM_LABEL_WIDTH)
        .spacing([16.0, 6.0])
        .show(ui, |ui| {
            ui.show_label(field(SnippetLabel::Tags));
            ui.vertical(|ui| {
                ui.add(TextEdit::singleline(&mut draft.tags).desired_width(FIELD_WIDTH));
                hint(ui, lang, SnippetHint::Tags);
            });
            ui.end_row();
            for (kind, text) in [
                (SnippetLabel::Author, &mut draft.author),
                (SnippetLabel::Url, &mut draft.url),
                (SnippetLabel::Mail, &mut draft.mail),
            ] {
                ui.show_label(field(kind));
                ui.vertical(|ui| {
                    ui.add(TextEdit::singleline(text).desired_width(FIELD_WIDTH));
                    if kind == SnippetLabel::Mail {
                        hint(ui, lang, SnippetHint::Credits);
                    }
                });
                ui.end_row();
            }
        });
}

/// A short help under a field of the form.
fn hint(ui: &mut Ui, lang: Lang, hint: SnippetHint) {
    ui.show_label(
        i18n::text(lang, &Msg::Settings(SettingsMsg::SnippetHint(hint)))
            .weak()
            .small(),
    );
}

/// The parameters of the form: each with its default and its help.
fn params_grid(ui: &mut Ui, lang: Lang, params: &mut [ParamDraft]) {
    let label = |msg: Msg| i18n::text(lang, &msg);
    Grid::new("snippet_params")
        .num_columns(3)
        .spacing([16.0, 6.0])
        .show(ui, |ui| {
            ui.show_label(UiText::default());
            ui.show_label(
                label(Msg::Settings(SettingsMsg::SnippetLabel(
                    SnippetLabel::ParamDefault,
                )))
                .weak()
                .small(),
            );
            ui.show_label(
                label(Msg::Settings(SettingsMsg::SnippetLabel(
                    SnippetLabel::ParamHelp,
                )))
                .weak()
                .small(),
            );
            ui.end_row();
            for param in params {
                ui.show_label(UiText::user(&param.name));
                ui.add(TextEdit::singleline(&mut param.default).desired_width(FIELD_WIDTH * 0.6));
                ui.add(TextEdit::singleline(&mut param.help).desired_width(FIELD_WIDTH));
                ui.end_row();
            }
        });
}

impl View {
    /// The snippets section: the switch of the project folders above the rest, then the
    /// location shown with its tree.
    pub(super) fn snippets_section(
        &mut self,
        ui: &mut Ui,
        lang: Lang,
        model: &SettingsModel,
        edits: &mut Edits,
    ) {
        let field = Field::SnippetsProject;
        let mut on = model.on(field);
        let text = self.marks.field(lang, field).strong();
        if self.marks.checkbox(ui, &mut on, text).changed() {
            self.write_input(model, field, Input::Toggle(on), &mut edits.changes);
        }
        ui.indent("snippets_project_hint", |ui| {
            field_hint(ui, &self.marks, lang, field, Some(&mut edits.help))
        });
        ui.add_space(12.0);
        self.snippets.location(ui, lang, model, &self.marks, edits);
    }
}

fn small_button(ui: &mut Ui, text: UiText) -> bool {
    ui.add(Button::new(text).small()).clicked()
}

fn name_msg(problem: NameProblem) -> Msg {
    match problem {
        NameProblem::Invalid => Msg::Settings(SettingsMsg::SnippetsNameInvalid),
        NameProblem::Taken => Msg::Settings(SettingsMsg::SnippetsNameTaken),
    }
}

/// The name of a location in the selector; the path tells two of the same name apart.
fn root_text(lang: Lang, label: &RootLabel, home: Option<&Path>) -> UiText {
    if label.current
        && let Some(path) = &label.path
    {
        return i18n::text(
            lang,
            &Msg::Settings(SettingsMsg::SnippetsCurrentRoot {
                path: shown_path(path, home),
            }),
        );
    }
    let text = match label.kind {
        RootKind::Global => i18n::text(lang, &Msg::Settings(SettingsMsg::SnippetsGlobalRoot)),
        RootKind::Project => i18n::text(
            lang,
            &Msg::Settings(SettingsMsg::SnippetsProjectRoot {
                name: label.name.clone(),
            }),
        ),
        // A folder added by the user is named by its folder.
        RootKind::Folder => UiText::user(label.name.clone()),
    };
    match &label.path {
        Some(path) => UiText::user(format!(
            "{} ({})",
            text.into_string(),
            shown_path(path, home)
        )),
        None => text,
    }
}

/// The text of the closed selector: the path of the current folder is cut at its start,
/// so the name of the folder stays readable.
fn selected_root_text(ui: &Ui, lang: Lang, label: &RootLabel, home: Option<&Path>) -> UiText {
    let Some(path) = label.path.as_deref().filter(|_| label.current) else {
        return root_text(lang, label, home);
    };
    let spacing = ui.spacing();
    let room =
        SELECTOR_WIDTH - 2.0 * spacing.button_padding.x - spacing.icon_width - spacing.icon_spacing;
    let font = TextStyle::Button.resolve(ui.style());
    let entry = |path: String| {
        i18n::text(
            lang,
            &Msg::Settings(SettingsMsg::SnippetsCurrentRoot { path }),
        )
    };
    let path = cut_start(&shown_path(path, home), |candidate| {
        let text = entry(candidate.to_owned()).into_string();
        let galley = ui
            .painter()
            .layout_no_wrap(text, font.clone(), Color32::PLACEHOLDER);
        galley.size().x <= room
    });
    entry(path)
}

/// `path` as it is when it `fits`, otherwise its longest end which does, after an
/// ellipsis: whole folders first, then the characters of the last one.
fn cut_start(path: &str, fits: impl Fn(&str) -> bool) -> String {
    if fits(path) {
        return path.to_owned();
    }
    let folders = path.match_indices(std::path::MAIN_SEPARATOR);
    let characters = path.char_indices();
    folders
        .map(|(at, _)| at)
        .chain(characters.map(|(at, _)| at))
        .filter(|at| *at > 0)
        .map(|at| format!("\u{2026}{}", &path[at..]))
        .find(|candidate| fits(candidate))
        .unwrap_or_else(|| "\u{2026}".to_owned())
}

/// A category in a list: its path from the root, or "no category" for the root.
fn category_text(lang: Lang, category: &Category) -> UiText {
    if category.names.is_empty() {
        i18n::text(lang, &Msg::Settings(SettingsMsg::SnippetsNoCategory))
    } else {
        UiText::user(category.label())
    }
}

/// The first line of a command, cut when it is long.
fn preview(command: &str) -> String {
    let line = command.lines().next().unwrap_or_default().trim();
    if line.chars().count() > COMMAND_PREVIEW {
        let cut: String = line.chars().take(COMMAND_PREVIEW).collect();
        format!("{cut}…")
    } else {
        line.to_owned()
    }
}

/// The notices of the files of `tree` with the path of their file.
fn collect_notices<'a>(tree: &'a Tree, out: &mut Vec<(&'a Path, &'a Notice)>) {
    for file in &tree.files {
        out.extend(
            file.notices
                .iter()
                .map(|notice| (file.path.as_path(), notice)),
        );
    }
    for folder in &tree.folders {
        collect_notices(folder, out);
    }
}

fn notice_text(lang: Lang, notice: &Notice) -> UiText {
    match notice {
        Notice::Problem(problem) => UiText::user(problem.to_string()),
        Notice::Duplicate(name) => i18n::text(
            lang,
            &Msg::Settings(SettingsMsg::SnippetNoticeDuplicate { name: name.clone() }),
        ),
        Notice::UnusedParam { snippet, param } => i18n::text(
            lang,
            &Msg::Settings(SettingsMsg::SnippetNoticeUnused {
                snippet: snippet.clone(),
                param: param.clone(),
            }),
        ),
    }
}

fn parent_of(path: &Path) -> PathBuf {
    path.parent().map(Path::to_path_buf).unwrap_or_default()
}

fn file_name(path: &Path) -> String {
    path.file_name()
        .map(|name| name.to_string_lossy().into_owned())
        .unwrap_or_default()
}

/// `path` with the home folder written `~`.
pub(super) fn shown_path(path: &Path, home: Option<&Path>) -> String {
    match home.and_then(|home| path.strip_prefix(home).ok()) {
        Some(rest) if rest.as_os_str().is_empty() => "~".to_owned(),
        Some(rest) => format!("~/{}", rest.display()),
        None => path.display().to_string(),
    }
}

#[cfg(test)]
mod tests;
