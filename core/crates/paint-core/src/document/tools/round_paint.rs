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
        let mut coords = (y0.div_euclid(64)..=(y1 - 1).div_euclid(64))
            .flat_map(|ty| (x0.div_euclid(64)..=(x1 - 1).div_euclid(64)).map(move |tx| (tx, ty)));
        loop {
            let page: Vec<_> = coords
                .by_ref()
                .filter(|&(tx, ty)| {
                    if !permanent_erase || self.layers[index].white != (0, 0) {
                        return true;
                    }
                    let coord = TileCoord::from_signed(tx as i32, ty as i32);
                    self.layers[index].tiles.contains_key(&coord)
                        || (cap.is_some() && before.get(&coord).is_some_and(Option::is_some))
                })
                .take(512)
                .collect();
            if page.is_empty() {
                break;
            }
            let layer = &self.layers[index];
            let render = |chunk: &[(i64, i64)]| -> Result<Vec<RenderedTile>> {
                let mut out = Vec::new();
                for &(tx, ty) in chunk {
                    let coord = TileCoord::from_signed(tx as i32, ty as i32);
                    let (ox, oy) = (tx * 64, ty * 64);
                    let current = layer.tiles.get(&coord);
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
            let device = device_stamp.as_ref().and_then(|stamp| {
                let mut sources = Vec::with_capacity(page.len());
                let mut tiles = Vec::with_capacity(page.len());
                let mut implicit_white = false;
                for &(tx, ty) in &page {
                    let coord = TileCoord::from_signed(tx as i32, ty as i32);
                    let now = layer.tiles.get(&coord);
                    let base = before.get(&coord).map_or(now, Option::as_ref);
                    let src = [now, base, coverage.get(&coord)];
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
                let coats = if implicit_white && !erase && color.alpha() == 1.
                    && page.iter().all(|&(x, y)| (x + 1) * 64 <= i64::from(layer.white.0)
                        && (y + 1) * 64 <= i64::from(layer.white.1))
                {
                    sources.iter().map(|src| {
                        if src[1].is_some() { return None; }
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
                let output = self.compute.stamp(&stamp, &tiles, &|i, k| {
                    if k == 0 {
                        if let Some(values) = coats.as_ref().and_then(|v| v[i].as_ref()) {
                            return Some(values.iter().map(|&a| [0., 0., 0., a]).collect());
                        }
                    }
                    let pin = sources[i][k]?.try_pixels().ok()?;
                    Some(pin.iter().map(|v| v.components()).collect())
                })?;
                if output.len() != tiles.len() {
                    return None;
                }
                let mut rendered = Vec::with_capacity(page.len());
                for (t, r) in tiles.into_iter().zip(output) {
                    rendered.push(RenderedTile {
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
                    let tile = Arc::new(match alpha {
                        Some(values) => {
                            Tile::ink_tile(id, if erase { Pixel::WHITE } else { color }, values, on_white)
                        }
                        None => Tile::with_id(pixels.expect("pixels"), id)?,
                    });
                    self.pool.attach(&tile)?;
                    self.layers[index].tiles.insert(coord, tile);
                    self.dirty_tile(coord);
                    changed = true;
                }
                self.pool.trim()?;
            }
        }
        Ok(changed)
    }
}
