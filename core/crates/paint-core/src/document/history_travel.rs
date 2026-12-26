//! Travel privately across retained commands; publish only the final document.
use super::*;

impl Document {
    /// Depth is relative to the retained boundary, including a truncated boundary.
    /// Pixel pages stay shared. Only one command is decoded at a time.
    pub fn select_history(&mut self, depth: usize) -> Result<bool> {
        self.idle()?;
        let (undo, redo) = self.history_depth();
        if depth > undo + redo {
            return Err(Error::InvalidArgument("history depth"));
        }
        if depth == undo {
            return Ok(false);
        }
        let size = (self.width, self.height, self.dpi);
        let layers = self.layers.clone();
        let selection = self.selection.clone();
        let active = self.active_layer;
        let revision = self.revision;
        let dirty = self.dirty.clone();
        let forward = depth > undo;
        let steps = depth.abs_diff(undo);
        let mut verified = crate::history::HistoryVerification::default();
        // Leave both history stacks intact until every payload has been checked.
        for index in 0..steps {
            let stored = if forward {
                &self.history.redo[redo - 1 - index]
            } else {
                &self.history.undo[undo - 1 - index]
            };
            let command = match stored.materialize_verified_in(Some(&self.pool), &mut verified) {
                Ok(command) => command,
                Err(error) => {
                    (self.width, self.height, self.dpi) = size;
                    self.layers = layers;
                    self.selection = selection;
                    self.selection_cache.clear();
                    self.active_layer = active;
                    self.revision = revision;
                    self.dirty = dirty;
                    return Err(error);
                }
            };
            self.apply_history(&command, forward);
        }
        for _ in 0..steps {
            if forward {
                let stored = self.history.redo.pop().expect("validated history depth");
                self.history.undo.push_back(stored);
            } else {
                let stored = self
                    .history
                    .undo
                    .pop_back()
                    .expect("validated history depth");
                self.history.redo.push(stored);
            }
        }
        // apply_history accumulated the correct dirty union, including selection-only.
        self.revision = revision.saturating_add(1);
        Ok(true)
    }
}

#[cfg(test)]
#[path = "tests/history_travel_tests.rs"]
mod tests;

#[cfg(test)]
#[path = "tests/history_travel_transform_tests.rs"]
mod transform_tests;
