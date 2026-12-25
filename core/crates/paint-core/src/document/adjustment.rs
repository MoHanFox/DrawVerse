use super::*;
mod blur;

/// Validated settings, independent of UI/graphics ownership. LUTs operate in display sRGB.
#[derive(Clone, Debug)]
pub struct Adjustment {
    pub kind: u32,
    pub parameters: [f32; 4],
    pub lut: Vec<[f32; 4]>,
}

#[derive(Debug)]
pub(super) struct AdjustmentState {
    original: Layer,
    candidate: Layer,
    kind: u32,
    changed: bool,
    histogram: Arc<Vec<f32>>,
}
impl Adjustment {
    pub fn filter_pixel(&self, p: Pixel) -> Result<Pixel> {
        if p.alpha() == 0. { return Ok(p); }
        let c = p.components();
        let value = match self.kind {
            0..=2 if self.lut.len()==4097 => paint_ops::AdjustmentOp::pixel_with(u32::from(self.kind==2), self.parameters, &self.lut, c),
            11 | 12 if self.lut.len()>=3 => {
                if self.parameters[0]==0. { return Ok(p); }
                self.tone_pixel(c)
            }
            _ => return Err(Error::InvalidArgument("filter layer kind")),
        };
        Pixel::from_premultiplied(value)
    }

    pub fn validate(&self) -> Result<()> {
        if matches!(self.kind,11|12) {
            if self.lut.len()<3 || !self.lut[..3].iter().flatten().chain(self.parameters.iter()).all(|x|x.is_finite() && x.abs()<=4.) {
                return Err(Error::InvalidArgument("tone parameters"));
            }
            return Ok(());
        }
        if self.kind >= 7 {
            let [amount, mode, color, _] = self.parameters;
            let limit = match self.kind {
                7 => 500.,
                8 => 100.,
                9 => 256.,
                10 => 300.,
                _ => -1.,
            };
            return if (0.0..=limit).contains(&amount)
                && amount.fract() == 0.
                && (0.0..=2.).contains(&mode)
                && mode.fract() == 0.
                && (color == 0. || color == 1.)
            {
                Ok(())
            } else {
                Err(Error::InvalidArgument("filter parameters"))
            };
        }
        if self.kind >= 3 {
            let [radius, count, x, y] = self.parameters;
            return if matches!(self.kind, 3 | 5 | 6)
                && (0.0..=1000.).contains(&radius)
                && count.fract() == 0.
                && (0.0..=4096.).contains(&count)
                && count as usize <= self.lut.len()
                && self.lut.iter().take(count as usize).enumerate().all(
                    |(i, &[u, v, parent, bend])| {
                        (0.0..=1.).contains(&u)
                            && (0.0..=1.).contains(&v)
                            && parent.fract() == 0.
                            && parent >= -1.
                            && parent < i as f32
                            && bend.abs() <= 2.
                    },
                )
                && ((0.0..=1.).contains(&x) || (self.kind == 3 && x == -1. && count == 0.))
                && (0.0..=1.).contains(&y)
            {
                Ok(())
            } else {
                Err(Error::InvalidArgument("blur parameters"))
            };
        }
        self.operator(vec![[0.; 4]])
            .validate()
            .map_err(|_| Error::InvalidArgument("adjustment parameters"))
    }
    fn operator(&self, pixels: Vec<[f32; 4]>) -> paint_ops::AdjustmentOp {
        paint_ops::AdjustmentOp {
            pixels,
            kind: u32::from(self.kind == 2),
            parameters: self.parameters,
            lut: self.lut.clone(),
        }
    }
    // Same display-space tonal weights and hue basis as composition.frag.
    fn tone_pixel(&self, p:[f32;4]) -> [f32;4] {
        let a=p[3];
        if a==0. {return p;}
        let encode=|v:f32|if v<=0.0031308 {12.92*v}else{1.055*v.powf(1./2.4)-0.055};
        let linear=[p[0]/a,p[1]/a,p[2]/a];
        let luma=|v:[f32;3]|v[0]*0.2126+v[1]*0.7152+v[2]*0.0722;
        let mut c=linear.map(encode);
        if self.kind==11 {
            let y=luma(c);
            let t=((y-0.2)/0.6).clamp(0.,1.);
            let w=[(1.-t)*(1.-t),2.*t*(1.-t),t*t];
            for (i,v) in c.iter_mut().enumerate(){
                *v+=(0..3).map(|j|w[j]*self.lut[j][i]).sum::<f32>();
            }
            if self.parameters[1]>0. {
                let delta=y-luma(c);
                let mut scale=1f32;
                for v in &mut c {
                    *v+=delta;
                    if *v>1. {scale=scale.min((1.-y)/(*v-y));}
                    if *v<0. {scale=scale.min(y/(y-*v));}
                }
                c=c.map(|v|y+(v-y)*scale);
            }
        } else {
            let [r,g,b]=c;
            let basis=[r-g.max(b),r.min(g)-b,g-r.max(b),g.min(b)-r,b-r.max(g),b.min(r)-g];
            let gray=(encode(luma(linear))+(0..6).map(|i|basis[i].max(0.)*self.lut[i/3][i%3]).sum::<f32>()).clamp(0.,1.);
            c=std::array::from_fn(|i|gray+gray.min(1.-gray)*self.lut[2][i]);
        }
        let rgb=c.map(|v|{let v=v.clamp(0.,1.);a*if v<=0.04045 {v/12.92}else{((v+0.055)/1.055).powf(2.4)}});
        [rgb[0],rgb[1],rgb[2],a]
    }
    fn neutral(&self) -> bool {
        if self.kind>=11 { return self.parameters[0]==0.; }
        if self.kind == 2 {
            return self.parameters == [0.; 4];
        }
        self.lut
            .iter()
            .enumerate()
            .all(|(i, p)| p[..3].iter().all(|v| *v == i as f32 / 4096.))
    }
}
impl Document {
    pub fn adjustment_active(&self) -> bool {
        self.adjustment.is_some()
    }
    pub fn adjustment_histogram(&self) -> Option<Arc<Vec<f32>>> {
        self.adjustment.as_ref().map(|s| s.histogram.clone())
    }
    pub fn begin_adjustment(&mut self, kind: u32) -> Result<()> {
        self.idle()?;
        if kind > 12 || kind == 4 {
            return Err(Error::InvalidArgument("adjustment kind"));
        }
        self.check_ancestors(self.active_layer, crate::LOCK_ALL)?;
        let layer = self
            .layer(self.active_layer)
            .ok_or(Error::InvalidArgument("adjustment target"))?;
        if layer.filter.is_some() || layer.group || layer.mask || layer.placed.is_some() {
            return Err(Error::InvalidArgument("adjustment requires a raster layer"));
        }
        if kind >= 3 && kind != 12 {
            self.adjustment = Some(AdjustmentState {
                original: layer.clone(),
                candidate: layer.clone(),
                kind,
                changed: false,
                histogram: Arc::new(vec![0.; 1024]),
            });
            return Ok(());
        }
        // One bounded, deterministic source sample; cold tiles are read on the Actor.
        // Sparse transparent pixels carry no weight. Selection coverage is in canvas space.
        let mut keys: BTreeSet<_> = layer.tiles.keys().copied().collect();
        let columns = layer.white.0.div_ceil(64);
        let rows = layer.white.1.div_ceil(64);
        if u64::from(columns) * u64::from(rows) > self.options.max_document_tiles as u64 {
            return Err(Error::ResourceLimit("adjustment histogram tiles"));
        }
        for y in 0..rows {
            for x in 0..columns {
                keys.insert(TileCoord { x, y });
            }
        }
        let stride = (keys.len() as u64 * 4096).div_ceil(262144).max(1);
        let mut histogram = vec![0_f32; 1024];
        let mut sample = 0_u64;
        for (index, key) in keys.into_iter().enumerate() {
            let begin = index as u64 * 4096;
            let end = begin + 4096;
            if sample >= end {
                continue;
            }
            let pixels = layer.tiles.get(&key).map(|t| t.try_pixels()).transpose()?;
            while sample < end {
                let local = sample - begin;
                let x = i64::from(key.signed_x()) * 64 + (local % 64) as i64;
                let y = i64::from(key.signed_y()) * 64 + (local / 64) as i64;
                let cx = x + i64::from(layer.appearance.offset_x);
                let cy = y + i64::from(layer.appearance.offset_y);
                if cx >= 0 && cy >= 0 && cx < i64::from(self.width) && cy < i64::from(self.height) {
                    let p = pixels
                        .as_ref()
                        .map_or_else(|| layer.default_pixel(x, y), |p| p[local as usize])
                        .components();
                    let mut coverage = [1.];
                    if self.selection.enabled() {
                        self.selection.coverage_span(
                            cx as f64 + 0.5,
                            cy as f64 + 0.5,
                            &mut coverage,
                        );
                    }
                    let weight = p[3] * coverage[0];
                    if weight > 0. {
                        let c = [0, 1, 2]
                            .map(|i| paint_ops::adjustment::encode(p[i] / p[3]).clamp(0., 1.));
                        for i in 0..3 {
                            histogram[(i + 1) * 256 + (c[i] * 255.).round() as usize] += weight;
                        }
                        histogram[((c[0] * 0.299 + c[1] * 0.587 + c[2] * 0.114) * 255.).round()
                            as usize] += weight;
                    }
                }
                sample += stride;
            }
        }
        self.adjustment = Some(AdjustmentState {
            original: layer.clone(),
            candidate: layer.clone(),
            kind,
            changed: false,
            histogram: Arc::new(histogram),
        });
        Ok(())
    }
    pub fn update_adjustment(&mut self, settings: &Adjustment) -> Result<()> {
        settings.validate()?;
        let state = self
            .adjustment
            .as_ref()
            .ok_or(Error::InvalidArgument("no adjustment"))?;
        if state.kind != settings.kind {
            return Err(Error::InvalidArgument("adjustment session kind"));
        }
        let original = state.original.clone();
        let mut candidate = original.clone();
        let mut changed = false;
        if (3..=10).contains(&settings.kind) {
            if settings.parameters[0] >= 1. {
                changed = self.blur_layer(&original, &mut candidate, settings)?;
            }
        } else if !settings.neutral() {
            let mut keys: BTreeSet<_> = original.tiles.keys().copied().collect();
            let columns = original.white.0.div_ceil(64);
            let rows = original.white.1.div_ceil(64);
            if u64::from(columns) * u64::from(rows) > self.options.max_document_tiles as u64 {
                return Err(Error::ResourceLimit("adjustment white tiles"));
            }
            for y in 0..rows {
                for x in 0..columns {
                    keys.insert(TileCoord { x, y });
                }
            }
            if keys.len() > self.options.max_document_tiles {
                return Err(Error::ResourceLimit("adjustment tiles"));
            }
            let keys: Vec<_> = keys.into_iter().collect();
            // Bounded batches avoid one GPU dispatch/readback per tile and full-image buffers.
            for batch in keys.chunks(16) {
                let mut source = Vec::with_capacity(batch.len() * 4096);
                for key in batch {
                    if let Some(tile) = original.tiles.get(key) {
                        source.extend(tile.try_pixels()?.iter().map(|p| p.components()));
                    } else {
                        for y in 0..64 {
                            for x in 0..64 {
                                source.push(
                                    original
                                        .default_pixel(
                                            i64::from(key.signed_x()) * 64 + x,
                                            i64::from(key.signed_y()) * 64 + y,
                                        )
                                        .components(),
                                );
                            }
                        }
                    }
                }
                let output = if settings.kind>=11 {
                    source.iter().copied().map(|p|settings.tone_pixel(p)).collect()
                } else { self
                    .compute
                    .execute(&paint_ops::Operator::Adjustment(
                        settings.operator(source.clone()),
                    ))
                    .map_err(|_| Error::ResourceLimit("adjustment execution"))? };
                if output.len() != source.len() {
                    return Err(Error::InvalidArgument("adjustment output size"));
                }
                for (tile_index, key) in batch.iter().enumerate() {
                    let mut pixels = Vec::with_capacity(4096);
                    let mut modified = false;
                    for y in 0..64 {
                        let mut coverage = [1.; 64];
                        let cy = i64::from(key.signed_y()) * 64
                            + y
                            + i64::from(original.appearance.offset_y);
                        let cx = i64::from(key.signed_x()) * 64
                            + i64::from(original.appearance.offset_x);
                        if self.selection.enabled() {
                            self.selection.coverage_span(
                                cx as f64 + 0.5,
                                cy as f64 + 0.5,
                                &mut coverage,
                            );
                        }
                        for (x, amount) in coverage.into_iter().enumerate() {
                            let i = tile_index * 4096 + y as usize * 64 + x;
                            let before = Pixel::from_premultiplied(source[i])?;
                            let mut raw = output[i];
                            raw[3] = source[i][3];
                            for c in &mut raw[..3] {
                                *c = c.clamp(0., source[i][3]);
                            }
                            let after = Pixel::from_premultiplied(raw)?;
                            let amount = if cx + x as i64 >= 0
                                && cx + (x as i64) < i64::from(self.width)
                                && cy >= 0
                                && cy < i64::from(self.height)
                            {
                                amount
                            } else {
                                0.
                            };
                            let next = if amount == 0. {
                                before
                            } else if amount == 1. {
                                after
                            } else {
                                before.mix(after, amount)
                            };
                            modified |= before != next;
                            pixels.push(next);
                        }
                    }
                    if modified {
                        let tile = Arc::new(Tile::from_pixels(pixels)?);
                        self.pool.attach(&tile)?;
                        candidate.tiles.insert(*key, tile);
                        self.pool.trim()?;
                        changed = true;
                    }
                }
            }
        }
        if self.tile_count() - self.layer(original.id).unwrap().retained_tile_count()
            + candidate.retained_tile_count()
            > self.options.max_document_tiles
        {
            return Err(Error::ResourceLimit("adjustment document tiles"));
        }
        let index = self.layer_index(original.id)?;
        self.layers[index] = candidate.clone();
        let state = self.adjustment.as_mut().unwrap();
        state.candidate = candidate;
        state.changed = changed;
        self.dirty_all();
        Ok(())
    }
    pub fn finish_adjustment(&mut self, commit: bool) -> Result<bool> {
        let state = self
            .adjustment
            .take()
            .ok_or(Error::InvalidArgument("no adjustment"))?;
        let index = self.layer_index(state.original.id)?;
        self.layers[index] = state.original.clone();
        if commit && state.changed {
            let action = match state.kind {
                0 => crate::HistoryAction::Curves,
                1 => crate::HistoryAction::Levels,
                3 => crate::HistoryAction::GaussianBlur,
                5 => crate::HistoryAction::RadialBlur,
                6 => crate::HistoryAction::BoxBlur,
                7 => crate::HistoryAction::Sharpen,
                8 => crate::HistoryAction::Noise,
                9 => crate::HistoryAction::Pixelate,
                10 => crate::HistoryAction::FindEdges,
                11 => crate::HistoryAction::ColorBalance,
                12 => crate::HistoryAction::BlackWhite,
                _ => crate::HistoryAction::HueSaturation,
            };
            if let Err(e) = self.commit_with_action(
                Command::LayerEdit {
                    before: vec![state.original.clone()],
                    after: vec![state.candidate.clone()],
                    selection: None,
                },
                action,
            ) {
                self.layers[index] = state.candidate.clone();
                self.adjustment = Some(state);
                self.dirty_all();
                return Err(e);
            }
            self.layers[index] = state.candidate;
        }
        self.dirty_all();
        Ok(commit && state.changed)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn settings(kind: u32) -> Adjustment {
        Adjustment {
            kind,
            parameters: [0.; 4],
            lut: (0..=4096)
                .map(|i| {
                    let x = i as f32 / 4096.;
                    [x, x, x, 1.]
                })
                .collect(),
        }
    }
    #[test]
    fn path_blur_bend_changes_output_and_radius_is_bounded() {
        let mut s = settings(5);
        s.parameters = [1000., 2., 0.5, 0.5];
        s.lut[0] = [0., 0.5, -1., 0.];
        s.lut[1] = [1., 0.5, 0., 0.];
        s.validate().unwrap();
        s.parameters[0] = 1001.;
        assert!(s.validate().is_err());
        s.parameters[0] = 18.;
        let mut d = Document::new(64, 64).unwrap();
        d.initialize_white_background().unwrap();
        d.layers[0].appearance.offset_y = 32;
        d.begin_adjustment(5).unwrap();
        d.update_adjustment(&s).unwrap();
        let flat = d.pixel(32, 31);
        assert_eq!(flat, Pixel::TRANSPARENT);
        s.lut[1][3] = 0.4;
        d.update_adjustment(&s).unwrap();
        assert_ne!(d.pixel(32, 31), flat);
        s.lut[0][3] = 1.;
        d.update_adjustment(&s).unwrap();
        assert_eq!(d.pixel(32, 31), Pixel::TRANSPARENT);
        s.lut[1][2] = 1.;
        assert!(s.validate().is_err());
    }
    #[test]
    fn effects_preview_cancel_and_history() {
        for kind in 7..=10 {
            let mut d = Document::new(320, 64).unwrap();
            d.initialize_white_background().unwrap();
            let mut s = settings(8);
            s.parameters = [35., 0., 1., 0.];
            let before = d.pixel(255, 32);
            d.begin_adjustment(8).unwrap();
            d.update_adjustment(&s).unwrap();
            assert!(d.finish_adjustment(true).unwrap());
            let noisy = d.pixel(255, 32);
            let snapshot = |d: &Document| (240..280).map(|x| d.pixel(x, 32)).collect::<Vec<_>>();
            let source = snapshot(&d);
            s.kind = kind;
            s.parameters = [17., 1., 0., 0.];
            d.begin_adjustment(kind).unwrap();
            d.update_adjustment(&s).unwrap();
            let preview = snapshot(&d);
            assert_ne!(preview, source);
            if kind == 9 {
                assert_eq!(preview[15], preview[16]);
            }
            d.finish_adjustment(false).unwrap();
            assert_eq!(snapshot(&d), source);
            d.begin_adjustment(kind).unwrap();
            d.update_adjustment(&s).unwrap();
            assert!(d.finish_adjustment(true).unwrap());
            assert!(d.undo().unwrap());
            assert_eq!(d.pixel(255, 32), noisy);
            assert!(d.undo().unwrap());
            assert_eq!(d.pixel(255, 32), before);
        }
    }
    #[test]
    fn blur_crosses_tiles_and_restores_original() {
        for kind in [3, 5, 6] {
            let mut d = Document::new(320, 64).unwrap();
            d.initialize_white_background().unwrap();
            d.layers[0].appearance.offset_x = 256;
            let before = d.pixel(255, 32);
            let mut s = settings(kind);
            s.parameters = [9., 0., 0., 0.5];
            if kind == 5 {
                s.parameters[1] = 2.;
                s.lut[0] = [0., 0.5, -1., 0.];
                s.lut[1] = [1., 0.5, 0., 0.];
            }
            d.begin_adjustment(kind).unwrap();
            d.update_adjustment(&s).unwrap();
            let blurred = d.pixel(255, 32);
            assert_ne!(blurred, before);
            d.update_adjustment(&s).unwrap();
            assert_eq!(d.pixel(255, 32), blurred);
            d.finish_adjustment(false).unwrap();
            assert_eq!(d.pixel(255, 32), before);
            d.begin_adjustment(kind).unwrap();
            d.update_adjustment(&s).unwrap();
            assert!(d.finish_adjustment(true).unwrap());
            assert!(d.undo().unwrap());
            assert_eq!(d.pixel(255, 32), before);
            assert!(d.redo().unwrap());
            assert_eq!(d.pixel(255, 32), blurred);
        }
    }
    #[test]
    fn adjustment_histogram_tracks_original_selection_and_colorize() {
        let mut d = Document::new(65, 65).unwrap();
        d.initialize_white_background().unwrap();
        d.set_selection(crate::Selection::all(65, 65)).unwrap();
        d.begin_adjustment(2).unwrap();
        let hist = d.adjustment_histogram().unwrap();
        assert_eq!(hist.len(), 1024);
        for c in 0..4 {
            assert_eq!(hist[c * 256 + 255], 4225.);
            assert_eq!(hist[c * 256..(c + 1) * 256].iter().sum::<f32>(), 4225.);
        }
        let mut s = settings(2);
        s.parameters = [0.3, 1., -0.5, 1.];
        d.update_adjustment(&s).unwrap();
        assert_eq!(*d.adjustment_histogram().unwrap(), *hist);
        assert!(d.finish_adjustment(true).unwrap());
        assert_ne!(d.pixel(32, 32), Pixel::WHITE);
        d.undo().unwrap();
        assert_eq!(d.pixel(32, 32), Pixel::WHITE);
        assert!(d.adjustment_histogram().is_none());
    }
    #[test]
    fn adjustment_neutral_cancel_commit_history_and_selection() {
        for kind in 0..3 {
            let mut d = Document::new(96, 80).unwrap();
            d.initialize_white_background().unwrap();
            let original = d.snapshot();
            let undo = d.history_depth().0;
            d.begin_adjustment(kind).unwrap();
            assert!(d.undo().is_err());
            d.update_adjustment(&settings(kind)).unwrap();
            assert!(!d.finish_adjustment(true).unwrap());
            assert_eq!(d.history_depth().0, undo);
            let mut s = settings(kind);
            if kind == 2 {
                s.parameters = [0., 0., -0.5, 0.];
            } else {
                for p in &mut s.lut {
                    p[0] = 0.;
                    p[1] = 0.;
                    p[2] = 0.;
                }
            }
            d.begin_adjustment(kind).unwrap();
            d.update_adjustment(&s).unwrap();
            assert_ne!(d.pixel(20, 20), original.pixel(20, 20));
            assert_eq!(d.history_depth().0, undo);
            d.finish_adjustment(false).unwrap();
            assert_eq!(d.pixel(20, 20), original.pixel(20, 20));
            d.set_selection(crate::Selection::all(96, 80)).unwrap();
            let undo = d.history_depth().0;
            d.begin_adjustment(kind).unwrap();
            d.update_adjustment(&s).unwrap();
            d.finish_adjustment(true).unwrap();
            let adjusted = d.pixel(20, 20);
            assert_eq!(d.history_depth().0, undo + 1);
            d.undo().unwrap();
            assert_eq!(d.pixel(20, 20), original.pixel(20, 20));
            d.redo().unwrap();
            assert_eq!(d.pixel(20, 20), adjusted);
        }
    }
    #[test]
    fn adjustment_latest_is_from_original_invalid_request_keeps_preview() {
        let mut d = Document::new(65, 65).unwrap();
        d.initialize_white_background().unwrap();
        d.begin_adjustment(2).unwrap();
        let mut s = settings(2);
        s.parameters[2] = -0.5;
        d.update_adjustment(&s).unwrap();
        let p = d.pixel(32, 32);
        d.update_adjustment(&s).unwrap();
        assert_eq!(d.pixel(32, 32), p);
        s.parameters[2] = f32::NAN;
        assert!(d.update_adjustment(&s).is_err());
        assert_eq!(d.pixel(32, 32), p);
        d.finish_adjustment(false).unwrap();
        assert_eq!(d.pixel(32, 32), Pixel::WHITE);
    }
    #[test]
    fn adjustment_feather_offsets_alpha_and_paged_history() {
        for offset in [-7, 13] {
            let mut d = Document::with_options(
                130,
                96,
                DocumentOptions {
                    max_resident_tiles: 1,
                    max_history_bytes: 2 * TILE_BYTES + 256,
                    ..Default::default()
                },
            )
            .unwrap();
            d.initialize_white_background().unwrap();
            d.layers[0].appearance.offset_x = offset;
            let mut shape = crate::SelectionShape::geometry(
                crate::SelectionKind::Rectangle,
                23.,
                17.,
                38.,
                31.,
                true,
            );
            shape.feather = 5.;
            d.selection = crate::Selection::default()
                .apply(shape, crate::SelectionOperation::Replace, 130, 96)
                .unwrap();
            let original = d.snapshot();
            let selection = d.selection.clone();
            let mut s = settings(0);
            for p in &mut s.lut {
                p[0] = 0.;
                p[1] = 0.;
                p[2] = 0.;
            }
            d.begin_adjustment(0).unwrap();
            d.update_adjustment(&s).unwrap();
            for y in 0..96 {
                for x in 0..130 {
                    let before = original.pixel(x, y);
                    let expected = before.mix(
                        Pixel::from_straight([0., 0., 0., before.alpha()]).unwrap(),
                        selection.coverage(x as f64 + 0.5, y as f64 + 0.5),
                    );
                    assert_eq!(d.pixel(x, y), expected, "{offset} {x} {y}");
                }
            }
            d.finish_adjustment(true).unwrap();
            let after = d.snapshot();
            d.undo().unwrap();
            for y in 0..96 {
                for x in 0..130 {
                    assert_eq!(d.pixel(x, y), original.pixel(x, y));
                }
            }
            d.redo().unwrap();
            assert_eq!(d.selection, selection);
            for y in 0..96 {
                for x in 0..130 {
                    assert_eq!(d.pixel(x, y), after.pixel(x, y));
                }
            }
        }
    }
}
