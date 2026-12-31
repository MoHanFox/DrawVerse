//! Immutable presentation data. No colour sampling is performed while dragging.
use super::*;
use std::sync::atomic::{AtomicU64, Ordering};

static NEXT_SOURCE: AtomicU64 = AtomicU64::new(1);

#[cfg(test)]
#[path = "resident_identity_mask_tests.rs"]
mod identity_mask_tests;

#[derive(Clone, Debug)]
pub struct LiquifyPreviewSource {
    pub id: u64,
    /// Fixed destination-space coverage for selected liquify presentation.
    pub selected: bool,
    /// Canvas-space rectangle including off-canvas source pixels and transparent padding.
    pub bounds: [i32; 4],
    pub image: DocumentSnapshot,
    pub below: DocumentSnapshot,
    pub above: DocumentSnapshot,
}

#[derive(Clone, Debug)]
pub struct LiquifyPreview {
    pub source: Arc<LiquifyPreviewSource>,
    pub revision: u64,
    pub focus: bool,
    /// Forward source mesh, captured before full-document linear compositing.
    pub forward: bool,
    pub columns: u32,
    pub rows: u32,
    /// Regular destination positions and inverse source UVs: x, y, u, v.
    pub vertices: Vec<[f32; 4]>,
}

pub(super) fn source_bounds(layer: &Layer) -> [i64; 4] {
    let mut rect = [0, 0, i64::from(layer.white.0), i64::from(layer.white.1)];
    for key in layer.tiles.keys() {
        let x = i64::from(key.signed_x()) * 64;
        let y = i64::from(key.signed_y()) * 64;
        rect = [
            rect[0].min(x),
            rect[1].min(y),
            rect[2].max(x + 64),
            rect[3].max(y + 64),
        ];
    }
    rect
}

impl Document {
    // Mask RGB/fill do not define coverage: all compositors use
    // 1 - alpha * opacity. These cases are identity everywhere, even off canvas
    // or when liquify focus makes a hidden mask visible for presentation.
    fn resident_mask_is_identity(layer: &Layer) -> bool {
        layer.mask
            && (layer.properties.opacity == 0.
                || layer.placed.is_none() && layer.white == (0, 0) && layer.tiles.is_empty())
    }

    pub(in crate::document) fn resident_has_effective_mask(&self, id: LayerId) -> bool {
        self.mask_for(id)
            .is_some_and(|mask| !Self::resident_mask_is_identity(mask))
    }

    /// Opt in to mesh-only presentation where the stack has an exact normal-over split.
    /// Unsupported stacks keep the established pixel preview and transaction semantics.
    pub fn begin_liquify_deferred(&mut self) -> Result<()> {
        self.begin_liquify_internal(false)?;
        let mut source = self.resident_source(self.active_layer).or_else(|| {
            if self.layer(self.active_layer)?.parent == 0 {
                return None;
            }
            let context = self.resident_hierarchy_context(&[self.active_layer])?;
            let mut original = self.layer(self.active_layer)?.clone();
            original.parent = context[self.layer_index(self.active_layer).ok()?].parent;
            self.resident_source_layer_in(self.active_layer, original, &context)
        });
        if let Some(source) = &mut source {
            Arc::make_mut(source).selected = self.selection.enabled();
        }
        self.liquify.as_mut().expect("state").preview_source = source;
        if !self.liquify_deferred() {
            return Ok(());
        }
        if let Err(error) = self.warm_liquify_mesh() {
            self.liquify = None;
            return Err(error);
        }
        self.dirty_all();
        Ok(())
    }

    /// Immutable split shared by deformation and translation previews.
    pub(in crate::document) fn resident_source(
        &self,
        id: LayerId,
    ) -> Option<Arc<LiquifyPreviewSource>> {
        let original = self.layers.get(self.layer_index(id).ok()?)?;
        if original.is_image() {
            return None;
        }
        self.resident_source_layer(id, original.clone())
    }

    pub(in crate::document) fn resident_source_layer(
        &self,
        id: LayerId,
        original: Layer,
    ) -> Option<Arc<LiquifyPreviewSource>> {
        self.resident_source_layer_in(id, original, &self.layers)
    }

    fn resident_source_layer_in(
        &self,
        id: LayerId,
        original: Layer,
        context: &[Layer],
    ) -> Option<Arc<LiquifyPreviewSource>> {
        let at = self.layer_index(id).ok()?;
        // A root is a complete subtree boundary. Its backdrop can be arbitrarily
        // complex; only the moving source and foreground must be normal-over.
        // Do not split an owner from its mask, an ancestor group, or a clip chain.
        if original.group
            || original.mask
            || original.clipped
            || original.parent != 0
            || original.appearance.blend != crate::BlendMode::Normal
            || self.resident_has_effective_mask(id)
            || !original.properties.visible
            || !Self::resident_foreground_is_normal(context, at + 1)
        {
            return None;
        }
        let [l, t, r, b] = source_bounds(&original);
        let ox = i64::from(original.appearance.offset_x);
        let oy = i64::from(original.appearance.offset_y);
        self.partition_resident_source(
            context,
            at..at + 1,
            vec![original],
            [l + ox, t + oy, r + ox, b + oy],
        )
    }

    /// A selected portion is a normal-over source above its stationary remainder.
    /// Identity uses the exact original composite, avoiding a feathered cut seam.
    pub(in crate::document) fn resident_selection_source(
        &self,
        original: &Layer,
        moving: Layer,
        remaining: Layer,
        bounds: [i64; 4],
    ) -> Option<(Arc<LiquifyPreviewSource>, Arc<LiquifyPreviewSource>)> {
        if self.resident_has_effective_mask(original.id) {
            return None;
        }
        let context = self.resident_hierarchy_context(&[original.id])?;
        self.resident_subtree_source_in(&[original.id], std::slice::from_ref(original), &context)?;
        let at = self.layer_index(original.id).ok()?;
        let mut moving = moving;
        let mut remaining = remaining;
        moving.parent = context[at].parent;
        remaining.parent = context[at].parent;
        let mut source =
            self.partition_resident_source(&context, at..at + 1, vec![moving], bounds)?;
        Arc::make_mut(&mut source).below.layers.push(remaining);
        let mut identity =
            self.partition_resident_source(&context, at..at + 1, Vec::new(), bounds)?;
        let identity_data = Arc::make_mut(&mut identity);
        let mut original = original.clone();
        original.parent = context[at].parent;
        identity_data.below.layers.push(original);
        identity_data
            .below
            .layers
            .append(&mut identity_data.above.layers);
        Some((source, identity))
    }

    /// Translation moves complete linked subtrees together; liquid distortion keeps
    /// its mask fixed and must continue using the separate ordinary-source predicate.
    pub(in crate::document) fn resident_move_source(
        &self,
        ids: &[LayerId],
    ) -> Option<Arc<LiquifyPreviewSource>> {
        self.resident_hierarchy_source(ids, &[])
    }

    /// Shared presentation-only ancestor removal. Original overrides keep late
    /// transform opt-in independent of any already materialised pixel preview.
    pub(in crate::document) fn resident_hierarchy_source(
        &self,
        ids: &[LayerId],
        originals: &[Layer],
    ) -> Option<Arc<LiquifyPreviewSource>> {
        if let Some(source) = self.resident_subtree_source(ids, originals) {
            return Some(source);
        }
        let context = self.resident_hierarchy_context(ids)?;
        self.resident_subtree_source_in(ids, originals, &context)
    }

    fn resident_hierarchy_context(&self, ids: &[LayerId]) -> Option<Vec<Layer>> {
        // Identity ancestors can be removed from the presentation split without
        // changing the real hierarchy. This keeps a normal child (and its linked
        // mask) resident instead of re-compositing the document on every move.
        let mut ancestors = BTreeSet::new();
        for id in self.batch_roots(ids).ok()? {
            let mut parent = self.layer(id)?.parent;
            while parent != 0 {
                let group = self.layer(parent)?;
                if !group.group
                    || !group.properties.visible
                    || group.properties.opacity != 1.
                    || group.appearance.fill != 1.
                    || group.clipped
                    || self.resident_has_effective_mask(parent)
                    || !matches!(
                        group.appearance.blend,
                        crate::BlendMode::Normal | crate::BlendMode::PassThrough
                    )
                {
                    return None;
                }
                if group.appearance.blend == crate::BlendMode::Normal
                    && self.layers[self.subtree(parent).ok()?].iter().any(|l| {
                        !l.mask
                            && (l.clipped
                                || !matches!(
                                    l.appearance.blend,
                                    crate::BlendMode::Normal | crate::BlendMode::PassThrough
                                ))
                    })
                {
                    return None;
                }
                ancestors.insert(parent);
                parent = group.parent;
            }
        }
        let mut context = self.layers.clone();
        for layer in &mut context {
            if ancestors.contains(&layer.id) {
                layer.properties.visible = false;
            }
            while ancestors.contains(&layer.parent) {
                layer.parent = self.layer(layer.parent)?.parent;
            }
        }
        Some(context)
    }

    /// Immutable original overrides allow late transform opt-in after pixel previews.
    pub(in crate::document) fn resident_subtree_source(
        &self,
        ids: &[LayerId],
        originals: &[Layer],
    ) -> Option<Arc<LiquifyPreviewSource>> {
        self.resident_subtree_source_in(ids, originals, &self.layers)
    }

    fn resident_subtree_source_in(
        &self,
        ids: &[LayerId],
        originals: &[Layer],
        context: &[Layer],
    ) -> Option<Arc<LiquifyPreviewSource>> {
        let mut roots = self.batch_roots(ids).ok()?;
        roots.sort_by_key(|id| self.layer_index(*id).ok());
        let start = self.subtree(*roots.first()?).ok()?.start;
        let mut end = start;
        for id in roots {
            let range = self.subtree(id).ok()?;
            let root = &context[self.layer_index(id).ok()?];
            if range.start != end
                || root.parent != 0
                || root.mask
                || root.clipped
                || !root.properties.visible
                || !(root.appearance.blend == crate::BlendMode::Normal
                    || root.group && root.appearance.blend == crate::BlendMode::PassThrough)
            {
                return None;
            }
            // Normal groups isolate their internal blending. A pass-through source
            // may only be flattened if its descendants do not depend on the backdrop.
            if root.group
                && root.appearance.blend == crate::BlendMode::PassThrough
                && context[range.clone()].iter().any(|layer| {
                    !layer.mask
                        && (layer.clipped
                            || !(layer.appearance.blend == crate::BlendMode::Normal
                                || layer.group
                                    && layer.appearance.blend == crate::BlendMode::PassThrough))
                })
            {
                return None;
            }
            end = range.end;
        }
        let mut layers = context[start..end].to_vec();
        if !originals.is_empty()
            && layers.iter().any(|l| {
                !l.group
                    && !Self::resident_mask_is_identity(l)
                    && (!l.tiles.is_empty() || l.white != (0, 0))
                    && !originals.iter().any(|original| original.id == l.id)
            })
        {
            return None;
        }
        for original in originals {
            let layer = layers.iter_mut().find(|l| l.id == original.id)?;
            let parent = layer.parent;
            *layer = original.clone();
            // This snapshot may have lifted the target out of identity groups.
            // Preserve that presentation parent, never mutate the real hierarchy.
            layer.parent = parent;
        }
        if layers.iter().any(|l| {
            (l.is_image() && l.text_source().is_none()) || l.appearance.advanced != [0;9]
                || l.mask && !l.mask_linked && !Self::resident_mask_is_identity(l)
                || l.appearance.blend == crate::BlendMode::Dissolve
        }) || !Self::resident_foreground_is_normal(context, end)
        {
            return None;
        }
        let mut bounds: Option<[i64; 4]> = None;
        for layer in layers.iter().filter(|l| !l.group && !l.mask) {
            let [l, t, r, b] = source_bounds(layer);
            let (ox, oy) = (
                i64::from(layer.appearance.offset_x),
                i64::from(layer.appearance.offset_y),
            );
            let next = [l + ox, t + oy, r + ox, b + oy];
            bounds = Some(bounds.map_or(next, |old| {
                [
                    old[0].min(next[0]),
                    old[1].min(next[1]),
                    old[2].max(next[2]),
                    old[3].max(next[3]),
                ]
            }));
        }
        self.partition_resident_source(context, start..end, layers, bounds?)
    }

    fn resident_foreground_is_normal(context: &[Layer], start: usize) -> bool {
        !context[start..].iter().any(|l| {
            l.clipped
                || !l.mask
                    && l.appearance.blend != crate::BlendMode::Normal
                    && !(l.group && l.appearance.blend == crate::BlendMode::PassThrough)
        })
    }

    fn partition_resident_source(
        &self,
        context: &[Layer],
        range: std::ops::Range<usize>,
        mut layers: Vec<Layer>,
        [l, t, r, b]: [i64; 4],
    ) -> Option<Arc<LiquifyPreviewSource>> {
        // Blend If and channel isolation depend on the live backdrop.
        if context.iter().any(|l|l.appearance.advanced != [0;9]) {return None;}
        // Retain off-canvas pixels and one transparent guard pixel on every edge.
        let width = r - l + 2;
        let height = b - t + 2;
        if width > i64::from(MAX_DIMENSION) || height > i64::from(MAX_DIMENSION) {
            return None;
        }
        let snapshot = |mut layers: Vec<Layer>| {
            // A single-layer/selection split can leave its identity mask on
            // the other side of the boundary. Remove these only from private
            // display snapshots so every remaining mask has its owner.
            layers.retain(|layer| !Self::resident_mask_is_identity(layer));
            DocumentSnapshot {
                pool: Arc::clone(&self.pool),
                width: self.width,
                height: self.height,
                dpi: self.dpi,
                bit_depth: self.bit_depth,
                revision: self.revision,
                layers,
                selection: self.selection.clone(),
            }
        };
        for layer in layers.iter_mut().filter(|l| !l.group) {
            layer.appearance.offset_x =
                i32::try_from(i64::from(layer.appearance.offset_x) + 1 - l).ok()?;
            layer.appearance.offset_y =
                i32::try_from(i64::from(layer.appearance.offset_y) + 1 - t).ok()?;
        }
        let mut image = snapshot(layers);
        image.width = width.max(2) as u32;
        image.height = height.max(2) as u32;
        Some(Arc::new(LiquifyPreviewSource {
            id: NEXT_SOURCE.fetch_add(1, Ordering::Relaxed),
            selected: false,
            bounds: [
                i32::try_from(l - 1).ok()?,
                i32::try_from(t - 1).ok()?,
                width.max(2) as i32,
                height.max(2) as i32,
            ],
            image,
            below: snapshot(context[..range.start].to_vec()),
            above: snapshot(context[range.end..].to_vec()),
        }))
    }

    pub fn liquify_deferred(&self) -> bool {
        self.liquify
            .as_ref()
            .is_some_and(|s| s.preview_source.is_some())
    }

    pub fn liquify_preview(&self) -> Option<LiquifyPreview> {
        let state = self.liquify.as_ref()?;
        let source = state.preview_source.as_ref()?.clone();
        // A presentation mesh budget, independent of source pixels and brush diameter.
        let step = self.width.max(self.height).div_ceil(256).max(1);
        let columns = self.width.div_ceil(step) + 1;
        let rows = self.height.div_ceil(step) + 1;
        let mut vertices = Vec::with_capacity((columns * rows) as usize);
        let cell = state.cell as f32;
        let ox = state.original.appearance.offset_x as f32;
        let oy = state.original.appearance.offset_y as f32;
        let mut cached = None;
        for row in 0..rows {
            let y = (row * step).min(self.height) as f32;
            for col in 0..columns {
                let x = (col * step).min(self.width) as f32;
                let gx = (x - ox) / cell;
                let gy = (y - oy) / cell;
                let ix = gx.floor() as i64;
                let iy = gy.floor() as i64;
                let mut delta = [0.; 2];
                for (dx, wx) in [(0, 1. - gx.rem_euclid(1.)), (1, gx.rem_euclid(1.))] {
                    for (dy, wy) in [(0, 1. - gy.rem_euclid(1.)), (1, gy.rem_euclid(1.))] {
                        let key = coord(ix + dx, iy + dy);
                        let (last, block) =
                            cached.get_or_insert_with(|| (key, state.field.get(&key)));
                        if *last != key {
                            *last = key;
                            *block = state.field.get(&key);
                        }
                        let v = block.map_or([0.; 2], |f| f[index(ix + dx, iy + dy)]);
                        for k in 0..2 {
                            delta[k] += v[k] * wx * wy;
                        }
                    }
                }
                vertices.push([
                    x,
                    y,
                    (x + delta[0] - source.bounds[0] as f32) / source.bounds[2] as f32,
                    (y + delta[1] - source.bounds[1] as f32) / source.bounds[3] as f32,
                ]);
            }
        }
        Some(LiquifyPreview {
            source,
            revision: self.revision,
            focus: state.focus,
            forward: false,
            columns,
            rows,
            vertices,
        })
    }
}

#[cfg(test)]
#[path = "tests/liquify_preview_tests.rs"]
mod tests;
