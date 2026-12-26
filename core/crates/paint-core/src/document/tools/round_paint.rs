use super::*;

/// A circular tip has unit gradient. Its zero-hardness Gaussian depends
/// only on squared distance, so it needs no per-pixel square root.
#[inline]
pub(super) fn round_coverage(dx: f64, dy: f64, (core, width): (f64, f64)) -> f32 {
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
        point: InputPoint,
        profile: (f64, f64),
        (x0, y0, x1, y1): (i64, i64, i64, i64),
        color: Pixel,
        erase: bool,
        permanent_erase: bool,
        flow: f32,
        cap: Option<(f32, f32)>,
        texture: impl Fn(f32, f64, f64) -> (f32, f32) + Sync,
    ) -> Result<bool> {
        let mut changed = false;
        let workers = std::thread::available_parallelism()
            .map_or(1, usize::from)
            .min(8);
        let mut coords = (y0.div_euclid(64)..=(y1 - 1).div_euclid(64))
            .flat_map(|ty| (x0.div_euclid(64)..=(x1 - 1).div_euclid(64)).map(move |tx| (tx, ty)));
        loop {
            let page: Vec<_> = coords.by_ref().take(256).collect();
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
                    if permanent_erase
                        && current.is_none()
                        && original.is_none()
                        && layer.white == (0, 0)
                    {
                        continue;
                    }
                    let src = current.map(|t| t.try_pixels()).transpose()?;
                    let base = original.map(|t| t.try_pixels()).transpose()?;
                    let prior = if cap.is_some() {
                        coverage.get(&coord).map(|t| t.try_pixels()).transpose()?
                    } else {
                        None
                    };
                    let mut pixels = None;
                    let mut ledger = None;
                    for y in y0.max(oy)..y1.min(oy + 64) {
                        let py = y as f64 + 0.5;
                        for x in x0.max(ox)..x1.min(ox + 64) {
                            let px = x as f64 + 0.5;
                            let (shape, paper) = texture(
                                round_coverage(px - point.x, py - point.y, profile),
                                px,
                                py,
                            );
                            if shape == 0. || paper == 0. {
                                continue;
                            }
                            let i = ((y - oy) * 64 + x - ox) as usize;
                            let amount = if let Some((pressure, opacity)) = cap {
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
                            } else {
                                shape * flow
                            };
                            let initial = layer.default_pixel(x, y);
                            let b = base.as_ref().map_or(initial, |p| p[i]);
                            let after = if erase {
                                b.scaled(1. - amount)
                            } else {
                                color.scaled(amount).over(b)
                            };
                            if src.as_ref().map_or(initial, |p| p[i]) != after {
                                pixels.get_or_insert_with(|| {
                                    src.as_ref().map_or_else(
                                        || {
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
                        coord,
                        pixels,
                        ledger,
                    });
                }
                Ok(out)
            };
            let bands = std::thread::scope(|scope| -> Result<Vec<_>> {
                let mut chunks = page.chunks(page.len().div_ceil(workers));
                let first = chunks.next().unwrap();
                let mut handles = Vec::new();
                let mut results = Vec::new();
                for chunk in chunks {
                    let render = &render;
                    match std::thread::Builder::new().spawn_scoped(scope, move || render(chunk)) {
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
            })?;
            for RenderedTile {
                coord,
                pixels,
                ledger,
            } in bands.into_iter().flatten()
            {
                if let Some(data) = ledger {
                    if !coverage.contains_key(&coord)
                        && coverage.len() >= self.options.max_document_tiles
                    {
                        return Err(Error::ResourceLimit(
                            "stroke coverage tile limit; entire stroke rolled back",
                        ));
                    }
                    let tile = Arc::new(Tile::from_pixels(data)?);
                    self.pool.attach(&tile)?;
                    coverage.insert(coord, tile);
                }
                if let Some(data) = pixels {
                    let current = self.layers[index].tiles.get(&coord);
                    if current.is_none() && self.tile_count() >= self.options.max_document_tiles {
                        return Err(Error::ResourceLimit(
                            "logical document tile limit; entire stroke rolled back",
                        ));
                    }
                    before.entry(coord).or_insert_with(|| current.cloned());
                    let tile = Arc::new(Tile::from_pixels(data)?);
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
