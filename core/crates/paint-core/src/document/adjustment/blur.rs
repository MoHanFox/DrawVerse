use super::*;
type Color = [f32; 4];
mod effects;

// Transpose while filtering so the next pass also reads contiguous rows.
fn box_pass(src: &[Color], dst: &mut [Color], n: usize, r: usize) {
    let count = (2 * r + 1) as f64;
    for (y, row) in src.chunks_exact(n).enumerate() {
        let mut sum = [0f64; 4];
        for x in 0..n {
            if x == 0 {
                for p in &row[..=r] {
                    for c in 0..4 {
                        sum[c] += p[c] as f64;
                    }
                }
                for c in 0..4 {
                    sum[c] += row[0][c] as f64 * r as f64;
                }
            } else {
                let add = row[(x + r).min(n - 1)];
                let sub = row[x.saturating_sub(r + 1)];
                for c in 0..4 {
                    sum[c] += add[c] as f64 - sub[c] as f64;
                }
            }
            dst[x * n + y] = sum.map(|v| (v / count) as f32);
        }
    }
}

fn path_segments(s: &Adjustment, dims: [u32; 2]) -> Vec<paint_ops::BlurSegment> {
    if s.kind != 5 {
        return vec![];
    }
    // Only connected points define a direction.
    let [_, count, _, _] = s.parameters;
    let point = |x: f32, y: f32| [x * dims[0] as f32, y * dims[1] as f32];
    let mut segments = Vec::new();
    let mut strengths: Vec<f32> = Vec::with_capacity(count as usize);
    for &[x, y, parent, bend] in &s.lut[..count as usize] {
        let b = point(x, y);
        if parent < 0. {
            let strength = (1. - bend).clamp(0., 1.);
            strengths.push(strength);
            continue;
        }
        let strength = strengths[parent as usize];
        strengths.push(strength);
        let row = s.lut[parent as usize];
        let a = point(row[0], row[1]);
        let dx = b[0] - a[0];
        let dy = b[1] - a[1];
        if dx == 0. && dy == 0. {
            continue;
        }
        let mut prev = a;
        let subdivisions = if bend == 0. { 1 } else { 32 };
        for j in 1..=subdivisions {
            let t = j as f32 / subdivisions as f32;
            let k = 4. * t * (1. - t) * bend;
            let next = [a[0] + dx * t - dy * k, a[1] + dy * t + dx * k];
            segments.push((prev, next, strength));
            prev = next;
        }
    }
    segments
}

fn filter(
    mut src: Vec<Color>,
    s: &Adjustment,
    origin: [i64; 2],
    dims: [u32; 2],
    side: usize,
    executor: &dyn paint_ops::Executor,
    segments: &[paint_ops::BlurSegment],
) -> Vec<Color> {
    let r = effects::halo(s);
    let n = side + 2 * r;
    // Negative center X is reserved for the opt-in frosted Gaussian kernel.
    let effect = s.kind >= 7 || (s.kind == 3 && s.parameters[2] == -1.);
    let passes = match s.kind {
        3 if effect => 0,
        3 => 3,
        6 => 1,
        _ => 0,
    };
    let block = paint_ops::BlurBlock {
        radius: r,
        side,
        origin,
        dims,
        passes,
        segments,
        effect: effect.then_some((s.kind, s.parameters)),
    };
    if let Some(result) = executor
        .blur(&src, &block)
        .filter(|v| v.len() == side * side)
    {
        for (y, row) in result.chunks_exact(side).enumerate() {
            let start = (r + y) * n + r;
            src[start..start + side].copy_from_slice(row);
        }
        return src;
    }
    if effect {
        return effects::apply(src, s, origin, dims, side);
    }
    let mut out = vec![[0.; 4]; src.len()];
    if s.kind == 3 || s.kind == 6 {
        for i in 0..passes {
            let radius = (r + i) / passes;
            if radius > 0 {
                box_pass(&src, &mut out, n, radius);
                box_pass(&out, &mut src, n, radius);
            }
        }
        return src;
    }
    let scale = r as f32;
    for y in r..r + side {
        for x in r..r + side {
            let px = (origin[0] + x as i64) as f32 + 0.5;
            let py = (origin[1] + y as i64) as f32 + 0.5;
            let mut best = f32::INFINITY;
            let (mut dx, mut dy) = (0., 0.);
            for &(a, b, strength) in segments {
                let u = b[0] - a[0];
                let v = b[1] - a[1];
                let t = (((px - a[0]) * u + (py - a[1]) * v) / (u * u + v * v).max(1e-10))
                    .clamp(0., 1.);
                let xx = px - a[0] - u * t;
                let yy = py - a[1] - v * t;
                let dist = xx * xx + yy * yy;
                if dist < best {
                    best = dist;
                    let extent = scale * strength / u.hypot(v).max(1e-5);
                    dx = u * extent;
                    dy = v * extent;
                }
            }
            if dx == 0. && dy == 0. {
                out[y * n + x] = src[y * n + x];
                continue;
            }
            let steps = dx.abs().max(dy.abs()).ceil().clamp(1., 64.) as i32;
            let mut sum = [0f64; 4];
            for k in -steps..=steps {
                let t = k as f32 / steps as f32;
                let u = (x as f32 + dx * t).clamp(0., (n - 1) as f32);
                let v = (y as f32 + dy * t).clamp(0., (n - 1) as f32);
                let a = u as usize;
                let b = v as usize;
                let i = b * n + a;
                let j = (b + 1).min(n - 1) * n + a;
                let d = usize::from(a + 1 < n);
                let f = u - a as f32;
                let g = v - b as f32;
                for c in 0..4 {
                    let p = src[i][c] + f * (src[i + d][c] - src[i][c]);
                    let q = src[j][c] + f * (src[j + d][c] - src[j][c]);
                    sum[c] += (p + g * (q - p)) as f64;
                }
            }
            out[y * n + x] = sum.map(|v| (v / f64::from(steps * 2 + 1)) as f32);
        }
    }
    out
}

impl Document {
    pub(super) fn blur_layer(
        &self,
        layer: &Layer,
        candidate: &mut Layer,
        s: &Adjustment,
    ) -> Result<bool> {
        let r = effects::halo(s) as i64;
        let ox = i64::from(layer.appearance.offset_x);
        let oy = i64::from(layer.appearance.offset_y);
        let w = i64::from(self.width);
        let h = i64::from(self.height);
        let side = if s.kind >= 7 && self.width.max(self.height) >= 512 {
            512
        } else {
            (r.div_euclid(64) * 64).clamp(256, 768)
        };
        let mut blocks = BTreeSet::new();
        let mut add = |x: i64, y: i64, width: i64, height: i64| {
            let left = (x - r).max(-ox);
            let top = (y - r).max(-oy);
            let right = (x + width + r - 1).min(w - ox - 1);
            let bottom = (y + height + r - 1).min(h - oy - 1);
            if left > right || top > bottom {
                return;
            }
            for by in top.div_euclid(side)..=bottom.div_euclid(side) {
                for bx in left.div_euclid(side)..=right.div_euclid(side) {
                    blocks.insert((bx * side, by * side));
                }
            }
        };
        for key in layer.tiles.keys() {
            add(
                i64::from(key.signed_x()) * 64,
                i64::from(key.signed_y()) * 64,
                64,
                64,
            );
        }
        if layer.white.0 > 0
            && layer.white.1 > 0
            && (s.kind == 8 || ox != 0 || oy != 0 || layer.white != (self.width, self.height))
        {
            add(0, 0, layer.white.0.into(), layer.white.1.into());
        }
        let n = side as usize + 2 * r as usize;
        let mut changed = false;
        let dims = [self.width, self.height];
        let segments = &path_segments(s, dims);
        if s.kind == 5 && segments.is_empty() {
            return Ok(false);
        }
        let executor = self.compute.as_ref();
        let workers = std::thread::available_parallelism()
            .map_or(1, usize::from)
            .min((16_000_000 / (n * n)).clamp(1, 8));
        for batch in blocks.into_iter().collect::<Vec<_>>().chunks(workers) {
            std::thread::scope(|scope| -> Result<()> {
                let mut jobs = Vec::new();
                for &(bx, by) in batch {
                    // Each block reads its halo exclusively from the immutable original.
                    let origin = [bx + ox - r, by + oy - r];
                    let mut src = Vec::with_capacity(n * n);
                    for row in 0..n {
                        let y = (origin[1] + row as i64).clamp(0, h - 1) - oy;
                        let mut col = 0;
                        while col < n {
                            let cx = origin[0] + col as i64;
                            let x = cx.clamp(0, w - 1) - ox;
                            let key = TileCoord::from_signed(
                                x.div_euclid(64) as i32,
                                y.div_euclid(64) as i32,
                            );
                            let run = if cx < 0 {
                                (-cx) as usize
                            } else if cx >= w {
                                n - col
                            } else {
                                (64 - x.rem_euclid(64)).min(w - cx) as usize
                            };
                            let len = run.min(n - col);
                            let pixels =
                                layer.tiles.get(&key).map(|t| t.try_pixels()).transpose()?;
                            for i in 0..len {
                                let px = (cx + i as i64).clamp(0, w - 1) - ox;
                                src.push(
                                    pixels
                                        .as_ref()
                                        .map_or_else(
                                            || layer.default_pixel(px, y),
                                            |p| {
                                                p[(y.rem_euclid(64) * 64 + px.rem_euclid(64))
                                                    as usize]
                                            },
                                        )
                                        .components(),
                                );
                            }
                            col += len;
                        }
                    }
                    jobs.push((
                        bx,
                        by,
                        scope.spawn(move || {
                            filter(src, s, origin, dims, side as usize, executor, segments)
                        }),
                    ));
                }
                for (bx, by, job) in jobs {
                    let out = job
                        .join()
                        .map_err(|_| Error::ResourceLimit("blur worker"))?;
                    for ty in 0..side / 64 {
                        for tx in 0..side / 64 {
                            let x = bx + tx * 64;
                            let y = by + ty * 64;
                            if x + ox >= w || y + oy >= h || x + ox + 64 <= 0 || y + oy + 64 <= 0 {
                                continue;
                            }
                            let key = TileCoord::from_signed((x / 64) as i32, (y / 64) as i32);
                            let old = layer.tiles.get(&key).map(|t| t.try_pixels()).transpose()?;
                            let mut pixels = Vec::with_capacity(4096);
                            let mut modified = false;
                            for j in 0..64 {
                                let mut coverage = [1.; 64];
                                if self.selection.enabled() {
                                    self.selection.coverage_span(
                                        (x + ox) as f64 + 0.5,
                                        (y + oy + j) as f64 + 0.5,
                                        &mut coverage,
                                    );
                                }
                                for (i, a) in coverage.into_iter().enumerate() {
                                    let px = x + i as i64;
                                    let before = old.as_ref().map_or_else(
                                        || layer.default_pixel(px, y + j),
                                        |p| p[j as usize * 64 + i],
                                    );
                                    let next = if a > 0.
                                        && (0..w).contains(&(px + ox))
                                        && (0..h).contains(&(y + j + oy))
                                    {
                                        let mut raw = out[(y + j - by + r) as usize * n
                                            + (px - bx + r) as usize];
                                        let alpha = raw[3].clamp(0., 1.);
                                        raw[3] = alpha;
                                        for c in &mut raw[..3] {
                                            *c = c.clamp(0., alpha);
                                        }
                                        let after = Pixel::from_premultiplied(raw)?;
                                        if a == 1. {
                                            after
                                        } else {
                                            before.mix(after, a)
                                        }
                                    } else {
                                        before
                                    };
                                    modified |= before != next;
                                    pixels.push(next);
                                }
                            }
                            if modified {
                                let tile = Arc::new(Tile::from_pixels(pixels)?);
                                self.pool.attach(&tile)?;
                                candidate.tiles.insert(key, tile);
                                self.pool.trim()?;
                                changed = true;
                            }
                        }
                    }
                }
                Ok(())
            })?;
        }
        Ok(changed)
    }
}
