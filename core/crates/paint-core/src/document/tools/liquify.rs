use super::*;
#[path = "liquify_field_history.rs"]
mod field_history;
#[path = "liquify_history_codec.rs"]
mod history_codec;
use field_history::FieldHistory;
const MAX_FIELD_TILES: usize = 8192;
const MAX_VISITS: usize = 8_000_000;
type Field = BTreeMap<TileCoord, Arc<Vec<[f32; 2]>>>;
#[derive(Clone, Debug)]
pub(super) struct LiquifyState {
    original: Layer,
    field: Field,
    cell: i64,
    sources: Arc<std::sync::Mutex<BTreeMap<TileCoord, paint_ops::SourceTile>>>,
    focus: bool,
    preview_source: Option<Arc<LiquifyPreviewSource>>,
    checkpoint: Option<Arc<Checkpoint>>,
    history: Arc<LocalHistory>,
}
#[derive(Clone, Debug)]
struct Checkpoint {
    layer: Layer,
    field: Field,
    cell: i64,
    action: crate::HistoryAction,
}
#[derive(Debug)]
struct LocalStep {
    pixels: Vec<TileChange>,
    fields: FieldHistory,
    cells: [i64; 2],
    action: crate::HistoryAction,
}
impl LocalStep {
    fn restore(&self, layer: &mut Layer, field: &mut Field, redo: bool) -> Result<()> {
        self.fields.restore(field, redo)?;
        for change in &self.pixels {
            let value = if redo { &change.after } else { &change.before };
            if let Some(tile) = value {
                layer.tiles.insert(change.coord, tile.clone());
            } else {
                layer.tiles.remove(&change.coord);
            }
        }
        Ok(())
    }
}
#[derive(Clone, Debug, Default)]
struct LocalHistory {
    undo: std::collections::VecDeque<Arc<LocalStep>>,
    redo: Vec<Arc<LocalStep>>,
    evicted: bool,
}
fn same_field(a: Option<&Arc<Vec<[f32; 2]>>>, b: Option<&Arc<Vec<[f32; 2]>>>) -> bool {
    match (a, b) {
        (None, None) => true,
        (Some(a), Some(b)) => Arc::ptr_eq(a, b) || a == b,
        _ => false,
    }
}

#[cfg(test)]
#[path = "tests/liquify_local_history_tests.rs"]
mod local_history_tests;
#[derive(Clone, Copy, Debug)]
pub struct LiquifyDab {
    /// 0 push, 1 bloat, 2 clockwise twirl, 3 reconstruct.
    pub tool: u32,
    pub radius: f32,
    pub strength: f32,
    pub density: f32,
    pub speed: f32,
    pub pressure_enabled: bool,
    pub from: InputPoint,
    pub to: InputPoint,
    pub elapsed_ms: f32,
}
impl LiquifyDab {
    pub fn validate(self) -> Result<()> {
        self.from.validate()?;
        self.to.validate()?;
        if self.tool > 3
            || !self.radius.is_finite()
            || !(0.5..=7500.).contains(&self.radius)
            || [self.strength, self.density, self.speed]
                .iter()
                .any(|v| !v.is_finite() || !(0.01..=1.).contains(v))
            || !self.elapsed_ms.is_finite()
            || !(0.0..=250.).contains(&self.elapsed_ms)
        {
            return Err(Error::InvalidArgument("liquify parameters"));
        }
        Ok(())
    }
}
fn coord(x: i64, y: i64) -> TileCoord {
    TileCoord::from_signed(x.div_euclid(64) as i32, y.div_euclid(64) as i32)
}
fn index(x: i64, y: i64) -> usize {
    (y.rem_euclid(64) * 64 + x.rem_euclid(64)) as usize
}
impl Document {
    pub fn liquify_active(&self) -> bool {
        self.liquify.is_some()
    }
    pub fn set_liquify_focus(&mut self, focus: bool) -> Result<()> {
        let state = self
            .liquify
            .as_mut()
            .ok_or(Error::InvalidArgument("no liquify transaction"))?;
        if state.focus != focus {
            state.focus = focus;
            self.dirty_all();
        }
        Ok(())
    }
    /// Display-only visibility overrides; document metadata and history remain unchanged.
    pub fn liquify_snapshot(&self) -> DocumentSnapshot {
        let mut snapshot = self.snapshot();
        if let Some(state) = self.liquify.as_ref().filter(|s| s.focus) {
            let mut id = state.original.id;
            if state.original.mask {
                id = state.original.parent;
            }
            let mut visible = BTreeSet::from([id]);
            let mut parent = id;
            while let Some(layer) = self.layer(parent) {
                if layer.parent == 0 {
                    break;
                }
                parent = layer.parent;
                visible.insert(parent);
            }
            for layer in &mut snapshot.layers {
                layer.properties.visible =
                    visible.contains(&layer.id) || layer.mask && visible.contains(&layer.parent);
            }
        }
        snapshot
    }
    pub fn begin_liquify(&mut self) -> Result<()> {
        self.begin_liquify_internal(true)
    }
    fn begin_liquify_internal(&mut self, warm: bool) -> Result<()> {
        self.idle()?;
        self.check_ancestors(
            self.active_layer,
            crate::LOCK_ALL | crate::LOCK_POSITION | crate::LOCK_TRANSPARENCY,
        )?;
        let original = self
            .layer(self.active_layer)
            .ok_or(Error::LayerNotFound(self.active_layer))?
            .clone();
        if original.is_image() {
            return Err(Error::InvalidArgument("rasterize image before liquify"));
        }
        if original.group || original.filter.is_some() {
            return Err(Error::InvalidArgument("liquify needs raster layer or mask"));
        }
        let mut state = LiquifyState {
            original,
            field: Field::new(),
            cell: 2,
            sources: Arc::default(),
            focus: false,
            preview_source: None,
            checkpoint: None,
            history: Arc::default(),
        };
        if warm {
            self.warm_liquify_sources(&mut state)?;
        }
        self.liquify = Some(state);
        Ok(())
    }
    fn restore_liquify_original(&mut self) -> Result<()> {
        let state = self
            .liquify
            .as_mut()
            .ok_or(Error::InvalidArgument("no liquify transaction"))?;
        let id = state.original.id;
        let original = state.original.clone();
        state.field.clear();
        let at = self.layer_index(id)?;
        self.layers[at] = original;
        self.dirty_all();
        Ok(())
    }
    pub fn reset_liquify(&mut self) -> Result<()> {
        self.end_liquify_stroke()?;
        self.begin_liquify_stroke()?;
        if let Some(state) = self.liquify.as_mut() {
            Arc::make_mut(state.checkpoint.as_mut().expect("checkpoint")).action =
                crate::HistoryAction::LiquifyReset;
        }
        self.restore_liquify_original()?;
        self.end_liquify_stroke()?;
        Ok(())
    }
    pub fn cancel_liquify(&mut self) -> Result<()> {
        self.restore_liquify_original()?;
        self.liquify = None;
        Ok(())
    }
    pub fn commit_liquify(&mut self) -> Result<bool> {
        self.end_liquify_stroke()?;
        let candidate = self.final_liquify_layer()?;
        let state = self
            .liquify
            .as_ref()
            .ok_or(Error::InvalidArgument("no liquify transaction"))?;
        let current = &candidate;
        let keys: BTreeSet<_> = current
            .tiles
            .keys()
            .chain(state.original.tiles.keys())
            .copied()
            .collect();
        let mut changes = Vec::new();
        let mut unchanged = Vec::new();
        for key in keys {
            let before = state.original.tiles.get(&key);
            let after = current.tiles.get(&key);
            let equal = match (before, after) {
                (None, None) => true,
                (Some(a), Some(b)) => {
                    Arc::ptr_eq(a, b) || a.try_pixels()?.as_ref() == b.try_pixels()?.as_ref()
                }
                (Some(tile), None) | (None, Some(tile)) => {
                    tile.try_pixels()?.iter().enumerate().all(|(i, p)| {
                        *p == state.original.default_pixel(
                            i64::from(key.signed_x()) * 64 + (i % 64) as i64,
                            i64::from(key.signed_y()) * 64 + (i / 64) as i64,
                        )
                    })
                }
            };
            if !equal {
                changes.push(TileChange {
                    coord: key,
                    before: before.cloned(),
                    after: after.cloned(),
                });
            } else {
                unchanged.push(key);
            }
        }
        let original = state.original.clone();
        let focused = state.focus;
        let changed = !changes.is_empty();
        if changed {
            self.progress_stage(ComputationPhase::History, 0);
            self.commit_with_action(
                Command::Stroke {
                    layer: original.id,
                    changes,
                },
                crate::HistoryAction::Liquify,
            )?;
        }
        let at = self.layer_index(original.id)?;
        self.layers[at] = candidate;
        for key in unchanged {
            if let Some(tile) = original.tiles.get(&key) {
                self.layers[at].tiles.insert(key, tile.clone());
            } else {
                self.layers[at].tiles.remove(&key);
            }
        }
        self.liquify = None;
        if focused || changed {
            self.dirty_all();
        }
        Ok(changed)
    }
    pub fn begin_liquify_stroke(&mut self) -> Result<()> {
        let state = self
            .liquify
            .as_ref()
            .ok_or(Error::InvalidArgument("no liquify transaction"))?;
        if state.checkpoint.is_some() {
            return Err(Error::Busy);
        }
        let layer = self
            .layer(state.original.id)
            .expect("liquify layer")
            .clone();
        let checkpoint = Checkpoint {
            layer,
            field: state.field.clone(),
            cell: state.cell,
            action: crate::HistoryAction::Liquify,
        };
        self.liquify.as_mut().expect("state").checkpoint = Some(Arc::new(checkpoint));
        Ok(())
    }
    pub fn end_liquify_stroke(&mut self) -> Result<bool> {
        let state = self
            .liquify
            .as_ref()
            .ok_or(Error::InvalidArgument("no liquify transaction"))?;
        let Some(before) = state.checkpoint.as_ref() else {
            return Ok(false);
        };
        let current = self.layer(state.original.id).expect("liquify layer");
        let keys: BTreeSet<_> = before
            .field
            .keys()
            .chain(state.field.keys())
            .copied()
            .collect();
        let changed: Vec<_> = keys
            .into_iter()
            .filter(|key| {
                before.cell != state.cell
                    || !same_field(before.field.get(key), state.field.get(key))
            })
            .collect();
        if changed.is_empty() {
            self.liquify.as_mut().expect("state").checkpoint = None;
            return Ok(false);
        }
        let pixel_keys: BTreeSet<_> = before
            .layer
            .tiles
            .keys()
            .chain(current.tiles.keys())
            .copied()
            .collect();
        let pixels = pixel_keys
            .iter()
            .filter(
                |key| match (before.layer.tiles.get(key), current.tiles.get(key)) {
                    (Some(a), Some(b)) => !Arc::ptr_eq(a, b),
                    (None, None) => false,
                    _ => true,
                },
            )
            .map(|key| TileChange {
                coord: *key,
                before: before.layer.tiles.get(key).cloned(),
                after: current.tiles.get(key).cloned(),
            })
            .collect();
        let fields = FieldHistory::capture(
            &changed,
            &before.field,
            &state.field,
            self.options.max_history_bytes / self.options.max_history_commands,
            self.storage(),
        )?;
        let step = Arc::new(LocalStep {
            cells: [before.cell, state.cell],
            pixels,
            fields,
            action: before.action,
        });
        let state = self.liquify.as_mut().expect("state");
        let history = Arc::make_mut(&mut state.history);
        history.redo.clear();
        history.undo.push_back(step);
        while history.undo.len() > self.options.max_history_commands
            || history
                .undo
                .iter()
                .map(|s| s.fields.disk_bytes())
                .sum::<u64>()
                > crate::history::MAX_DISK_HISTORY_BYTES
        {
            history.undo.pop_front();
            history.evicted = true;
        }
        state.checkpoint = None;
        Ok(true)
    }
    pub fn liquify_history_depth(&self) -> Option<(usize, usize)> {
        self.liquify
            .as_ref()
            .map(|s| (s.history.undo.len(), s.history.redo.len()))
    }
    pub fn liquify_history_actions(&self) -> Option<Vec<crate::HistoryAction>> {
        self.liquify.as_ref().map(|s| {
            std::iter::once(if s.history.evicted {
                crate::HistoryAction::Truncated
            } else {
                crate::HistoryAction::Initial
            })
            .chain(
                s.history
                    .undo
                    .iter()
                    .chain(s.history.redo.iter().rev())
                    .map(|step| step.action),
            )
            .collect()
        })
    }
    pub fn select_liquify_history(&mut self, depth: usize) -> Result<bool> {
        let state = self
            .liquify
            .as_ref()
            .ok_or(Error::InvalidArgument("no liquify transaction"))?;
        if state.checkpoint.is_some() {
            return Err(Error::Busy);
        }
        let undo = state.history.undo.len();
        let redo_count = state.history.redo.len();
        if depth > undo + redo_count {
            return Err(Error::InvalidArgument("liquify history depth"));
        }
        if depth == undo {
            return Ok(false);
        }
        let at = self.layer_index(state.original.id)?;
        let mut layer = self.layers[at].clone();
        let mut field = state.field.clone();
        let mut cell = state.cell;
        let redo = depth > undo;
        let count = depth.abs_diff(undo);
        // Apply every checked delta to one private candidate. No intermediate
        // map copies, cursor changes, revisions or dirty publications.
        for index in 0..count {
            let step = if redo {
                &state.history.redo[redo_count - index - 1]
            } else {
                &state.history.undo[undo - index - 1]
            };
            step.restore(&mut layer, &mut field, redo)?;
            cell = step.cells[usize::from(redo)];
        }
        let state = self.liquify.as_mut().expect("state");
        let history = Arc::make_mut(&mut state.history);
        for _ in 0..count {
            if redo {
                history
                    .undo
                    .push_back(history.redo.pop().expect("checked redo depth"));
            } else {
                history
                    .redo
                    .push(history.undo.pop_back().expect("checked undo depth"));
            }
        }
        state.field = field;
        state.cell = cell;
        self.layers[at] = layer;
        self.dirty_all();
        Ok(true)
    }
    pub fn undo_liquify(&mut self) -> Result<bool> {
        self.travel_liquify(false)
    }
    pub fn redo_liquify(&mut self) -> Result<bool> {
        self.travel_liquify(true)
    }
    fn travel_liquify(&mut self, redo: bool) -> Result<bool> {
        self.end_liquify_stroke()?;
        let state = self
            .liquify
            .as_ref()
            .ok_or(Error::InvalidArgument("no liquify transaction"))?;
        let step = if redo {
            state.history.redo.last()
        } else {
            state.history.undo.back()
        }
        .cloned();
        let Some(step) = step else { return Ok(false) };
        let mut field = state.field.clone();
        let at = self.layer_index(state.original.id)?;
        let mut layer = self.layers[at].clone();
        step.restore(&mut layer, &mut field, redo)?;
        self.layers[at] = layer;
        let state = self.liquify.as_mut().expect("state");
        state.field = field;
        state.cell = step.cells[usize::from(redo)];
        let history = Arc::make_mut(&mut state.history);
        if redo {
            history.redo.pop();
            history.undo.push_back(step);
        } else {
            history.undo.pop_back();
            history.redo.push(step);
        }
        self.dirty_all();
        Ok(true)
    }
    pub fn set_compute_executor(&mut self, executor: Arc<dyn paint_ops::Executor>) -> Result<()> {
        self.idle()?;
        self.compute = executor;
        Ok(())
    }
    pub fn compute_backend_name(&self) -> String {
        self.compute.name()
    }
    pub fn compute_executor(&self) -> Arc<dyn paint_ops::Executor> {
        self.compute.clone()
    }
    pub fn liquify_dab(&mut self, options: LiquifyDab) -> Result<bool> {
        self.elastic_liquify_dab(options)
    }
}
#[path = "liquify_operators.rs"]
mod operators;
#[path = "liquify_preview.rs"]
mod preview;
pub use preview::{LiquifyPreview, LiquifyPreviewSource};

#[cfg(test)]
#[path = "tests/liquify_operator_transaction_tests.rs"]
mod operator_transaction_tests;

#[cfg(test)]
#[path = "tests/liquify_history_select_tests.rs"]
mod history_select_tests;
