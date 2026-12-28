use super::*;

/// A circular tip has unit gradient. Its zero-hardness Gaussian depends
/// only on squared distance, so it needs no per-pixel square root.
#[inline]
pub(crate) fn round_coverage(dx: f64, dy: f64, (core, width): (f64, f64)) -> f32 {
    let width = width.max(0.25);
    let d2 = dx * dx + dy * dy;
    let u2 = if core == 0. {
        d2 / (width * width)
    } else {
        if d2 <= core * core {
            return 1.;
        }
        let u = (d2.sqrt() - core) / width;
        u * u
    };
    let mut g = (1. - u2 / 64.).max(0.);
    for _ in 0..6 {
        g *= g;
    }
    g as f32
}

struct RenderedTile {
    base: Option<Arc<Box<[Pixel]>>>,
    on_white: bool,
    ids: Option<[u64; 2]>,
    alpha: Option<Vec<f32>>,
    amounts: Option<Vec<f32>>,
    coord: TileCoord,
    pixels: Option<Vec<Pixel>>,
    ledger: Option<Vec<Pixel>>,
}

impl Document {
    /// Independent tile rows share only immutable snapshots. Publish one
    /// bounded page at a time, keeping the original tiles for stroke undo.
    #[allow(clippy::too_many_arguments)]
    pub(super) fn paint_round_tiles(
        &mut self,
        scratch: &mut std::sync::Mutex<Vec<Vec<Pixel>>>,
        before: &mut BTreeMap<TileCoord, Option<Arc<Tile>>>,
        coverage: &mut BTreeMap<TileCoord, Arc<Tile>>,
        index: usize,

        (x0, y0, x1, y1): (i64, i64, i64, i64),
        color: Pixel,
        erase: bool,
        permanent_erase: bool,
        flow: f32,
        cap: Option<(f32, f32)>,
        airbrush: Option<(f32, f32)>,
        wet_ink: Option<&(dyn Fn(f64, f64) -> Pixel + Sync)>,
        device_stamp: Option<paint_ops::Stamp<'_>>,
        texture: impl Fn(f64, f64) -> (f32, f32) + Sync,
    ) -> Result<bool> {
        let mut changed = false;
        let workers = std::thread::available_parallelism()
            .map_or(1, usize::from)
            .min(16);
        let mut tile_count = self.tile_count();
        // A plain Gaussian can blend directly into resident scalar planes.
        // Keep the GPU for textured tips and pressure ledgers.
        let local = device_stamp.as_ref().is_some_and(|s| !erase && cap.is_none() && color.alpha() == 1. && wet_ink.is_none()
            && s.profile[0] == 0. && s.profile[1] >= 128. && s.image[0] == 0
            && s.period[0] == 0 && s.darken.is_none() && s.paired.is_none()
            && s.tip_burn.is_none() && workers >= 4);
        let mut coords = (y0.div_euclid(64)..=(y1 - 1).div_euclid(64))
            .flat_map(|ty| (x0.div_euclid(64)..=(x1 - 1).div_euclid(64)).map(move |tx| (tx, ty)));
        // Boundary tiles can contain both implicit white and transparent pixels.
        // Isolate them so a single partial row cannot invalidate a whole page.
        let white = self.layers[index].white;
        let mut edges = Vec::new();
        // At most 64 MiB, or one eighth of a small document's tile budget.
        let reuse_limit = (self.options.max_resident_tiles / 8).min(1024);
        let mut page_size = if local { (workers * 256).min(4096) } else { 512 };
        loop {
            let mut page: Vec<_> = coords
                .by_ref()
                .filter(|&(tx, ty)| {
                    if !permanent_erase || self.layers[index].white != (0, 0) {
                        return true;
                    }
                    let coord = TileCoord::from_signed(tx as i32, ty as i32);
                    self.layers[index].tiles.contains_key(&coord)
                        || (cap.is_some() && before.get(&coord).is_some_and(Option::is_some))
                })
                .take(page_size)
                .collect();
            if device_stamp.is_some() && white != (0, 0) {
                page.retain(|&(x, y)| {
                    let partial = x * 64 < i64::from(white.0) && y * 64 < i64::from(white.1)
                        && ((x + 1) * 64 > i64::from(white.0) || (y + 1) * 64 > i64::from(white.1));
                    if partial {
                        edges.push((x, y));
                        false
                    } else {
                        true
                    }
                });
            }
            let boundary = page.is_empty();
            if boundary {
                if edges.is_empty() { break; }
                page = edges.split_off(edges.len().saturating_sub(512));
            }
            let layer = &self.layers[index];
            let render = |chunk: &[(i64, i64)]| -> Result<Vec<RenderedTile>> {
                let mut out = Vec::new();
                for &(tx, ty) in chunk {
                    let coord = TileCoord::from_signed(tx as i32, ty as i32);
                    let (ox, oy) = (tx * 64, ty * 64);
                    let current = layer.tiles.get(&coord);
                    // Select storage per tile. Only a tile containing other ink
                    // needs four channels, even when it shares a page with blank tiles.
                    if local && !boundary {
                        let stamp = device_stamp.as_ref().unwrap();
                        let on_white = ox < i64::from(white.0) && oy < i64::from(white.1);
                        let plane = current.and_then(|t| t.ink_plane());
                        let scalar = current.is_none() || plane.as_ref()
                            .is_some_and(|(ink, _, white)| *ink == color && *white == on_white);
                        // Accumulate source-over opacity while the ink stays constant.
                        // Under a small paging budget avoid pinning additional bases.
                        let defer = !scalar && reuse_limit == 1024;
                        let (mut alpha, base) = if defer {
                            let tile = current.unwrap();
                            if let Some((a, base)) = tile.coat_for(color) {
                                (Some(a.as_ref().clone()), Some(base))
                            } else {
                                (Some(vec![0.;4096]), Some(tile.try_pixels()?))
                            }
                        } else {
                            (scalar.then(|| plane.as_ref()
                                .map_or_else(|| vec![0.;4096], |(_, a, _)| a.as_ref().clone())), None)
                        };
                        let src = if alpha.is_some() { None } else { Some(current.unwrap().try_pixels()?) };
                        let full = ox >= x0 && ox + 64 <= x1 && oy >= y0 && oy + 64 <= y1;
                        let mut pixels = src.as_ref().map(|p| {
                            let recycled = scratch.lock().unwrap_or_else(|e| e.into_inner()).pop();
                            let mut out = recycled.unwrap_or_else(|| vec![Pixel::TRANSPARENT; 4096]);
                            if !full { out.copy_from_slice(p); }
                            out
                        });
                        let width = stamp.profile[1];
                        let inv = 1. / (64. * width * width);
                        let left = (x0 - ox).max(0) as usize;
                        let right = (x1 - ox).min(64) as usize;
                        let ink = color.components();
                        let mut weights = [0f32; 64];
                        for row in (y0 - oy).max(0)..(y1 - oy).min(64) {
                            let dy = (oy + row) as f32 + 0.5 - stamp.center[1];
                            for (i, a) in weights[left..right].iter_mut().enumerate() {
                                let dx = (ox as usize + left + i) as f32 + 0.5 - stamp.center[0];
                                let mut g = 1. - (dx * dx + dy * dy) * inv;
                                for _ in 0..6 { g *= g; }
                                *a = g * stamp.flow;
                            }
                            let start = row as usize * 64;
                            let range = start + left..start + right;
                            if let Some(values) = alpha.as_mut() {
                                for (v, &a) in values[range].iter_mut().zip(&weights[left..right]) {
                                    *v = a + *v * (1. - a);
                                }
                            } else if let (Some(values), Some(base)) = (pixels.as_mut(), &src) {
                                for ((v, old), &a) in values[range.clone()].iter_mut()
                                    .zip(&base[range]).zip(&weights[left..right]) {
                                    let old = old.components();
                                    *v = Pixel::from_device(std::array::from_fn(|k|
                                        ink[k] * a + old[k] * (1. - a)));
                                }
                            }
                        }
                        if let (Some(old), Some(new)) = (&plane, &alpha) {
                            if scalar && old.1.as_ref() == new { continue; }
                        }
                        out.push(RenderedTile { coord, on_white, alpha, pixels, base,
                            ids: None, amounts: None, ledger: None });
                        continue;
                    }
                    let original = if cap.is_some() {
                        before.get(&coord).map_or(current, Option::as_ref)
                    } else {
                        current
                    };
                    let src = current.map(|t| t.try_pixels()).transpose()?;
                    let base = if cap.is_none() || !before.contains_key(&coord) {
                        src.clone()
                    } else {
                        original.map(|t| t.try_pixels()).transpose()?
                    };
                    let uniform =
                        if ox >= i64::from(layer.white.0) || oy >= i64::from(layer.white.1) {
                            Some(Pixel::TRANSPARENT)
                        } else if ox + 64 <= i64::from(layer.white.0)
                            && oy + 64 <= i64::from(layer.white.1)
                        {
                            Some(Pixel::WHITE)
                        } else {
                            None
                        };
                    let prior = if cap.is_some() {
                        coverage.get(&coord).map(|t| t.try_pixels()).transpose()?
                    } else {
                        None
                    };
                    // A full tile over a transparent stroke base does not need
                    // source-over arithmetic or a clone followed by 4096 edits.
                    // Stream the new pixels and pressure ledger once.
                    if wet_ink.is_none()
                        && !erase
                        && base.is_none()
                        && uniform == Some(Pixel::TRANSPARENT)
                        && ox >= x0
                        && oy >= y0
                        && ox + 64 <= x1
                        && oy + 64 <= y1
                        && airbrush.is_none()
                    {
                        if let Some((pressure, opacity)) = cap {
                            let mut pixels = Vec::with_capacity(4096);
                            let mut ledger = Vec::with_capacity(4096);
                            let mut painted = false;
                            let mut recorded = false;
                            for row in 0..64 {
                                let py = (oy + row) as f64 + 0.5;
                                for col in 0..64 {
                                    let px = (ox + col) as f64 + 0.5;
                                    let i = (row * 64 + col) as usize;
                                    let (shape, paper) = texture(px, py);
                                    let old = prior.as_ref().map_or(Pixel::TRANSPARENT, |p| p[i]);
                                    let prev = src.as_ref().map_or(Pixel::TRANSPARENT, |p| p[i]);
                                    if shape == 0. || paper == 0. {
                                        ledger.push(old);
                                        pixels.push(prev);
                                        continue;
                                    }
                                    let a = old.alpha()
                                        + shape * flow * (pressure - old.alpha()).max(0.);
                                    let after = color.scaled(a * opacity * paper);
                                    recorded |= a != old.alpha();
                                    painted |= prev != after;
                                    ledger.push(Pixel::from_straight([0., 0., 0., a])?);
                                    pixels.push(after);
                                }
                            }
                            out.push(RenderedTile {
                                base: None,
                                on_white: false,
                                ids: None,
                                alpha: None,
                                amounts: None,
                                coord,
                                pixels: painted.then_some(pixels),
                                ledger: recorded.then_some(ledger),
                            });
                            continue;
                        }
                    }
                    let mut pixels = None;
                    let mut ledger = None;
                    for y in y0.max(oy)..y1.min(oy + 64) {
                        let py = y as f64 + 0.5;
                        for x in x0.max(ox)..x1.min(ox + 64) {
                            let px = x as f64 + 0.5;
                            let (shape, paper) = texture(px, py);
                            if shape == 0. || paper == 0. {
                                continue;
                            }
                            let i = ((y - oy) * 64 + x - ox) as usize;
                            let mut paint_color = color;
                            let amount = if let Some(sample) = wet_ink {
                                let ink = sample(px, py);
                                if let Some((pressure, opacity)) = cap {
                                    let old = prior.as_ref().map_or(Pixel::TRANSPARENT, |p| p[i]);
                                    paint_color = Self::wet_contribution(old, ink, shape * flow, pressure)?;
                                    if paint_color != old {
                                        ledger.get_or_insert_with(|| prior.as_ref().map_or_else(
                                            || vec![Pixel::TRANSPARENT; 4096], |p| p.to_vec(),
                                        ))[i] = paint_color;
                                    }
                                    opacity * paper
                                } else {
                                    paint_color = ink;
                                    shape * flow * paper
                                }
                            } else if let Some((pressure, opacity)) = cap {
                                let old = prior.as_ref().map_or(0., |p| p[i].alpha());
                                let a = old + shape * flow * (pressure - old).max(0.);
                                if a != old {
                                    ledger.get_or_insert_with(|| {
                                        prior.as_ref().map_or_else(
                                            || vec![Pixel::TRANSPARENT; 4096],
                                            |p| p.to_vec(),
                                        )
                                    })[i] = Pixel::from_straight([0., 0., 0., a])?;
                                }
                                a * opacity * paper
                            } else if let Some((opacity, pressure)) = airbrush {
                                shape * flow * opacity * pressure * paper
                            } else {
                                shape * flow
                            };
                            let initial = uniform.unwrap_or_else(|| layer.default_pixel(x, y));
                            let b = base.as_ref().map_or(initial, |p| p[i]);
                            let after = if wet_ink.is_some() && cap.is_none() {
                                b.mix(paint_color, amount)
                            } else if erase {
                                b.scaled(1. - amount)
                            } else if base.is_none() && uniform == Some(Pixel::TRANSPARENT) {
                                paint_color.scaled(amount)
                            } else {
                                paint_color.scaled(amount).over(b)
                            };
                            if src.as_ref().map_or(initial, |p| p[i]) != after {
                                pixels.get_or_insert_with(|| {
                                    src.as_ref().map_or_else(
                                        || {
                                            if let Some(value) = uniform {
                                                return vec![value; 4096];
                                            }
                                            (0..4096)
                                                .map(|k| {
                                                    layer.default_pixel(ox + k % 64, oy + k / 64)
                                                })
                                                .collect()
                                        },
                                        |p| p.to_vec(),
                                    )
                                })[i] = after;
                            }
                        }
                    }
                    out.push(RenderedTile {
                        base: None,
                        on_white: false,
                        ids: None,
                        alpha: None,
                        amounts: None,
                        coord,
                        pixels,
                        ledger,
                    });
                }
                Ok(out)
            };
            let device = device_stamp.as_ref().filter(|_| !local).and_then(|stamp| {
                let mut sources = Vec::with_capacity(page.len());
                let mut tiles = Vec::with_capacity(page.len());
                let mut implicit_white = false;
                for &(tx, ty) in &page {
                    let coord = TileCoord::from_signed(tx as i32, ty as i32);
                    let now = layer.tiles.get(&coord);
                    // Uncapped strokes accumulate directly over current ink. Neither
                    // history nor pressure ledger participates in this dispatch.
                    let (base, ledger) = if cap.is_some() {
                        (before.get(&coord).map_or(now, Option::as_ref), coverage.get(&coord))
                    } else {
                        (now, None)
                    };
                    let src = [now, base, ledger];
                    let mut versions = src.map(|t| t.map_or(0, |a| a.id));
                    if (now.is_none() || base.is_none())
                        && tx * 64 < i64::from(layer.white.0)
                        && ty * 64 < i64::from(layer.white.1)
                    {
                        // Keep implicit white distinct from transparent slots, including
                        // tiles crossing the original background after a canvas resize.
                        implicit_white = true;
                        if now.is_none() { versions[0] = paint_ops::WHITE_SOURCE; }
                        if base.is_none() { versions[1] = paint_ops::WHITE_SOURCE; }
                    }
                    sources.push(src);
                    tiles.push(paint_ops::StampTile {
                        taps: [0; 4],
                        xy: [tx as u32, ty as u32],
                        versions,
                        next: [Tile::reserve_id(), Tile::reserve_id()],
                    });
                }
                let mut stamp = *stamp;
                // A uniform white base needs only the ink contribution. Pin the
                // scalar planes until any GPU cache misses have been resolved.
                // After the first pass every tile can be explicit. Reuse the
                // coat even across strokes of the same colour in that case.
                let coats = if !erase && color.alpha() == 1.
                    && layer.white != (0, 0)
                    && page.iter().all(|&(x, y)| (x + 1) * 64 <= i64::from(layer.white.0)
                        && (y + 1) * 64 <= i64::from(layer.white.1))
                {
                    sources.iter().map(|src| {
                        if cap.is_some() && src[1].is_some() { return None; }
                        match src[0] {
                            Some(tile) => tile.white_coat(color).map(Some),
                            None => Some(None),
                        }
                    }).collect::<Option<Vec<_>>>()
                } else { None };
                let on_white = coats.is_some();
                if on_white {
                    for t in &mut tiles {
                        if t.versions[0] == paint_ops::WHITE_SOURCE { t.versions[0] = 0; }
                        t.versions[1] = 0;
                    }
                }
                stamp.compact = on_white || !implicit_white && if erase {
                    stamp.color = Pixel::WHITE.components();
                    sources.iter().all(|src| {
                        src[0].is_none_or(|t| t.white_ink())
                            && (cap.is_none() || src[1].is_none_or(|t| t.white_ink()))
                    })
                } else {
                    color.alpha() == 1.
                        && sources.iter().all(|src| {
                            src[0].is_none_or(|t| t.compact_ink() == Some(color))
                                && (cap.is_none() || src[1].is_none())
                        })
                };
                if stamp.compact && erase && cap.is_some() {
                    for (tile, src) in tiles.iter_mut().zip(&sources) {
                        if src[1].is_some_and(|t| t.solid_color() == Some(Pixel::WHITE)) {
                            if tile.versions[0] == tile.versions[1] {
                                tile.versions[0] = paint_ops::WHITE_SOURCE;
                            }
                            tile.versions[1] = paint_ops::WHITE_SOURCE;
                        }
                    }
                }
                let fetch = |i:usize, k:usize| {
                    if k == 0 {
                        if let Some(values) = coats.as_ref().and_then(|v| v[i].as_ref()) {
                            return Some(values.iter().map(|&a| [0., 0., 0., a]).collect());
                        }
                    }
                    // Cache misses in scalar slots need alpha only. Expanding
                    // the tile here would also discard the live preview plane.
                    if stamp.compact {
                        if let Some((ink, values, false)) = sources[i][k]?.ink_plane() {
                            let alpha = ink.alpha();
                            return Some(values.iter().map(|&a| [0., 0., 0., alpha * a]).collect());
                        }
                    }
                    let pin = sources[i][k]?.try_pixels().ok()?;
                    Some(pin.iter().map(|v| v.components()).collect())
                };
                let mut output = Vec::with_capacity(tiles.len());
                for (n,chunk) in tiles.chunks(512).enumerate() {
                    output.extend(self.compute.stamp(&stamp,chunk,&|i,k|fetch(n*512+i,k))?);
                }
                if output.len() != tiles.len() {
                    return None;
                }
                let mut rendered = Vec::with_capacity(page.len());
                for (t, r) in tiles.into_iter().zip(output) {
                    rendered.push(RenderedTile {
                        base: None,
                        on_white,
                        ids: Some(t.next),
                        coord: TileCoord::from_signed(t.xy[0] as i32, t.xy[1] as i32),
                        pixels: r
                            .color
                            .map(|v| v.into_iter().map(Pixel::from_device).collect()),
                        ledger: None,
                        alpha: r.alpha,
                        amounts: r.coverage,
                    });
                }
                Some(rendered)
            });
            let bands = if let Some(result) = device {
                vec![result]
            } else {
                std::thread::scope(|scope| -> Result<Vec<_>> {
                    let mut chunks = page.chunks(page.len().div_ceil(workers));
                    let first = chunks.next().unwrap();
                    let mut handles = Vec::new();
                    let mut results = Vec::new();
                    for chunk in chunks {
                        let render = &render;
                        match std::thread::Builder::new().spawn_scoped(scope, move || render(chunk))
                        {
                            Ok(handle) => handles.push(handle),
                            Err(_) => results.push(render(chunk)?),
                        }
                    }
                    results.push(render(first)?);
                    for handle in handles {
                        results.push(
                            handle
                                .join()
                                .map_err(|_| Error::ResourceLimit("paint worker failed"))??,
                        );
                    }
                    Ok(results)
                })?
            };
            for RenderedTile {
                base,
                on_white,
                ids,
                coord,
                alpha,
                amounts,
                pixels,
                ledger,
            } in bands.into_iter().flatten()
            {
                if amounts.is_some() || ledger.is_some() {
                    if !coverage.contains_key(&coord)
                        && coverage.len() >= self.options.max_document_tiles
                    {
                        return Err(Error::ResourceLimit(
                            "stroke coverage tile limit; entire stroke rolled back",
                        ));
                    }
                    let id = ids.map_or_else(Tile::reserve_id, |v| v[1]);
                    let tile = Arc::new(match amounts {
                        Some(values) => {
                            Tile::compact(id, Pixel::from_device([0., 0., 0., 1.]), values)
                        }
                        None => Tile::with_id(ledger.expect("ledger"), id)?,
                    });
                    self.pool.attach(&tile)?;
                    coverage.insert(coord, tile);
                }
                if alpha.is_some() || pixels.is_some() {
                    let current = self.layers[index].tiles.get(&coord);
                    if current.is_none() && tile_count >= self.options.max_document_tiles {
                        return Err(Error::ResourceLimit(
                            "logical document tile limit; entire stroke rolled back",
                        ));
                    }
                    tile_count += usize::from(current.is_none());
                    before.entry(coord).or_insert_with(|| current.cloned());
                    let id = ids.map_or_else(Tile::reserve_id, |v| v[0]);
                    let rgba = alpha.is_none();
                    let mut tile = match alpha {
                        Some(values) if base.is_some() => Tile::coated(id, color, values, base.unwrap()),
                        Some(values) => {
                            Tile::ink_tile(id, if erase { Pixel::WHITE } else { color }, values, on_white)
                        }
                        None => Tile::with_id(pixels.expect("pixels"), id)?,
                    };
                    if local && !boundary {
                        let s = device_stamp.as_ref().unwrap();
                        let x = coord.x * 64;
                        let y = coord.y * 64;
                        let implicit = if on_white { u64::MAX } else { 0 };
                        tile.record_display_dab(current, crate::DisplayDab {
                            parent: current.map_or(implicit, |t| t.id),
                            shape: [s.center[0] - x as f32, s.center[1] - y as f32,
                                1. / (64. * s.profile[1] * s.profile[1]), s.flow],
                            ink: color.components(),
                            bounds: [s.bounds[0].saturating_sub(x) as f32,
                                s.bounds[1].saturating_sub(y) as f32,
                                (s.bounds[2]-x).min(64) as f32, (s.bounds[3]-y).min(64) as f32],
                        });
                    }
                    let tile = Arc::new(tile);
                    self.pool.attach(&tile)?;
                    let previous = self.layers[index].tiles.insert(coord, tile);
                    if local && !boundary && rgba && reuse_limit > 0 {
                        page_size = reuse_limit.max(256);
                        // History and display snapshots retain their own references.
                        // Only reclaim when both the tile and its pixels are exclusive.
                        if let Some(mut old) = previous.and_then(|t| Arc::try_unwrap(t).ok()) {
                            let state = old.state.get_mut().unwrap_or_else(|e| e.into_inner());
                            if let Some(data) = state.resident.take().and_then(|p| Arc::try_unwrap(p).ok()) {
                                let buffers = scratch.get_mut().unwrap_or_else(|e| e.into_inner());
                                if buffers.len() < reuse_limit { buffers.push(data.into_vec()); }
                            }
                        }
                    }
                    self.dirty_tile(coord);
                    changed = true;
                }
                self.pool.trim()?;
            }
        }
        Ok(changed)
    }
}
