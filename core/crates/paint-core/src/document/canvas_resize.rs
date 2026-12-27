use super::*;
impl Document {
    pub fn dpi(&self) -> u32 {
        self.dpi
    }
    /// Construction-only metadata restored by the document reader.
    pub fn initialize_dpi(&mut self, dpi: u32) -> Result<()> {
        if !(1..=12000).contains(&dpi) {
            return Err(Error::InvalidArgument("dpi"));
        }
        self.dpi = dpi;
        Ok(())
    }
    #[allow(clippy::too_many_arguments)]
    pub fn resize_canvas(
        &mut self,
        x: i32,
        y: i32,
        width: u32,
        height: u32,
        dpi: u32,
        delete: bool,
        fill: Pixel,
    ) -> Result<bool> {
        self.idle()?;
        if width == 0
            || height == 0
            || width > MAX_DIMENSION
            || height > MAX_DIMENSION
            || !(1..=12000).contains(&dpi)
            || x.unsigned_abs() > MAX_DIMENSION
            || y.unsigned_abs() > MAX_DIMENSION
        {
            return Err(Error::InvalidArgument("canvas bounds/dpi"));
        }
        if !delete
            && x == 0
            && y == 0
            && (width, height, dpi) == (self.width, self.height, self.dpi)
        {
            return Ok(false);
        }
        let mut after = self.layers.clone();
        let mut count = 0usize;
        for layer in &mut after {
            if layer.group {
                continue;
            }
            let ox = i64::from(layer.appearance.offset_x);
            let oy = i64::from(layer.appearance.offset_y);
            if delete {
                let left = i64::from(x) - ox;
                let top = i64::from(y) - oy;
                let right = left + i64::from(width);
                let bottom = top + i64::from(height);
                let mut keys: BTreeSet<_> = layer
                    .tiles
                    .keys()
                    .copied()
                    .filter(|k| {
                        let a = i64::from(k.signed_x()) * 64;
                        let b = i64::from(k.signed_y()) * 64;
                        a < right && a + 64 > left && b < bottom && b + 64 > top
                    })
                    .collect();
                let w = if layer.mask {
                    i64::from(self.width) - ox
                } else {
                    i64::from(layer.white.0)
                };
                let h = if layer.mask {
                    i64::from(self.height) - oy
                } else {
                    i64::from(layer.white.1)
                };
                let l = left.max(if layer.mask { -ox } else { 0 });
                let t = top.max(if layer.mask { -oy } else { 0 });
                let r = right.min(w);
                let b = bottom.min(h);
                if r > l && b > t {
                    if ((r - l + 127) / 64) as u64 * ((b - t + 127) / 64) as u64
                        > self.options.max_document_tiles as u64
                    {
                        return Err(Error::ResourceLimit("canvas crop tiles"));
                    }
                    for ty in t.div_euclid(64)..=(b - 1).div_euclid(64) {
                        for tx in l.div_euclid(64)..=(r - 1).div_euclid(64) {
                            keys.insert(TileCoord::from_signed(tx as i32, ty as i32));
                        }
                    }
                }
                let original = layer.clone();
                layer.tiles.clear();
                layer.white = (0, 0);
                layer.placed = None;
                for key in keys {
                    let input = original
                        .tiles
                        .get(&key)
                        .map(|t| t.try_pixels())
                        .transpose()?;
                    let mut pixels = Vec::with_capacity(4096);
                    let mut nonempty = false;
                    for i in 0..4096 {
                        let px = i64::from(key.signed_x()) * 64 + (i % 64) as i64;
                        let py = i64::from(key.signed_y()) * 64 + (i / 64) as i64;
                        let p = if px >= left && px < right && py >= top && py < bottom {
                            input
                                .as_ref()
                                .map_or_else(|| original.default_pixel(px, py), |v| v[i])
                        } else {
                            Pixel::TRANSPARENT
                        };
                        nonempty |= p != Pixel::TRANSPARENT;
                        pixels.push(p);
                    }
                    if nonempty || layer.mask {
                        count += 1;
                        if count > self.options.max_document_tiles {
                            return Err(Error::ResourceLimit("canvas tiles"));
                        }
                        let tile = Arc::new(Tile::from_pixels(pixels)?);
                        self.pool.attach(&tile)?;
                        layer.tiles.insert(key, tile);
                        self.pool.trim()?;
                    }
                }
            } else {
                count += layer.retained_tile_count();
            }
            layer.appearance.offset_x = i32::try_from(ox - i64::from(x))
                .map_err(|_| Error::InvalidArgument("canvas offset"))?;
            layer.appearance.offset_y = i32::try_from(oy - i64::from(y))
                .map_err(|_| Error::InvalidArgument("canvas offset"))?;
            layer.appearance.validate()?;
        }
        let expanded = x < 0
            || y < 0
            || i64::from(x) + i64::from(width) > i64::from(self.width)
            || i64::from(y) + i64::from(height) > i64::from(self.height);
        if expanded {
            if after.len() >= 4096 {
                return Err(Error::ResourceLimit("canvas fill layer"));
            }
            let mut background = Layer::new(self.next_layer_id, "画布扩展填充".into());
            let mut keys = BTreeSet::new();
            let l = (-i64::from(x)).clamp(0, i64::from(width));
            let t = (-i64::from(y)).clamp(0, i64::from(height));
            let r = (i64::from(self.width) - i64::from(x)).clamp(l, i64::from(width));
            let b = (i64::from(self.height) - i64::from(y)).clamp(t, i64::from(height));
            for [a, c, d, e] in [
                [0, 0, i64::from(width), t],
                [0, b, i64::from(width), i64::from(height)],
                [0, t, l, b],
                [r, t, i64::from(width), b],
            ] {
                if d <= a || e <= c {
                    continue;
                }
                if ((d - a + 127) / 64) as u64 * ((e - c + 127) / 64) as u64
                    > self.options.max_document_tiles as u64
                {
                    return Err(Error::ResourceLimit("canvas fill tiles"));
                }
                for ty in c / 64..=(e - 1) / 64 {
                    for tx in a / 64..=(d - 1) / 64 {
                        keys.insert(TileCoord::from_signed(tx as i32, ty as i32));
                    }
                }
            }
            for key in keys {
                count += 1;
                if count > self.options.max_document_tiles {
                    return Err(Error::ResourceLimit("canvas fill tiles"));
                }
                let pixels = (0..4096)
                    .map(|i| {
                        let px = i64::from(key.signed_x()) * 64 + (i % 64) as i64;
                        let py = i64::from(key.signed_y()) * 64 + (i / 64) as i64;
                        let sx = px + i64::from(x);
                        let sy = py + i64::from(y);
                        if px < i64::from(width)
                            && py < i64::from(height)
                            && (sx < 0
                                || sy < 0
                                || sx >= i64::from(self.width)
                                || sy >= i64::from(self.height))
                        {
                            fill
                        } else {
                            Pixel::TRANSPARENT
                        }
                    })
                    .collect();
                let tile = Arc::new(Tile::from_pixels(pixels)?);
                self.pool.attach(&tile)?;
                background.tiles.insert(key, tile);
                self.pool.trim()?;
            }
            after.insert(0, background);
        }
        let command = Command::Canvas {
            before_size: [self.width, self.height, self.dpi],
            after_size: [width, height, dpi],
            before: self.layers.clone(),
            after,
            selection: (self.selection.clone(), crate::Selection::default()),
        };
        self.commit_with_action(command.clone(), crate::HistoryAction::ResizeCanvas)?;
        self.apply_history(&command, true);
        if expanded {
            self.next_layer_id += 1;
        }
        Ok(true)
    }
}
#[cfg(test)]
#[path = "tests/canvas_resize_tests.rs"]
mod tests;
