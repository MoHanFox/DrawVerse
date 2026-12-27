//! CPU geometry only; colour sampling remains in the display or final materialisation.
use super::*;

impl Document {
    /// Immutable presentation assets needed by the first actual drag. The
    /// identity preview may use another source to preserve feathered seams.
    pub fn transform_preparation_source(&self) -> Option<Arc<crate::ResidentPreviewSource>> {
        self.transform.as_ref()?.preview_source.clone()
    }

    /// Stable moving/identity sources for this selected transform. Geometry
    /// updates can switch the active source without invalidating either image.
    pub fn transform_preview_sources(&self) -> Option<[Arc<crate::ResidentPreviewSource>; 2]> {
        let state = self.transform.as_ref()?;
        Some([
            state.preview_source.clone()?,
            state.preview_identity.clone()?,
        ])
    }

    pub fn begin_transform_layers_deferred(&mut self, ids: &[u64]) -> Result<()> {
        self.begin_transform_layers(ids)?;
        if let Err(error) = self.enable_transform_deferred() {
            self.cancel_transform()?;
            return Err(error);
        }
        Ok(())
    }

    /// Also usable by a placement session already opened by the file worker.
    pub fn enable_transform_deferred(&mut self) -> Result<()> {
        let state = self
            .transform
            .as_ref()
            .ok_or(Error::InvalidArgument("no transform session"))?;
        if state.preview_source.is_some() {
            return Ok(());
        }
        if state.selection.is_some() {
            if let Some((source, identity)) = self.selected_transform_preview()? {
                let state = self.transform.as_mut().expect("session");
                state.preview_bounds = Some([
                    state.initial.points[0][0],
                    state.initial.points[0][1],
                    state.initial.points[3][0] - state.initial.points[0][0],
                    state.initial.points[12][1] - state.initial.points[0][1],
                ]);
                state.preview_source = Some(source);
                state.preview_identity = Some(identity);
                self.dirty_all();
            }
            return Ok(());
        }
        let (source, bounds) = if state.extra.is_empty() && !state.original.mask {
            // Placed images retain their immutable full-resolution model.
            let mut layer = state.source.source.clone();
            layer.properties = state.original.properties;
            layer.appearance = state.original.appearance;
            layer.appearance.offset_x = 0;
            layer.appearance.offset_y = 0;
            layer.placed = None;
            (
                self.resident_source_layer(state.original.id, layer),
                state.source.bounds,
            )
        } else {
            (None, state.source.bounds)
        };
        let (source, bounds) = if source.is_some() {
            (source, bounds)
        } else {
            let originals: Vec<_> = std::iter::once(state.original.clone())
                .chain(state.extra.iter().map(|(l, _)| l.clone()))
                .collect();
            let bounds = [
                state.initial.points[0][0],
                state.initial.points[0][1],
                state.initial.points[3][0] - state.initial.points[0][0],
                state.initial.points[12][1] - state.initial.points[0][1],
            ];
            (
                self.resident_hierarchy_source(&state.roots, &originals),
                bounds,
            )
        };
        let state = self.transform.as_mut().expect("session");
        state.preview_bounds = source.as_ref().map(|_| bounds);
        state.preview_source = source;
        self.dirty_all();
        Ok(())
    }

    /// Capture the selected pixels and the cut-out remainder once. Only the
    /// moving part is sampled by the display during subsequent geometry updates.
    fn selected_transform_preview(
        &self,
    ) -> Result<
        Option<(
            Arc<crate::ResidentPreviewSource>,
            Arc<crate::ResidentPreviewSource>,
        )>,
    > {
        let state = self.transform.as_ref().expect("session");
        let original = &state.original;
        // Partial opacity must be applied after combining the moving pixels and
        // the remainder. The existing three-image protocol cannot represent that.
        if !state.extra.is_empty()
            || original.is_image()
            || original.group
            || original.mask
            || original.properties.opacity != 1.
            || original.appearance.fill != 1.
            || self.resident_has_effective_mask(original.id)
            || self
                .resident_hierarchy_source(&[original.id], std::slice::from_ref(original))
                .is_none()
        {
            return Ok(None);
        }
        let selection = state.selection.as_ref().expect("selected session");
        let origin = state.initial.points[0];
        let end = state.initial.points[15];
        let bounds = [
            origin[0] as i64,
            origin[1] as i64,
            end[0] as i64,
            end[1] as i64,
        ];
        let ox = i64::from(original.appearance.offset_x);
        let oy = i64::from(original.appearance.offset_y);
        let [x0, y0, x1, y1] = [
            bounds[0] - ox,
            bounds[1] - oy,
            bounds[2] - ox,
            bounds[3] - oy,
        ];
        let mut moving = original.clone();
        moving.tiles.clear();
        moving.white = (0, 0);
        let mut remaining = original.clone();
        let mut produced_tiles = 0usize;
        for ty in y0.div_euclid(64)..=(y1 - 1).div_euclid(64) {
            for tx in x0.div_euclid(64)..=(x1 - 1).div_euclid(64) {
                let key = TileCoord::from_signed(tx as i32, ty as i32);
                // A large lasso over a sparse layer must not allocate cut-out
                // tiles for transparent space. Explicit tiles and the implicit
                // white rectangle remain authoritative, including edge tiles.
                let intersects_white = tx * 64 < i64::from(original.white.0)
                    && ty * 64 < i64::from(original.white.1)
                    && tx * 64 + 64 > 0
                    && ty * 64 + 64 > 0;
                if !original.tiles.contains_key(&key) && !intersects_white {
                    continue;
                }
                let input = original
                    .tiles
                    .get(&key)
                    .map(|t| t.try_pixels())
                    .transpose()?;
                let mut selected = Vec::new();
                let mut rest = Vec::new();
                selected
                    .try_reserve_exact(4096)
                    .map_err(|_| Error::ResourceLimit("selection preview allocation"))?;
                rest.try_reserve_exact(4096)
                    .map_err(|_| Error::ResourceLimit("selection preview allocation"))?;
                let mut touched = false;
                let mut nonempty = false;
                for row in 0..64 {
                    let mut coverage = [0.; 64];
                    selection.coverage_span(
                        (tx * 64 + ox) as f64 + 0.5,
                        (ty * 64 + row + oy) as f64 + 0.5,
                        &mut coverage,
                    );
                    for (col, alpha) in coverage.into_iter().enumerate() {
                        let index = row as usize * 64 + col;
                        let pixel = input.as_ref().map_or_else(
                            || original.default_pixel(tx * 64 + col as i64, ty * 64 + row),
                            |v| v[index],
                        );
                        let sample = pixel.scaled(alpha);
                        nonempty |= sample != Pixel::TRANSPARENT;
                        touched |= alpha > 0.;
                        selected.push(sample);
                        rest.push(pixel.scaled(1. - alpha));
                    }
                }
                drop(input);
                // Budget actual split output, rather than the lasso's rectangle.
                // Returning no preview retains the existing exact fallback.
                produced_tiles += usize::from(nonempty) + usize::from(touched);
                if produced_tiles > self.options.max_document_tiles {
                    return Ok(None);
                }
                if nonempty {
                    let tile = Arc::new(Tile::from_pixels(selected)?);
                    self.pool.attach(&tile)?;
                    moving.tiles.insert(key, tile);
                }
                if touched {
                    let tile = Arc::new(Tile::from_pixels(rest)?);
                    self.pool.attach(&tile)?;
                    remaining.tiles.insert(key, tile);
                }
                self.pool.trim()?;
            }
        }
        Ok(self.resident_selection_source(original, moving, remaining, bounds))
    }

    pub fn transform_deferred(&self) -> bool {
        self.transform
            .as_ref()
            .is_some_and(|s| s.preview_source.is_some())
    }

    pub fn transform_preview(&self) -> Option<crate::ResidentPreview> {
        let state = self.transform.as_ref()?;
        let source = if state.current == state.initial {
            state
                .preview_identity
                .as_ref()
                .or(state.preview_source.as_ref())?
                .clone()
        } else {
            state.preview_source.as_ref()?.clone()
        };
        let geometry = &state.current;
        let mesh = super::mesh::TransformMesh::new(geometry);
        let bounds = state.preview_bounds?;
        let vertices = mesh
            .vertices
            .into_iter()
            .map(|p| {
                [
                    p[0],
                    p[1],
                    ((bounds[0] + p[2] as f64 * bounds[2] - source.bounds[0] as f64)
                        / source.bounds[2] as f64) as f32,
                    ((bounds[1] + p[3] as f64 * bounds[3] - source.bounds[1] as f64)
                        / source.bounds[3] as f64) as f32,
                ]
            })
            .collect();
        Some(crate::ResidentPreview {
            source,
            revision: self.revision,
            focus: false,
            forward: true,
            columns: mesh.columns,
            rows: mesh.rows,
            vertices,
        })
    }
}

#[cfg(test)]
#[path = "tests/transform_preview_tests.rs"]
mod tests;
