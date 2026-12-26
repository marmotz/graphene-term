//! The frame of each pane drawn last, kept to be drawn again while the pane is
//! unchanged: a redraw caused by one pane does not capture the others again.

use std::collections::HashMap;
use std::hash::Hash;

use crate::renderer::frame::Frame;

/// Frames by pane, each with the key of what it was captured from.
pub struct FrameCache<Id, Key> {
    entries: HashMap<Id, (Option<Key>, Frame)>,
}

impl<Id, Key> Default for FrameCache<Id, Key> {
    fn default() -> Self {
        Self {
            entries: HashMap::new(),
        }
    }
}

impl<Id: Copy + Eq + Hash, Key: PartialEq> FrameCache<Id, Key> {
    /// Keeps the frame of `id` when it was captured with `key`, otherwise replaces it
    /// with `capture()`. A `None` key always captures: the frame depends on something
    /// the key cannot hold (an animation). Returns whether it captured.
    pub fn update(&mut self, id: Id, key: Option<Key>, capture: impl FnOnce() -> Frame) -> bool {
        if let Some((Some(cached), _)) = self.entries.get(&id)
            && key.as_ref() == Some(cached)
        {
            return false;
        }
        self.entries.insert(id, (key, capture()));
        true
    }

    /// The frame of `id` set by the last [`Self::update`].
    pub fn get(&self, id: Id) -> Option<&Frame> {
        self.entries.get(&id).map(|(_, frame)| frame)
    }

    /// Drops the frames of the panes `keep` rejects.
    pub fn retain(&mut self, mut keep: impl FnMut(Id) -> bool) {
        self.entries.retain(|id, _| keep(*id));
    }
}

#[cfg(test)]
mod tests;
