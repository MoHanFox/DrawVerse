use super::color_region::RegionDiscovery;
use super::*;

pub(super) const MAX_FILL_TILES: usize = 4096;

#[derive(Clone, Copy, Debug)]
pub struct BucketFill {
    pub x: u32,
    pub y: u32,
    pub color: Pixel,
    pub opacity: f32,
    pub tolerance: u32,
    pub antialias: bool,
    pub contiguous: bool,
    pub all_layers: bool,
}
impl BucketFill {
    pub fn validate(&self) -> Result<()> {
        if !self.opacity.is_finite() || !(0. ..=1.).contains(&self.opacity) || self.tolerance > 255
        {
            return Err(Error::InvalidArgument("bucket opacity/tolerance"));
        }
        Ok(())
    }
}
fn srgb(value: f32) -> f32 {
    if value <= 0.0031308 {
        value * 12.92
    } else {
        1.055 * value.powf(1. / 2.4) - 0.055
    }
}
pub(super) fn compare_color(pixel: Pixel) -> [f32; 4] {
    let c = pixel.components();
    if c[3] == 0. {
        return [0.; 4];
    }
    [
        srgb(c[0] / c[3]) * 255.,
        srgb(c[1] / c[3]) * 255.,
        srgb(c[2] / c[3]) * 255.,
        c[3] * 255.,
    ]
}
pub(super) fn match_weight(reference: [f32; 4], pixel: Pixel, options: BucketFill) -> f32 {
    let delta = reference
        .into_iter()
        .zip(compare_color(pixel))
        .map(|(a, b)| (a - b).abs())
        .fold(0., f32::max);
    if delta <= options.tolerance as f32 {
        1.
    } else if options.antialias {
        (options.tolerance as f32 + 1. - delta).clamp(0., 1.)
    } else {
        0.
    }
}
impl Document {
    /// Atomic fill of the active pixel layer. Discovery always samples pre-fill pixels.
    pub fn bucket_fill(&mut self, options: BucketFill) -> Result<bool> {
        self.idle()?;
        options.validate()?;
        if options.x >= self.width || options.y >= self.height {
            return Err(Error::InvalidArgument("bucket seed outside document"));
        }
        let index = self.layer_index(self.active_layer)?;
        if self.layers[index].is_image() {
            return Err(Error::InvalidArgument("rasterize image before filling"));
        }
        if self.layers[index].group || self.layers[index].filter.is_some() {
            return Err(Error::InvalidArgument("select a pixel layer to fill"));
        }
        self.check_ancestors(self.active_layer, crate::LOCK_ALL)?;
        let layer = &self.layers[index];
        if layer.mask && options.all_layers {
            return Err(Error::InvalidArgument(
                "all-layer bucket sampling on a mask",
            ));
        }
        if options.opacity == 0. || options.color.alpha() == 0. {
            return Ok(false);
        }
        let sample = |doc: &Self, x, y| {
            if options.all_layers {
                doc.try_pixel(x, y)
            } else {
                layer.canvas_pixel(x, y)
            }
        };
        if self.selection.enabled()
            && self.selection_cache.row(
                &self.selection,
                i64::from(options.x),
                i64::from(options.y),
                1,
            )[0] == 0.
        {
            return Ok(false);
        }
        let seed = sample(self, options.x, options.y)?;
        let reference = compare_color(seed);
        let mut selection_cache = crate::selection::SelectionCoverageCache::default();
        let appearance = layer.appearance;
        let alpha_locked = !layer.mask && appearance.locks & crate::LOCK_TRANSPARENCY != 0;
        let color = compare_color(options.color);
        let mask_tone = 1. - (0.2126 * color[0] + 0.7152 * color[1] + 0.0722 * color[2]) / 255.;
        let paint = |before: Pixel, weight: f32| -> Result<Pixel> {
            let amount = weight * options.opacity;
            if layer.mask {
                Pixel::from_straight([
                    0.,
                    0.,
                    0.,
                    before.alpha() * (1. - amount * options.color.alpha())
                        + mask_tone * amount * options.color.alpha(),
                ])
            } else if alpha_locked {
                Ok(before.paint_preserving_alpha(options.color, amount))
            } else {
                Ok(options.color.scaled(amount).over(before))
            }
        };
        let ox = i64::from(appearance.offset_x);
        let oy = i64::from(appearance.offset_y);
        let uniform = !options.all_layers
            && layer.tiles.is_empty()
            && !self.selection.enabled()
            && (layer.white == (0, 0)
                || (ox == 0 && oy == 0 && layer.white == (self.width, self.height)));
        let mut available = self
            .options
            .max_document_tiles
            .saturating_sub(self.tile_count());
        let limit = || Error::ResourceLimit("bucket logical tile limit; no pixels changed");
        let xs = (-ox).div_euclid(64)..=(i64::from(self.width) - 1 - ox).div_euclid(64);
        let ys = (-oy).div_euclid(64)..=(i64::from(self.height) - 1 - oy).div_euclid(64);
        if uniform {
            if paint(seed, 1.)? == seed {
                return Ok(false);
            }
            if (xs.end() - xs.start() + 1) * (ys.end() - ys.start() + 1) > available as i64 {
                return Err(limit());
            }
        }

        // Connectivity only needs two bit planes. Recompute fractional edge weights
        // from the immutable source on demand instead of retaining a canvas of f32.
        let region = if options.contiguous && !uniform {
            let mut discovery = RegionDiscovery::new(self.width, self.height, |x, y, count| {
                let selection = if self.selection.enabled() {
                    selection_cache.row(&self.selection, x.into(), y.into(), count as usize)
                } else {
                    [1.; 64]
                };
                let pixels = if options.all_layers {
                    self.read_row(x, y, count)?
                } else {
                    layer.read_canvas_row(x, y, count)?
                };
                Ok(pixels
                    .into_iter()
                    .enumerate()
                    .map(|(i, pixel)| {
                        (
                            (),
                            selection[i] != 0.
                                && (pixel == seed || match_weight(reference, pixel, options) != 0.),
                        )
                    })
                    .collect())
            });
            discovery.paged_contiguous(options.x, options.y)?;
            Some(discovery.tiles)
        } else {
            None
        };

        // Work in local tile order. A translated destination can straddle four
        // source pages, but is always completed and released in a single pass.
        let coords: Box<dyn Iterator<Item = TileCoord>> = if let Some(tiles) = &region {
            let mut touched = std::collections::BTreeSet::new();
            for (&(tx, ty), bits) in tiles {
                if bits.selected.iter().all(|&row| row == 0) {
                    continue;
                }
                let x = i64::from(tx) * 64 - ox;
                let y = i64::from(ty) * 64 - oy;
                for ly in y.div_euclid(64)..=(y + 63).div_euclid(64) {
                    for lx in x.div_euclid(64)..=(x + 63).div_euclid(64) {
                        touched.insert(TileCoord::from_signed(lx as i32, ly as i32));
                    }
                }
            }
            Box::new(touched.into_iter())
        } else {
            Box::new(ys.flat_map(move |y| {
                xs.clone()
                    .map(move |x| TileCoord::from_signed(x as i32, y as i32))
            }))
        };
        let mut changes = Vec::new();
        for coord in coords {
            let lx = i64::from(coord.signed_x()) * 64;
            let ly = i64::from(coord.signed_y()) * 64;
            let (cx, cy) = (lx + ox, ly + oy);
            let x0 = cx.max(0);
            let y0 = cy.max(0);
            let x1 = (cx + 64).min(self.width.into());
            let y1 = (cy + 64).min(self.height.into());
            if x0 >= x1 || y0 >= y1 {
                continue;
            }
            let before = layer.tiles.get(&coord).cloned();
            let pixels = if uniform && x1 - x0 == 64 && y1 - y0 == 64 {
                vec![paint(seed, 1.)?; 4096]
            } else {
                let mut pixels = if let Some(tile) = &before {
                    tile.try_pixels()?.to_vec()
                } else {
                    (0..4096)
                        .map(|i| layer.default_pixel(lx + i % 64, ly + i / 64))
                        .collect()
                };
                let mut changed = false;
                for y in y0..y1 {
                    let mut x = x0;
                    while x < x1 {
                        let end = x1.min(x / 64 * 64 + 64);
                        let count = (end - x) as usize;
                        let mut bits = if let Some(tiles) = &region {
                            tiles
                                .get(&(x as u32 / 64, y as u32 / 64))
                                .map_or(0, |tile| tile.selected[y as usize % 64] >> (x % 64))
                        } else {
                            u64::MAX
                        };
                        bits &= u64::MAX >> (64 - count);
                        if bits != 0 {
                            let selection = if self.selection.enabled() {
                                selection_cache.row(&self.selection, x, y, count)
                            } else {
                                [1.; 64]
                            };
                            let classify = !uniform && (!options.contiguous || options.antialias);
                            let composite = if options.all_layers && classify {
                                Some(self.read_row(x as u32, y as u32, count as u32)?)
                            } else {
                                None
                            };
                            while bits != 0 {
                                let i = bits.trailing_zeros() as usize;
                                bits &= bits - 1;
                                let target = &mut pixels[((y - cy) * 64 + x - cx) as usize + i];
                                let source = composite.as_ref().map_or(*target, |row| row[i]);
                                let weight = if !classify || source == seed {
                                    selection[i]
                                } else {
                                    selection[i] * match_weight(reference, source, options)
                                };
                                if weight == 0. {
                                    continue;
                                }
                                let painted = paint(*target, weight)?;
                                changed |= painted != *target;
                                *target = painted;
                            }
                        }
                        x = end;
                    }
                }
                if !changed {
                    continue;
                }
                pixels
            };
            if before.is_none() {
                available = available.checked_sub(1).ok_or_else(limit)?;
            }
            let after = Arc::new(Tile::from_pixels(pixels)?);
            self.pool.attach(&after)?;
            self.pool.trim()?;
            changes.push(TileChange {
                coord,
                before,
                after: Some(after),
            });
        }
        if changes.is_empty() {
            return Ok(false);
        }
        let command = Command::Stroke {
            layer: self.active_layer,
            changes,
        };
        self.commit_with_action(command.clone(), crate::HistoryAction::Bucket)?;
        self.apply_history(&command, true);
        Ok(true)
    }
}

#[cfg(test)]
#[path = "tests/bucket_tests.rs"]
mod tests;
