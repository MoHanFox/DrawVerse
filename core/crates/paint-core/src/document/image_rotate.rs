//! Exact quarter turns; candidates and cold history are completed before publication.
use super::*;
impl Document {
    pub fn rotate_image(&mut self, clockwise: bool) -> Result<()> {
        self.idle()?;
        let mut after = self.layers.clone();
        let mut count = after
            .iter()
            .map(|l| l.placed.as_ref().map_or(0, |p| p.source.tiles.len()))
            .sum::<usize>();
        for layer in &mut after {
            if layer.group {
                continue;
            }
            let original = self.layer(layer.id).expect("target");
            let (w, h) = (i64::from(original.white.0), i64::from(original.white.1));
            let (ox, oy) = (
                i64::from(original.appearance.offset_x),
                i64::from(original.appearance.offset_y),
            );
            let (nx, ny) = if clockwise {
                (i64::from(self.height) - oy - h, ox)
            } else {
                (oy, i64::from(self.width) - ox - w)
            };
            layer.appearance.offset_x =
                i32::try_from(nx).map_err(|_| Error::InvalidArgument("rotation offset"))?;
            layer.appearance.offset_y =
                i32::try_from(ny).map_err(|_| Error::InvalidArgument("rotation offset"))?;
            layer.appearance.validate()?;
            layer.white = (h as u32, w as u32);
            if let Some(image) = &mut layer.placed {
                let image = Arc::make_mut(image);
                for p in &mut image.geometry.points {
                    *p = if clockwise {
                        [h as f64 - p[1], p[0]]
                    } else {
                        [p[1], w as f64 - p[0]]
                    };
                }
                image.geometry.validate()?;
            }
            let mut keys = BTreeSet::new();
            for key in original.tiles.keys() {
                let (x, y) = (
                    i64::from(key.signed_x()) * 64,
                    i64::from(key.signed_y()) * 64,
                );
                let (x, y) = if clockwise {
                    (h - y - 64, x)
                } else {
                    (y, w - x - 64)
                };
                for ty in y.div_euclid(64)..=(y + 63).div_euclid(64) {
                    for tx in x.div_euclid(64)..=(x + 63).div_euclid(64) {
                        keys.insert(TileCoord::from_signed(
                            i32::try_from(tx)
                                .map_err(|_| Error::ResourceLimit("rotation coordinate"))?,
                            i32::try_from(ty)
                                .map_err(|_| Error::ResourceLimit("rotation coordinate"))?,
                        ));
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
                    let (x, y) = (
                        i64::from(key.signed_x()) * 64 + (i % 64) as i64,
                        i64::from(key.signed_y()) * 64 + (i / 64) as i64,
                    );
                    let (sx, sy) = if clockwise {
                        (y, h - 1 - x)
                    } else {
                        (w - 1 - y, x)
                    };
                    let pixel = sampler.pixel(sx, sy)?;
                    changed |= pixel != layer.default_pixel(x, y);
                    pixels.push(pixel);
                }
                if changed {
                    count += 1;
                    if count > self.options.max_document_tiles {
                        return Err(Error::ResourceLimit("rotation tiles"));
                    }
                    let tile = Arc::new(Tile::from_pixels(pixels)?);
                    self.pool.attach(&tile)?;
                    layer.tiles.insert(key, tile);
                    self.pool.trim()?;
                }
                self.progress_advance(1);
            }
        }
        let selection = self.selection.rotated(self.width, self.height, clockwise)?;
        self.progress_stage(ComputationPhase::History, 0);
        let command = Command::Canvas {
            before_size: [self.width, self.height, self.dpi],
            after_size: [self.height, self.width, self.dpi],
            before: self.layers.clone(),
            after,
            selection: (self.selection.clone(), selection),
        };
        self.commit_with_action(
            command.clone(),
            if clockwise {
                crate::HistoryAction::RotateClockwise
            } else {
                crate::HistoryAction::RotateCounterclockwise
            },
        )?;
        self.apply_history(&command, true);
        Ok(())
    }
}

#[cfg(test)]
#[path = "tests/image_rotate_tests.rs"]
mod tests;
