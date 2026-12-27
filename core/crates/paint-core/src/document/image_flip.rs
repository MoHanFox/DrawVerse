//! Exact integer reflection uses transform source sampling and the same atomic layer history.
use super::*;

impl Document {
    pub fn flip_image(&mut self, horizontal: bool) -> Result<()> {
        self.idle()?;
        let axis = usize::from(!horizontal);
        let extent = if horizontal { self.width } else { self.height } as i64;
        let mut after = self.layers.clone();
        // Mirror local pixels around the implicit-white extent, keeping that default rectangle.
        // Empty transparent layers have extent zero; document offset carries the reflection.
        for layer in &mut after {
            if layer.group {
                continue;
            }
            let size = if horizontal {
                layer.white.0
            } else {
                layer.white.1
            } as i64;
            let old = if horizontal {
                layer.appearance.offset_x
            } else {
                layer.appearance.offset_y
            } as i64;
            // Raster masks also store absolute canvas offsets, just like their owner.
            let offset = extent - size - old;
            let offset =
                i32::try_from(offset).map_err(|_| Error::InvalidArgument("image flip position"))?;
            if horizontal {
                layer.appearance.offset_x = offset;
            } else {
                layer.appearance.offset_y = offset;
            }
            layer.appearance.validate()?;
            if let Some(image) = &mut layer.placed {
                let image = Arc::make_mut(image);
                for p in &mut image.geometry.points {
                    p[axis] = size as f64 - p[axis];
                }
                image.geometry.validate()?;
            }
        }
        let mut count = after
            .iter()
            .map(|l| l.placed.as_ref().map_or(0, |p| p.source.tiles.len()))
            .sum::<usize>();
        for layer in &mut after {
            if layer.group {
                continue;
            }
            let original = self.layer(layer.id).expect("target");
            let size = if horizontal {
                original.white.0
            } else {
                original.white.1
            } as i64;
            self.progress_stage(ComputationPhase::Preparing, 0);
            let mut keys = BTreeSet::new();
            for key in original.tiles.keys() {
                let x = key.signed_x() as i64 * 64;
                let y = key.signed_y() as i64 * 64;
                let (x, y) = if horizontal {
                    (size - x - 64, y)
                } else {
                    (x, size - y - 64)
                };
                for ty in y.div_euclid(64)..=(y + 63).div_euclid(64) {
                    for tx in x.div_euclid(64)..=(x + 63).div_euclid(64) {
                        let tx = i32::try_from(tx)
                            .map_err(|_| Error::ResourceLimit("image flip tile coordinates"))?;
                        let ty = i32::try_from(ty)
                            .map_err(|_| Error::ResourceLimit("image flip tile coordinates"))?;
                        keys.insert(TileCoord::from_signed(tx, ty));
                    }
                }
            }
            layer.tiles.clear();
            let mut sampler = SourceSampler::new(original);
            self.progress_stage(ComputationPhase::Resampling, keys.len());
            for key in keys {
                let mut pixels = Vec::with_capacity(4096);
                let mut changed = false;
                for i in 0..4096 {
                    let x = key.signed_x() as i64 * 64 + (i % 64) as i64;
                    let y = key.signed_y() as i64 * 64 + (i / 64) as i64;
                    let (sx, sy) = if horizontal {
                        (size - 1 - x, y)
                    } else {
                        (x, size - 1 - y)
                    };
                    let p = sampler.pixel(sx, sy)?;
                    changed |= p != layer.default_pixel(x, y);
                    pixels.push(p);
                }
                if changed {
                    count += 1;
                    if count > self.options.max_document_tiles {
                        return Err(Error::ResourceLimit("image flip tiles"));
                    }
                    let tile = Arc::new(Tile::from_pixels(pixels)?);
                    self.pool.attach(&tile)?;
                    layer.tiles.insert(key, tile);
                    self.pool.trim()?;
                }
                self.progress_advance(1);
            }
        }
        self.progress_stage(ComputationPhase::Selection, 0);
        let selection = self
            .selection
            .reflected(self.width, self.height, horizontal)?;
        self.progress_stage(ComputationPhase::History, 0);
        self.commit_with_action(
            Command::LayerEdit {
                before: self.layers.clone(),
                after: after.clone(),
                selection: Some((self.selection.clone(), selection.clone())),
            },
            if horizontal {
                crate::HistoryAction::FlipHorizontal
            } else {
                crate::HistoryAction::FlipVertical
            },
        )?;
        self.layers = after;
        self.selection = selection;
        self.selection_cache.clear();
        self.dirty_all();
        Ok(())
    }
}

#[cfg(test)]
#[path = "tests/image_flip_tests.rs"]
mod tests;
