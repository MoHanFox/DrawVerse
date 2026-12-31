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
    pending: Option<paint_ops::PendingCoverage>,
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
        stable_coat: bool,
        wet_ink: Option<&(dyn Fn(f64, f64) -> Pixel + Sync)>,
        device_stamp: Option<paint_ops::Stamp<'_>>,
        texture: impl Fn(f64, f64) -> (f32, f32) + Sync,
    ) -> Result<bool> {
        let mut changed = false;
        let workers = std::thread::available_parallelism()
            .map_or(1, usize::from)
            .min(16);
        let mut tile_count = self.tile_count();
        let reuse_limit = (self.options.max_resident_tiles / 8).min(1024);
        // A plain Gaussian can blend directly into resident scalar planes.
        // Spray ticks can modify the surface independently of the pressure ledger.
        // Large pressure-controlled round tips use the same resident ledger
        // as image tips. Retain CPU scalar processing for smaller executors.
        let resident_round = stable_coat && reuse_limit == 1024 && cap.is_some()
            && (!erase || permanent_erase) && self.compute.scalar_stamp_capacity() >= 1024
            && device_stamp.as_ref().is_some_and(|s| s.profile[1] >= 128.
                && s.image[0] == 0 && s.period[0] == 0 && s.paired.is_none()
                && s.darken.is_none() && s.tip_burn.is_none() && wet_ink.is_none()
                && (erase || color.alpha() == 1.));
        let local = !resident_round && device_stamp.as_ref().is_some_and(|s| (!erase ||
            (permanent_erase && stable_coat && reuse_limit == 1024))
            && (cap.is_none() || (stable_coat && reuse_limit == 1024))
            && (erase || color.alpha() == 1.) && wet_ink.is_none()
            && s.profile[1] >= 128. && s.image[0] == 0
            && s.period[0] == 0 && s.darken.is_none() && s.paired.is_none()
            && s.tip_burn.is_none() && workers >= 4);
        // Both graphics APIs consume the same immutable material. Unsupported
        // nonlinear and paired modes keep the exact scalar/colour transport.
        let material = device_stamp.as_ref().filter(|s| !local && stable_coat
            && cap.is_some() && (erase || color.alpha() == 1.) && wet_ink.is_none()
            && s.paired.is_none() && s.tip_burn.is_none() && s.darken.is_none()
            && (resident_round || s.image[0] != 0 || s.period[0] != 0)
            && (s.image[0] != 0 || s.profile[1] >= 0.25)
            && s.image.iter().all(|&n| n <= 2048) && s.period.iter().all(|&n| n <= 2048)
            && s.mask.map_or(0, |m| m.len()) == (s.image[0]*s.image[1]) as usize
            && s.paper.map_or(0, |m| m.len()) == (s.period[0]*s.period[1]) as usize
        ).map(|s| Arc::new(crate::DisplayMaterial {
            mask: s.mask.map(Arc::downgrade), paper: s.paper.map(Arc::downgrade),
            image: s.image, period: s.period, depth: s.paper_depth,
        }));
        let mut coords = (y0.div_euclid(64)..=(y1 - 1).div_euclid(64))
            .flat_map(|ty| (x0.div_euclid(64)..=(x1 - 1).div_euclid(64)).map(move |tx| (tx, ty)));
        // Boundary tiles can contain both implicit white and transparent pixels.
        // Isolate them so a single partial row cannot invalidate a whole page.
        let white = self.layers[index].white;
        let mut edges = Vec::new();
        // At most 64 MiB, or one eighth of a small document's tile budget.
        // Erasing sparse layers benefits from shorter pages on long sweeps.
        let scalar_page = if (!erase || (cap.is_some() && permanent_erase && stable_coat)) && device_stamp.is_some() && reuse_limit == 1024 {
            self.compute.scalar_stamp_capacity().clamp(512, 1024)
        } else { 512 };
        let mut page_size = if local { (workers * 256).min(4096) } else { scalar_page };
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
                        if erase && current.is_some_and(|t| t.is_empty()) { continue; }
                        let plane = current.and_then(|t| t.ink_plane());
                        let scalar = current.is_none() || plane.as_ref()
                            .is_some_and(|(ink, _, white)| *ink == color && *white == on_white);
                        // Accumulate source-over opacity while the ink stays constant.
                        // Under a small paging budget avoid pinning additional bases.
                        let defer = !scalar && reuse_limit == 1024;
                        // Pressure limits the whole stroke. Reapply its scalar coverage
                        // to the immutable pre-stroke tile, never to the last dab.
                        let (mut alpha, base) = if erase && cap.is_none() {
                            // Reuse a single immutable base. Never chain one dab to another.
                            match current {
                                None if !on_white => continue,
                                None => (Some(vec![1.;4096]), None),
                                Some(t) => if let Some((a,original)) = t.erase_plane() {
                                    (Some(a.as_ref().clone()), Some(original))
                                } else if let Some((_, a, _)) = plane.as_ref().filter(|(ink,_,white)| *ink == Pixel::WHITE && !*white) {
                                    (Some(a.as_ref().clone()), None)
                                } else {
                                    (Some(vec![1.;4096]), Some(t.try_pixels()?))
                                }
                            }
                        } else if cap.is_some() {
                            let original = before.get(&coord).map_or(current, Option::as_ref);
                            if erase && original.is_none() && !on_white { continue; }
                            let values = match coverage.get(&coord) {
                                None => vec![0.;4096],
                                Some(t) => match t.ink_plane() {
                                    Some((_, plane, _)) => plane.as_ref().clone(),
                                    None => t.try_pixels()?.iter().map(|p| p.alpha()).collect(),
                                },
                            };
                            (Some(values), original.map(|t| t.try_pixels()).transpose()?)
                        } else if defer {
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
                        let mut dx2 = [0f32; 64];
                        for (i, d) in dx2[left..right].iter_mut().enumerate() {
                            let dx = (ox as usize + left + i) as f32 + 0.5 - stamp.center[0];
                            *d = dx * dx;
                        }
                        let mut weights = [0f32; 64];
                        for row in (y0 - oy).max(0)..(y1 - oy).min(64) {
                            let dy = (oy + row) as f32 + 0.5 - stamp.center[1];
                            for (a, &x2) in weights[left..right].iter_mut().zip(&dx2[left..right]) {
                                let d2 = x2 + dy * dy;
                                let falloff = if stamp.profile[0] == 0. { d2 } else {
                                    let r = (d2.sqrt() - stamp.profile[0]).max(0.);
                                    r * r
                                };
                                let mut g = (1. - falloff * inv).max(0.);
                                for _ in 0..6 { g *= g; }
                                *a = g * stamp.flow;
                            }
                            let start = row as usize * 64;
                            let range = start + left..start + right;
                            if let Some(values) = alpha.as_mut() {
                                let row = values[range].iter_mut().zip(&weights[left..right]);
                                if let Some((limit, _)) = cap {
                                    for (v, &a) in row { *v += a * (limit - *v).max(0.); }
                                } else if erase {
                                    for (v, &a) in row { *v *= 1. - a; }
                                } else {
                                    for (v, &a) in row { *v = a + *v * (1. - a); }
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
                        let mut amounts = None;
                        if let Some((_, opacity)) = cap {
                            let values = alpha.as_mut().unwrap();
                            if coverage.get(&coord).and_then(|t| t.ink_plane())
                                .is_some_and(|(_, old, _)| old.as_ref() == values)
                                || (!coverage.contains_key(&coord) && values.iter().all(|a| *a == 0.)) {
                                continue;
                            }
                            // On a clear base at full opacity, output alpha is the
                            // pressure ledger itself. Publish the same immutable tile.
                            if erase || opacity != 1. || on_white || base.is_some() {
                                amounts = Some(values.clone());
                            }
                            if erase {
                                for a in values { *a = 1. - *a * opacity; }
                            } else if opacity != 1. { for a in values { *a *= opacity; } }
                        } else if let (Some(old), Some(new)) = (&plane, &alpha) {
                            if !erase && scalar && old.1.as_ref() == new { continue; }
                        }
                        if erase && cap.is_none() {
                            let values = alpha.as_ref().unwrap();
                            if base.is_none() && plane.as_ref().is_some_and(|(_, old, _)| old.as_ref() == values) {
                                continue;
                            }
                            if values.iter().all(|&a| a == 1.) { continue; }
                        }
                        out.push(RenderedTile { pending: None, coord, on_white: on_white && !erase, alpha, pixels, base,
                            ids: None, amounts, ledger: None });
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
                        pending: None,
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
                        pending: None,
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
                        implicit_coat: false,
                        taps: [0; 4],
                        xy: [tx as u32, ty as u32],
                        versions,
                        next: [Tile::reserve_id(), Tile::reserve_id()],
                    });
                }
                let mut stamp = *stamp;
                // Keep the pre-stroke image outside the compute atlas. Even image
                // tips and paired masks then need only a coat and a pressure plane.
                // If paging materialized an old coat, fall back to RGBA for this page.
                let separate = stable_coat && (!boundary || material.is_some()) && cap.is_some()
                    && (if erase { permanent_erase } else { color.alpha() == 1. }) && reuse_limit == 1024;
                let deferred = Arc::new(Vec::new());
                let freeze = |i: usize| {
                    let src = &sources[i];
                    let tile = &tiles[i];
                    // An existing version needs no host pixels on an atlas hit.
                    // A new stroke over that version must still freeze its base.
                    if tile.versions[2]!=0 && tile.versions[0]!=tile.versions[1] {
                        if let Some(base)=src[0].and_then(|t|t.pending_base()) {
                            return Some((Some(deferred.clone()),base));
                        }
                    }
                    // Freeze a partial background exactly once. Switching the
                    // atlas to RGBA for the last row invalidates every scalar
                    // version, including the pressure ledger for the next dab.
                    if boundary && src[1].is_none() {
                        if let Some(current) = src[0] {
                            let (values, base) = if erase { current.erase_plane()? }
                                else { current.coat_for(color)? };
                            return Some((Some(values), Some(base)));
                        }
                        let [x,y] = tile.xy.map(|n| n * 64);
                        let mut base = vec![Pixel::TRANSPARENT; 4096];
                        let width = white.0.saturating_sub(x).min(64) as usize;
                        let height = white.1.saturating_sub(y).min(64) as usize;
                        for row in base.chunks_exact_mut(64).take(height) {
                            row[..width].fill(Pixel::WHITE);
                        }
                        return Some((None, Some(Arc::new(base.into_boxed_slice()))));
                    }
                    // Erase stores the fraction remaining over immutable pixels.
                    // A full implicit white tile needs no base allocation.
                    if erase {
                        if let Some(base) = src[1] {
                            if src[0]?.id == base.id {
                                return Some((None,Some(base.try_pixels().ok()?)));
                            }
                            let (a, original) = src[0]?.erase_plane()?;
                            return Some((Some(a), Some(original)));
                        }
                        if tile.versions[1] != paint_ops::WHITE_SOURCE { return None; }
                        return match src[0] {
                            None => Some((None,None)),
                            Some(t) => t.ink_plane().filter(|(ink,_,white)| *ink == Pixel::WHITE && !*white)
                                .map(|(_,a,_)| (Some(a),None)),
                        };
                    }
                    let Some(base) = src[1] else {
                        return match src[0] {
                            None => Some((None,None)),
                            Some(t) => t.ink_plane().filter(|(ink,_,_)| *ink == color)
                                .map(|(_,a,_)| (Some(a),None)),
                        };
                    };
                    if src[0].is_some_and(|t| t.id == base.id) {
                        Some((None,Some(base.try_pixels().ok()?)))
                    } else {
                        let (a, original) = src[0]?.coat_for(color)?;
                        Some((Some(a),Some(original)))
                    }
                };
                // Only the first contact with an existing tile needs to expand
                // the previous stroke. Keep atlas hits on the submitting thread.
                let layers = if !separate {
                    None
                } else if workers >= 4 && sources.iter().filter(|src| {
                    matches!((src[0], src[1]), (Some(a), Some(b)) if a.id == b.id)
                }).nth(15).is_some() {
                    use rayon::prelude::*;
                    (0..tiles.len()).into_par_iter().with_min_len(8)
                        .map(freeze).collect::<Option<Vec<_>>>()
                } else {
                    (0..tiles.len()).map(freeze).collect::<Option<Vec<_>>>()
                };
                // A uniform white base needs only the ink contribution. Pin the
                // scalar planes until any GPU cache misses have been resolved.
                // After the first pass every tile can be explicit. Reuse the
                // coat even across strokes of the same colour in that case.
                let coats = if layers.is_none() && !erase && color.alpha() == 1.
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
                if let Some(v) = &layers {
                    for (tile,(old,base)) in tiles.iter_mut().zip(v) {
                        tile.implicit_coat = !boundary && (erase || white == (0, 0)) && base.is_none();
                        // On transparent paper a fully opaque solid pigment
                        // carries exactly the raw pressure ledger in alpha.
                        if resident_round && !erase && base.is_none() && white == (0,0)
                            && stamp.cap.is_some_and(|(_, opacity)| opacity == 1.) {
                            tile.next[1] = tile.next[0];
                        }
                        let initial = if erase { paint_ops::WHITE_SOURCE } else { 0 };
                        if old.is_none() { tile.versions[0]=initial; }
                        tile.versions[1]=initial;
                    }
                }
                if erase && layers.is_some() { stamp.color = Pixel::WHITE.components(); }
                stamp.compact = layers.is_some() || on_white || !implicit_white && if erase {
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
                if stamp.compact && erase && cap.is_some() && layers.is_none() {
                    for (tile, src) in tiles.iter_mut().zip(&sources) {
                        if src[1].is_some_and(|t| t.solid_color() == Some(Pixel::WHITE)) {
                            if tile.versions[0] == tile.versions[1] {
                                tile.versions[0] = paint_ops::WHITE_SOURCE;
                            }
                            tile.versions[1] = paint_ops::WHITE_SOURCE;
                        }
                    }
                }
                stamp.defer_coverage=layers.is_some() && material.is_some();
                let fetch = |i:usize, k:usize| {
                    if k == 0 {
                        if let Some((Some(values),_)) = layers.as_ref().and_then(|v| v.get(i)) {
                            if Arc::ptr_eq(values,&deferred) {
                                return Some(sources[i][0]?.pending_values()?.iter().map(|&a| [0.,0.,0.,a]).collect());
                            }
                            return Some(values.iter().map(|&a| [0., 0., 0., a]).collect());
                        }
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
                let batch = if stamp.compact && stamp.selection.is_empty() && stamp.darken.is_none() {
                    scalar_page
                } else { 512 };
                for (n,chunk) in tiles.chunks(batch).enumerate() {
                    output.extend(self.compute.stamp(&stamp,chunk,&|i,k|fetch(n*batch+i,k))?);
                }
                if output.len() != tiles.len() {
                    return None;
                }
                let mut rendered = Vec::with_capacity(page.len());
                for (t, r) in tiles.into_iter().zip(output) {
                    let base = layers.as_ref().and_then(|v| v[rendered.len()].1.clone());
                    let on_white = on_white || (!erase && layers.is_some() && base.is_none()
                        && t.xy[0]*64 < white.0 && t.xy[1]*64 < white.1);
                    rendered.push(RenderedTile {
                        pending: r.pending,
                        base,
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
            let device_material = material.as_ref().filter(|_| device.is_some());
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
                pending,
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
                let shared_coverage = (local && !boundary && cap.is_some()
                    && amounts.is_none() && alpha.is_some())
                    || (pending.is_some() && ids.is_some_and(|v|v[0]==v[1]));
                let pending_raw=pending.as_ref().filter(|p|p.flags&2!=0);
                let pending_output=pending.as_ref().filter(|p|p.flags&1!=0);
                if shared_coverage || amounts.is_some() || ledger.is_some() || pending_raw.is_some() {
                    if !coverage.contains_key(&coord)
                        && coverage.len() >= self.options.max_document_tiles
                    {
                        return Err(Error::ResourceLimit(
                            "stroke coverage tile limit; entire stroke rolled back",
                        ));
                    }
                }
                if let Some(raw)=pending_raw.filter(|_| !shared_coverage) {
                    let tile=Arc::new(Tile::pending_plane(ids.unwrap()[1],raw.clone(),None));
                    self.pool.attach(&tile)?;
                    coverage.insert(coord,tile);
                } else if amounts.is_some() || ledger.is_some() {
                    let id = ids.filter(|v| v[0]!=v[1]).map_or_else(Tile::reserve_id, |v| v[1]);
                    let tile = Arc::new(match amounts {
                        Some(values) => {
                            Tile::compact(id, Pixel::from_device([0., 0., 0., 1.]), values)
                        }
                        None => Tile::with_id(ledger.expect("ledger"), id)?,
                    });
                    self.pool.attach(&tile)?;
                    coverage.insert(coord, tile);
                }
                if alpha.is_some() || pixels.is_some() || pending_output.is_some() {
                    let current = self.layers[index].tiles.get(&coord);
                    if current.is_none() && tile_count >= self.options.max_document_tiles {
                        return Err(Error::ResourceLimit(
                            "logical document tile limit; entire stroke rolled back",
                        ));
                    }
                    tile_count += usize::from(current.is_none());
                    let first_coat = !before.contains_key(&coord);
                    before.entry(coord).or_insert_with(|| current.cloned());
                    let id = ids.map_or_else(Tile::reserve_id, |v| v[0]);
                    let rgba = alpha.is_none() && pending_output.is_none();
                    let share_coat = cap.is_some() && stable_coat && base.is_some() && !rgba
                        && (erase || color.alpha() == 1.);
                    let mut tile = if let Some(view)=pending_output {
                        Tile::pending_plane(id,view.clone(),Some((device_stamp.as_ref().unwrap(),coord,color,on_white,base)))
                    } else { match alpha {
                        Some(values) if erase && base.is_some() => Tile::erased(id, values, base.unwrap()),
                        Some(values) if base.is_some() => Tile::coated(id, color, values, base.unwrap()),
                        Some(values) => {
                            Tile::ink_tile(id, if erase { Pixel::WHITE } else { color }, values, on_white)
                        }
                        None => Tile::with_id(pixels.expect("pixels"), id)?,
                    }};
                    if share_coat {
                        tile.coat_sequence = current.filter(|t| !first_coat && t.coat_sequence != 0)
                            .map_or(id, |t| t.coat_sequence);
                    }
                    // The compositor retains raw stroke coverage next to each atlas slot.
                    // A rolling log can resume only from a matching parent and ledger.
                    if let Some(s) = device_stamp.as_ref().filter(|_| (local || device_material.is_some()) && !boundary) {
                        let x = coord.x * 64;
                        let y = coord.y * 64;
                        let implicit = if x < white.0 && y < white.1 { u64::MAX } else { 0 };
                        let (limit, opacity) = cap.unwrap_or((1., 1.));
                        let overlay = device_material.is_some() || erase || s.profile[0] > 0. || (cap.is_some() && !shared_coverage);
                        let restart = first_coat || (cap.is_none() && current.is_some_and(|t| t.display_dabs().len() >= 64));
                        let history = if overlay && restart { None } else { current };
                        let can_resume = current.is_some_and(|t| {
                            let log = t.display_dabs();
                            let compatible = match (device_material, t.display_material()) {
                                (None, None) => true,
                                (Some(a), Some(b)) => a.matches(b),
                                _ => false,
                            };
                            compatible && log.last().is_some_and(|d| d.shape[2] < 0.)
                        });
                        if limit > 0. && (!overlay || restart || cap.is_none() || can_resume) {
                            tile.material = device_material.cloned();
                            tile.record_display_dab(history, crate::DisplayDab {
                                parent: current.map_or(implicit, |t| t.id),
                                shape: [s.center[0] - x as f32, s.center[1] - y as f32,
                                    (if overlay { -1. } else { 1. }) / (64. * s.profile[1] * s.profile[1]), s.flow],
                                // Opaque pigment only. Negative alpha encodes a pressure
                                // ceiling in the private display command, never in pixels.
                                ink: {
                                    let mut ink = color.components();
                                    if overlay || cap.is_some() { ink[3] = -limit; }
                                    ink
                                },
                                tip: [s.profile[0], s.profile[1], s.rotation[0], s.rotation[1]],
                                // The sign bit (including -0) marks a dab requiring
                                // the previous stroke ledger when resumed directly.
                                core_radius: if overlay && !restart { -s.profile[0] } else { s.profile[0] },
                                opacity: if erase { -opacity } else { opacity },
                                bounds: [s.bounds[0].saturating_sub(x) as f32,
                                    s.bounds[1].saturating_sub(y) as f32,
                                    (s.bounds[2]-x).min(64) as f32, (s.bounds[3]-y).min(64) as f32],
                            });
                        }
                    }
                    let tile = Arc::new(tile);
                    self.pool.attach(&tile)?;
                    if shared_coverage {
                        coverage.insert(coord, Arc::clone(&tile));
                    }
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
