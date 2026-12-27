//! Integer translation previews share immutable pixels and the resident presentation mesh.
use super::*;

#[derive(Debug)]
pub(super) struct LayerMoveState {
    ids: Vec<LayerId>,
    baseline: Vec<(usize, crate::LayerAppearance)>,
    delta: (i32, i32),
    source: Option<Arc<ResidentPreviewSource>>,
}

impl Document {
    pub fn begin_layer_move(&mut self, id: LayerId, deferred: bool) -> Result<()> {
        self.begin_layer_moves(&[id], deferred)
    }

    fn layer_move_baseline(&self, ids: &[LayerId]) -> Result<Vec<(usize, crate::LayerAppearance)>> {
        let mut baseline = Vec::new();
        for id in self.batch_roots(ids)? {
            self.check_ancestors(id, crate::LOCK_POSITION | crate::LOCK_ALL)?;
            let at = self.layer_index(id)?;
            let range = if self.layers[at].group || self.mask_for(id).is_some() {
                self.subtree(id)?
            } else {
                at..at + 1
            };
            for i in range {
                let layer = &self.layers[i];
                if layer.mask && !layer.mask_linked && !ids.contains(&layer.id) {
                    continue;
                }
                self.check_ancestors(self.layers[i].id, crate::LOCK_POSITION | crate::LOCK_ALL)?;
                if !self.layers[i].group {
                    baseline.push((i, self.layers[i].appearance));
                }
            }
        }
        Ok(baseline)
    }

    pub fn begin_layer_moves(&mut self, ids: &[LayerId], deferred: bool) -> Result<()> {
        let source = if deferred {
            self.prepare_layer_move_source(ids)?
        } else {
            None
        };
        self.begin_layer_moves_with_source(ids, source)
    }

    /// Validate a possible resident move without starting the interactive transaction.
    pub fn prepare_layer_move_source(
        &self,
        ids: &[LayerId],
    ) -> Result<Option<Arc<ResidentPreviewSource>>> {
        self.idle()?;
        self.layer_move_baseline(ids)?;
        Ok(self.resident_move_source(ids))
    }

    /// Start from a source captured before BEGIN. Callers must bind it to the
    /// current generation, revision and target before crossing this boundary.
    pub fn begin_layer_moves_with_source(
        &mut self,
        ids: &[LayerId],
        source: Option<Arc<ResidentPreviewSource>>,
    ) -> Result<()> {
        self.idle()?;
        let baseline = self.layer_move_baseline(ids)?;
        self.layer_move = Some(LayerMoveState {
            ids: ids.to_vec(),
            baseline,
            delta: (0, 0),
            source,
        });
        self.dirty_all();
        Ok(())
    }

    pub fn layer_move_active(&self) -> bool {
        self.layer_move.is_some()
    }
    pub fn layer_move_deferred(&self) -> bool {
        self.layer_move.as_ref().is_some_and(|s| s.source.is_some())
    }

    /// Absolute delta from the captured baseline. Validation precedes every mutation.
    pub fn update_layer_move(&mut self, dx: i32, dy: i32) -> Result<()> {
        let state = self.layer_move.as_ref().ok_or(Error::Busy)?;
        if state.delta == (dx, dy) {
            return Ok(());
        }
        let changes = state
            .baseline
            .iter()
            .map(|&(i, appearance)| Ok((i, appearance.translated(dx, dy)?)))
            .collect::<Result<Vec<_>>>()?;
        for (i, appearance) in changes {
            self.layers[i].appearance = appearance;
        }
        self.layer_move.as_mut().expect("state").delta = (dx, dy);
        self.dirty_all();
        Ok(())
    }

    pub fn cancel_layer_move(&mut self) -> Result<()> {
        let state = self.layer_move.take().ok_or(Error::Busy)?;
        for (i, appearance) in state.baseline {
            self.layers[i].appearance = appearance;
        }
        self.dirty_all();
        Ok(())
    }

    /// Final coordinates are part of the barrier, even when previews were coalesced.
    pub fn commit_layer_move(&mut self, dx: i32, dy: i32) -> Result<()> {
        if let Err(error) = self.update_layer_move(dx, dy) {
            self.cancel_layer_move()?;
            return Err(error);
        }
        let state = self.layer_move.take().expect("state");
        for (i, appearance) in state.baseline {
            self.layers[i].appearance = appearance;
        }
        let result = self.move_layers(&state.ids, dx, dy);
        // A zero-distance completion still publishes a final frame for handoff.
        if dx == 0 && dy == 0 || result.is_err() {
            self.dirty_all();
        }
        result
    }

    /// Translate all normalized roots with one metadata-only history transaction.
    pub fn move_layers(&mut self, ids: &[LayerId], dx: i32, dy: i32) -> Result<()> {
        self.idle()?;
        let baseline = self.layer_move_baseline(ids)?;
        let changes = baseline
            .iter()
            .map(|&(i, a)| Ok((i, a.translated(dx, dy)?)))
            .collect::<Result<Vec<_>>>()?;
        if (dx == 0 && dy == 0) || changes.is_empty() {
            return Ok(());
        }
        let mut nodes = self.structure();
        for (i, a) in changes {
            nodes[i].appearance = a;
        }
        self.commit_structure_entry(nodes, crate::HistoryAction::MoveLayer)
    }

    /// Common resident packet: deformation uses a bounded grid, translation four vertices.
    pub fn resident_preview(&self) -> Option<ResidentPreview> {
        if let Some(state) = self.layer_move.as_ref() {
            let source = state.source.as_ref()?.clone();
            let mut vertices = Vec::with_capacity(4);
            for y in [0., self.height as f32] {
                for x in [0., self.width as f32] {
                    vertices.push([
                        x,
                        y,
                        (x - state.delta.0 as f32 - source.bounds[0] as f32)
                            / source.bounds[2] as f32,
                        (y - state.delta.1 as f32 - source.bounds[1] as f32)
                            / source.bounds[3] as f32,
                    ]);
                }
            }
            return Some(ResidentPreview {
                source,
                revision: self.revision,
                focus: false,
                forward: false,
                columns: 2,
                rows: 2,
                vertices,
            });
        }
        self.transform_preview().or_else(|| self.liquify_preview())
    }
}

#[cfg(test)]
#[path = "tests/layer_move_tests.rs"]
mod tests;

#[cfg(test)]
#[path = "tests/layer_move_compound_tests.rs"]
mod compound_tests;
