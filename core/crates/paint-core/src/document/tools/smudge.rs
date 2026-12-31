use super::*;
use crate::selection::TileCoverage;

pub(super) struct SmudgeDab {
    pixels: Vec<Pixel>,
    x: i64,
    y: i64,
    width: usize,
    pub(super) finger: bool,
    pub(super) colored: bool,
}
impl SmudgeDab {
    pub(super) fn at(&self, x: i64, y: i64) -> Pixel {
        self.pixels[(y - self.y) as usize * self.width + (x - self.x) as usize]
    }
}
impl Document {
    pub(super) fn prepare_smudge(
        &self,
        stroke: &Stroke,
        point: InputPoint,
        x0: i64,
        y0: i64,
        x1: i64,
        y1: i64,
    ) -> Result<Option<SmudgeDab>> {
        let BrushMode::Smudge {
            all_layers,
            finger_painting,
            ..
        } = stroke.brush.mode
        else {
            return Ok(None);
        };
        let layer = self
            .layer(stroke.layer)
            .ok_or(Error::LayerNotFound(stroke.layer))?;
        let finger = stroke.first_dab && finger_painting;
        let dual = stroke
            .program
            .dual
            .as_ref()
            .filter(|d| finger && d.step().is_none() && d.color.enabled());
        let appearance = layer.appearance;
        let mut colored = false;
        let finger_color = if let Some(dual) = dual {
            let program = &stroke.program;
            let speed_size = program
                .factor_all(
                    stroke.speed,
                    point.tangential_pressure,
                    stroke.dab_distance as f32,
                    point.tilt_magnitude(),
                    point.rotation_unit(),
                    BrushProgram::direction_unit(stroke.direction),
                    stroke.fade_index,
                )
                .0;
            let base_radius = f64::from(
                stroke.brush.radius
                    * stroke.shape_sample.size
                    * if program.tip.pressure_size {
                        program.size_pressure(point.pressure)
                    } else {
                        1.
                    },
            ) * f64::from(speed_size);
            let radius = base_radius * f64::from(stroke.taper_factors.diameter);
            let geometry = program.dab_geometry(
                point,
                if stroke.program.tip_dynamics.angle() == crate::AngleControl::InitialDirection {
                    stroke.initial_direction
                } else {
                    stroke.tip_direction
                },
                stroke.shape_sample,
            );
            let mask = if radius > 0. && program.has_mask() {
                program.mask_dab_with_geometry(radius, geometry)
            } else {
                None
            };
            let texture = program.texture_dab(point, geometry);
            let paper = program.texture.as_ref().is_some_and(|t| t.document_space());
            let flow = program.tip.flow
                * if program.tip.pressure_flow {
                    program.flow_pressure(point.pressure)
                } else {
                    1.
                };
            let limit = program.opacity_pressure(point.pressure).unwrap_or(1.)
                * stroke.taper_factors.opacity;
            let plan = dual
                .dab(
                    point,
                    stroke.direction,
                    stroke.random_stroke,
                    stroke.random_index.saturating_sub(1),
                    stroke.random_child,
                    base_radius,
                    f64::from(speed_size),
                )
                .scaled(stroke.taper_factors.diameter);
            let secondary = if dual.color.use_background() {
                stroke.brush.background_color
            } else {
                stroke.brush.color
            };
            Some(move |x: i64, y: i64| -> Result<Pixel> {
                let wx = x as f64 + f64::from(appearance.offset_x) + 0.5;
                let wy = y as f64 + f64::from(appearance.offset_y) + 0.5;
                let primary = if radius <= 0. {
                    0.
                } else {
                    let shape = if let Some(mask) = &mask {
                        mask.coverage(wx - point.x, wy - point.y)
                    } else {
                        program.procedural_coverage_with_geometry(
                            wx - point.x,
                            wy - point.y,
                            radius,
                            geometry,
                        )
                    };
                    shape
                        * flow
                        * if paper {
                            1.
                        } else {
                            texture.as_ref().map_or(1., |t| t.coverage(wx, wy))
                        }
                } * limit;
                let mut second = 0.;
                for child in 0..plan.count() {
                    let amount = plan.coverage(child, wx, wy) * limit;
                    second += amount * (1. - second);
                }
                Ok(dual.color.compose(
                    stroke.color_sample.scaled(primary),
                    primary,
                    secondary,
                    second,
                    (wx as u32, wy as u32),
                    stroke.random_stroke,
                ))
            })
        } else {
            None
        };
        let width = (x1 - x0) as usize;
        let height = (y1 - y0) as usize;
        let mut pixels = Vec::with_capacity(width * height);
        let sample = |x: i64, y: i64| -> Result<Pixel> {
            if x < 0 || y < 0 || x >= i64::from(self.width) || y >= i64::from(self.height) {
                return Ok(Pixel::TRANSPARENT);
            }
            if all_layers {
                self.try_pixel(x as u32, y as u32)
            } else {
                layer.canvas_pixel(x as u32, y as u32)
            }
        };
        let (dx, dy) = (
            point.x - stroke.last_carrier.x,
            point.y - stroke.last_carrier.y,
        );
        // Read contiguous source spans before writing the dab. One tile pin
        // serves up to 64 pixels, including both taps of fractional shifts.
        if !finger && !all_layers {
            let left = (x0 as f64 - dx).floor() as i64;
            let right = (x1 as f64 - 1. - dx).floor() as i64 + 2;
            let read = |y: i64| -> Result<Vec<Pixel>> {
                let mut row = vec![Pixel::TRANSPARENT; (right - left) as usize];
                let from = left.max(0);
                let to = right.min(i64::from(self.width));
                if y >= 0 && y < i64::from(self.height) && from < to {
                    let data = layer.read_canvas_row(from as u32, y as u32, (to - from) as u32)?;
                    row[(from - left) as usize..(to - left) as usize].copy_from_slice(&data);
                }
                Ok(row)
            };
            let taps: Vec<_> = (x0..x1)
                .map(|x| {
                    let sx = x as f64 - dx;
                    (
                        (sx.floor() as i64 - left) as usize,
                        (sx - sx.floor()) as f32,
                    )
                })
                .collect();
            let mut previous = None;
            for y in y0..y1 {
                let sy = y as f64 - dy;
                let iy = sy.floor() as i64;
                let fy = (sy - iy as f64) as f32;
                let top = match previous.take() {
                    Some((n, row)) if n == iy => row,
                    _ => read(iy)?,
                };
                if fy == 0. && dx.fract() == 0. {
                    pixels.extend_from_slice(&top[..width]);
                    continue;
                }
                let bottom = if fy == 0. { None } else { Some(read(iy + 1)?) };
                for &(i, fx) in &taps {
                    let get = |row: &[Pixel]| {
                        if fx == 0. {
                            row[i]
                        } else {
                            row[i].mix(row[i + 1], fx)
                        }
                    };
                    let a = get(&top);
                    pixels.push(bottom.as_ref().map_or(a, |b| a.mix(get(b), fy)));
                }
                previous = bottom.map(|b| (iy + 1, b));
            }
            return Ok(Some(SmudgeDab {
                pixels,
                x: x0,
                y: y0,
                width,
                finger,
                colored,
            }));
        }
        for y in y0..y1 {
            for x in x0..x1 {
                if finger {
                    pixels.push(if let Some((tone, _)) = stroke.mask_paint {
                        Pixel::from_straight([0., 0., 0., tone])?
                    } else if let Some(color) = &finger_color {
                        colored = true;
                        color(x, y)?
                    } else {
                        stroke.color_sample
                    });
                    continue;
                }
                let sx = x as f64 - dx;
                let sy = y as f64 - dy;
                let ix = sx.floor() as i64;
                let iy = sy.floor() as i64;
                let fx = (sx - ix as f64) as f32;
                let fy = (sy - iy as f64) as f32;
                let top = if fx == 0. {
                    sample(ix, iy)?
                } else {
                    sample(ix, iy)?.mix(sample(ix + 1, iy)?, fx)
                };
                let result = if fy == 0. {
                    top
                } else {
                    let bottom = if fx == 0. {
                        sample(ix, iy + 1)?
                    } else {
                        sample(ix, iy + 1)?.mix(sample(ix + 1, iy + 1)?, fx)
                    };
                    top.mix(bottom, fy)
                };
                pixels.push(result);
            }
        }
        Ok(Some(SmudgeDab {
            pixels,
            x: x0,
            y: y0,
            width,
            finger,
            colored,
        }))
    }
}

impl Document {
    // Stage changed destination tiles before writing. The dab reads
    // immutable old pixels even when source and destination overlap.
    #[allow(clippy::too_many_arguments)]
    pub(super) fn smudge_round_tiles(
        &mut self,
        before: &mut BTreeMap<TileCoord, Option<Arc<Tile>>>,
        index: usize,
        point: InputPoint,
        (shift_x, shift_y): (f64, f64),
        flow: f32,
        (core, width): (f64, f64),
        (x0, y0, x1, y1): (i64, i64, i64, i64),
        textured: bool,
        device_stamp: Option<paint_ops::Stamp<'_>>,
        selected: bool,
        locked: bool,
        finger: bool,
        strength: impl Fn(f64, f64, bool) -> f32 + Sync,
    ) -> Result<Option<bool>> {
        let (dx, dy) = (shift_x.ceil() as i64, shift_y.ceil() as i64);
        let (extra_x, extra_y) = (
            i64::from(shift_x.fract() != 0.),
            i64::from(shift_y.fract() != 0.),
        );
        let outer = if textured {
            f64::INFINITY
        } else {
            core + 8. * width.max(0.25)
        };
        let layer = &self.layers[index];
        let (canvas_w, canvas_h) = (i64::from(self.width), i64::from(self.height));
        let rows = (y1 - 1) / 64 - y0 / 64 + 1;
        let workers = if rows >= 8 {
            std::thread::available_parallelism()
                .map_or(1, usize::from)
                .min(16)
                .min(rows as usize)
        } else {
            1
        };
        // Publish only after every page has read the same pre-dab snapshot.
        let device = device_stamp.and_then(|stamp| {
            let mut output = Vec::new();
            let mut coords = (y0 / 64..=(y1 - 1) / 64)
                .flat_map(|ty| (x0 / 64..=(x1 - 1) / 64).map(move |tx| (tx, ty)))
                .peekable();
            let capacity = self.compute.scalar_stamp_capacity();
            let page_limit = if !selected && !finger && stamp.darken.is_none()
                && self.options.max_resident_tiles >= 8192 && capacity > 512 {
                capacity.min(1024)
            } else { 256 };
            while coords.peek().is_some() {
                let mut selections = Vec::new();
                let mut sources = Vec::new();
                let mut tiles = Vec::new();
                for (tx, ty) in coords.by_ref() {
                    let get = |x: i64, y: i64| {
                        layer.tiles.get(&TileCoord::from_signed(x as i32, y as i32))
                    };
                    let u = tx + (-dx).div_euclid(64);
                    let v = ty + (-dy).div_euclid(64);
                    let rx = i64::from(dx.rem_euclid(64) != 0 || extra_x != 0);
                    let ry = i64::from(dy.rem_euclid(64) != 0 || extra_y != 0);
                    let src = [
                        get(tx, ty),
                        get(u, v),
                        get(u + rx, v),
                        get(u, v + ry),
                        get(u + rx, v + ry),
                    ];
                    if !finger && layer.white == (0, 0) && src.iter().all(Option::is_none) {
                        continue;
                    }
                    let solid = |t: Option<&Arc<Tile>>| {
                        t.map_or(Some(Pixel::TRANSPARENT), |v| v.solid_color())
                    };
                    if !finger
                        && src.iter().all(Option::is_none)
                        && tx * 64 - dx >= 0
                        && ty * 64 - dy >= 0
                        && ((tx + 1) * 64).max((tx + 1) * 64 - dx + extra_x)
                            <= i64::from(layer.white.0)
                        && ((ty + 1) * 64).max((ty + 1) * 64 - dy + extra_y)
                            <= i64::from(layer.white.1)
                    {
                        continue;
                    }
                    if !finger && layer.white == (0, 0) {
                        if let Some(color) = solid(src[0]) {
                            let inside = tx * 64 - dx >= 0
                                && ty * 64 - dy >= 0
                                && (tx + 1) * 64 - dx + extra_x <= canvas_w
                                && (ty + 1) * 64 - dy + extra_y <= canvas_h;
                            if (inside || color == Pixel::TRANSPARENT)
                                && src[1..].iter().all(|&t| solid(t) == Some(color))
                            {
                                continue;
                            }
                        }
                    }
                    if selected {
                        match self.selection_cache.tile(&self.selection, tx * 64, ty * 64) {
                            TileCoverage::Empty => continue,
                            TileCoverage::Full => selections.push(None),
                            TileCoverage::Partial(p) => selections.push(Some(p)),
                        }
                    }
                    let ids = src.map(|t| {
                        t.map_or(0, |t| {
                            if t.solid_color() == Some(Pixel::WHITE) {
                                paint_ops::WHITE_SOURCE
                            } else {
                                t.id
                            }
                        })
                    });
                    sources.push(src);
                    tiles.push(paint_ops::StampTile {
                        implicit_coat: false,
                        xy: [tx as u32, ty as u32],
                        versions: [ids[0], 0, 0],
                        next: [Tile::reserve_id(), 0],
                        taps: [ids[1], ids[2], ids[3], ids[4]],
                    });
                    if tiles.len() == page_limit {
                        break;
                    }
                }
                if tiles.is_empty() {
                    continue;
                }
                let mut stamp = paint_ops::Stamp {
                    selection: &selections,
                    ..stamp
                };
                // Bilinear sampling and smudge interpolation are linear in
                // premultiplied RGBA. Include every neighboring source and
                // implicit paper, not just the destination tile.
                let mut pigment = (layer.white != (0, 0)).then_some(Pixel::WHITE);
                stamp.compact = !finger && sources.iter().flatten().flatten().all(|tile| {
                    let Some(ink) = tile.single_ink() else { return false };
                    ink == Pixel::TRANSPARENT || *pigment.get_or_insert(ink) == ink
                });
                let pigment = pigment.unwrap_or(Pixel::WHITE);
                // Preserve the pigment for a future GPU transition to color.
                if stamp.compact { stamp.color = pigment.components(); }
                stamp.defer_coverage = !selected && (!stamp.compact || layer.white == (0, 0))
                    && self.options.max_resident_tiles>=8192;
                // Only scalar transport has room for the larger neighborhood.
                // All subpages still sample the same immutable pre-dab layer.
                let batch = if stamp.compact { page_limit } else { 256 };
                let mut page = Vec::with_capacity(tiles.len());
                for (part, chunk) in tiles.chunks(batch).enumerate() {
                    page.extend(self.compute.stamp(&stamp, chunk, &|i, k| {
                        let pixels = sources[part * batch + i][k]?.try_pixels().ok()?;
                        Some(pixels.iter().map(|p| p.components()).collect())
                    })?);
                }
                if page.len() != tiles.len() {
                    return None;
                }
                for (tile, r) in tiles.iter().zip(page) {
                    let coord = TileCoord::from_signed(tile.xy[0] as i32, tile.xy[1] as i32);
                    if let Some(snapshot) = r.pending {
                        let value = if stamp.compact {
                            Tile::pending_plane(tile.next[0], snapshot,
                                Some((&stamp, coord, pigment, false, None)))
                        } else {
                            Tile::pending_rgba(tile.next[0], snapshot)
                        };
                        output.push((coord, Arc::new(value)));
                    } else if let Some(alpha) = r.alpha {
                        output.push((
                            coord,
                            Arc::new(Tile::compact(tile.next[0], pigment, alpha)),
                        ));
                    } else if let Some(values) = r.color {
                        output.push((
                            coord,
                            Arc::new(
                                Tile::with_id(
                                    values.into_iter().map(Pixel::from_device).collect(),
                                    tile.next[0],
                                )
                                .ok()?,
                            ),
                        ));
                    }
                }
            }
            Some(output)
        });
        let bands = if let Some(output) = device {
            let changed = !output.is_empty();
            for (coord, tile) in output {
                if !self.layers[index].tiles.contains_key(&coord)
                    && self.tile_count() >= self.options.max_document_tiles
                {
                    return Err(Error::ResourceLimit(
                        "logical document tile limit; entire stroke rolled back",
                    ));
                }
                self.pool.attach(&tile)?;
                let previous = self.layers[index].tiles.insert(coord, tile);
                before.entry(coord).or_insert(previous);
                self.dirty_tile(coord);
                self.pool.trim()?;
            }
            return Ok(Some(changed));
        } else {
            if finger || selected || locked || layer.white != (0, 0) {
                return Ok(None);
            }
            // Pin each tile once, before the workers contend on the page LRU.
            // Both footprints may overlap, including across worker boundaries.
            let mut pins = BTreeMap::new();
            for (sx, sy, ex, ey) in [(0, 0, 0, 0), (dx, dy, extra_x, extra_y)] {
                for ty in (y0 - sy).div_euclid(64)..=(y1 - 1 - sy + ey).div_euclid(64) {
                    for tx in (x0 - sx).div_euclid(64)..=(x1 - 1 - sx + ex).div_euclid(64) {
                        let key = TileCoord::from_signed(tx as i32, ty as i32);
                        if let Some(tile) = layer.tiles.get(&key) {
                            if let std::collections::btree_map::Entry::Vacant(slot) =
                                pins.entry(key)
                            {
                                slot.insert(tile.try_pixels()?);
                            }
                        }
                    }
                }
            }
            // All workers read the same immutable layer. Do not publish writes
            // until every band has finished, preserving transport across seams.
            let render = |lane: usize| -> Result<Vec<(TileCoord, Vec<Pixel>)>> {
                let mut output = Vec::new();
                for ty in (y0 / 64 + lane as i64..=(y1 - 1) / 64).step_by(workers) {
                    for tx in x0 / 64..=(x1 - 1) / 64 {
                        let (ox, oy) = (tx * 64, ty * 64);
                        let ax = (ox as f64 + 32. - point.x).abs();
                        let ay = (oy as f64 + 32. - point.y).abs();
                        if (ax - 31.5).max(0.).hypot((ay - 31.5).max(0.)) > outer + 1e-7 {
                            continue;
                        }
                        let full = (ax + 31.5).hypot(ay + 31.5) < core - 1e-7;
                        let coord = TileCoord::from_signed(tx as i32, ty as i32);
                        let src = pins.get(&coord).cloned();
                        let mut pixels = None;
                        let mut left = x0.max(ox);
                        let end = x1.min(ox + 64);
                        while left < end {
                            let u = (left - dx).div_euclid(64);
                            let right = end.min(((u + 1) * 64 + dx - extra_x).max(left + 1));
                            let mut top = y0.max(oy);
                            while top < y1.min(oy + 64) {
                                let v = (top - dy).div_euclid(64);
                                let bottom = y1
                                    .min(oy + 64)
                                    .min(((v + 1) * 64 + dy - extra_y).max(top + 1));
                                // Split at both tap boundaries. Each tap then uses one
                                // immutable tile throughout this rectangle.
                                let tap = |x: i64, y: i64| {
                                    let key = TileCoord::from_signed(
                                        x.div_euclid(64) as i32,
                                        y.div_euclid(64) as i32,
                                    );
                                    (
                                        pins.get(&key),
                                        (y.rem_euclid(64) * 64 + x.rem_euclid(64)) as usize,
                                    )
                                };
                                let (sx, sy) = (left - dx, top - dy);
                                let taps = if extra_x == 0 && extra_y == 0 {
                                    [tap(sx, sy); 4]
                                } else {
                                    [
                                        tap(sx, sy),
                                        tap(sx + extra_x, sy),
                                        tap(sx, sy + extra_y),
                                        tap(sx + extra_x, sy + extra_y),
                                    ]
                                };
                                if src.is_some() || taps.iter().any(|t| t.0.is_some()) {
                                    for y in top..bottom {
                                        let py = y as f64 + 0.5 - point.y;
                                        let row = ((y - oy) * 64 + left - ox) as usize;
                                        // A fully covered, integral translation is a contiguous
                                        // row mix. Keep the four-tap path for edges and subpixels.
                                        if full
                                            && !textured
                                            && extra_x == 0
                                            && extra_y == 0
                                            && sx >= 0
                                            && right - dx <= canvas_w
                                            && (0..canvas_h).contains(&(y - dy))
                                        {
                                            if let (Some(a), Some(b)) = (&src, taps[0].0) {
                                                let n = (right - left) as usize;
                                                let read = taps[0].1 + (y - top) as usize * 64;
                                                let dst = &a[row..row + n];
                                                let input = &b[read..read + n];
                                                if (flow == 0.5 || flow == 1.) && dst == input {
                                                    continue;
                                                }
                                                let mut mixed = [Pixel::TRANSPARENT; 64];
                                                for ((out, &base), &sample) in
                                                    mixed[..n].iter_mut().zip(dst).zip(input)
                                                {
                                                    *out = base.mix(sample, flow);
                                                }
                                                if mixed[..n] != *dst {
                                                    pixels.get_or_insert_with(|| a.to_vec())
                                                        [row..row + n]
                                                        .copy_from_slice(&mixed[..n]);
                                                }
                                                continue;
                                            }
                                        }
                                        let fy = ((y as f64 - shift_y) - (y - dy) as f64) as f32;
                                        for k in 0..(right - left) as usize {
                                            let x = left + k as i64;
                                            let a = src
                                                .as_ref()
                                                .map_or(Pixel::TRANSPARENT, |p| p[row + k]);
                                            let read = (y - top) as usize * 64 + k;
                                            let sample = |i: usize| {
                                                let xx = x - dx + (i as i64 & 1);
                                                let yy = y - dy + (i as i64 >> 1);
                                                if xx < 0
                                                    || yy < 0
                                                    || xx >= canvas_w
                                                    || yy >= canvas_h
                                                {
                                                    return Pixel::TRANSPARENT;
                                                }
                                                let (tile, offset) = taps[i];
                                                tile.map_or(Pixel::TRANSPARENT, |p| {
                                                    p[offset + read]
                                                })
                                            };
                                            let b = if extra_x == 0 && extra_y == 0 {
                                                sample(0)
                                            } else {
                                                let fx =
                                                    ((x as f64 - shift_x) - (x - dx) as f64) as f32;
                                                let line = |i| {
                                                    if fx == 0. {
                                                        sample(i)
                                                    } else {
                                                        sample(i).mix(sample(i + 1), fx)
                                                    }
                                                };
                                                if fy == 0. {
                                                    line(0)
                                                } else {
                                                    line(0).mix(line(2), fy)
                                                }
                                            };
                                            // Transparent and white pairs are invariant for every
                                            // strength. Avoid sampling the tip on these plateaus.
                                            if a == b
                                                && (a == Pixel::TRANSPARENT || a == Pixel::WHITE)
                                            {
                                                continue;
                                            }
                                            let px = x as f64 + 0.5 - point.x;
                                            let d = px * px + py * py;
                                            if !full && d > outer * outer + 1e-6 {
                                                continue;
                                            }
                                            let inside = full || d < core * core - 1e-6;
                                            let amount = if inside && !textured {
                                                flow
                                            } else {
                                                strength(x as f64 + 0.5, y as f64 + 0.5, inside)
                                            };
                                            if amount == 0. {
                                                continue;
                                            }
                                            if a == b && (amount == 0.5 || amount == 1.) {
                                                continue;
                                            }
                                            let result = a.mix(b, amount);
                                            if result != a {
                                                pixels.get_or_insert_with(|| {
                                                    src.as_ref().map_or_else(
                                                        || vec![Pixel::TRANSPARENT; 4096],
                                                        |p| p.to_vec(),
                                                    )
                                                })[row + k] = result;
                                            }
                                        }
                                    }
                                }
                                top = bottom;
                            }
                            left = right;
                        }
                        if let Some(values) = pixels {
                            output.push((coord, values));
                        }
                    }
                }
                Ok(output)
            };
            let bands = std::thread::scope(|scope| -> Result<Vec<_>> {
                let mut handles = Vec::new();
                for lane in 1..workers {
                    let render = &render;
                    handles.push(
                        std::thread::Builder::new()
                            .spawn_scoped(scope, move || render(lane))
                            .map_err(|_| Error::ResourceLimit("smudge worker unavailable"))?,
                    );
                }
                let mut bands = vec![render(0)?];
                for handle in handles {
                    bands.push(
                        handle
                            .join()
                            .map_err(|_| Error::ResourceLimit("smudge worker failed"))??,
                    );
                }
                Ok(bands)
            })?;
            bands
        };
        let mut changed = false;
        // Equal output blocks may share the same immutable upload. Samples
        // only choose a candidate. Compare the full block before reuse.
        let mut shared = std::collections::HashMap::<_, Arc<Tile>>::new();
        for band in bands {
            for (coord, values) in band {
                let current = self.layers[index].tiles.get(&coord);
                if current.is_none() && self.tile_count() >= self.options.max_document_tiles {
                    return Err(Error::ResourceLimit(
                        "logical document tile limit; entire stroke rolled back",
                    ));
                }
                before.entry(coord).or_insert_with(|| current.cloned());
                let key = [0, 31, 2047, 4095].map(|i| values[i].components().map(f32::to_bits));
                let tile = if let Some(t) = shared.get(&key).filter(|t| {
                    t.try_pixels()
                        .is_ok_and(|data| data.as_ref().as_ref() == values.as_slice())
                }) {
                    t.clone()
                } else {
                    let t = Arc::new(Tile::from_pixels(values)?);
                    self.pool.attach(&t)?;
                    shared.insert(key, t.clone());
                    t
                };
                self.layers[index].tiles.insert(coord, tile);
                self.dirty_tile(coord);
                self.pool.trim()?;
                changed = true;
            }
        }
        Ok(Some(changed))
    }
}
