use super::*;
use crate::brush_program::TipGeometry;
use crate::{WetCarrier, WetDab, WetSample};
#[derive(Clone, Debug)]
pub(super) struct WetStroke {
    pub(super) carrier: WetCarrier,
    pub(super) secondary: Option<WetCarrier>,
    pub(super) all_layers: bool,
    pub(super) work_per_dab: usize,
}
impl Document {
    pub fn begin_configured_dual_wet_brush_stroke(
        &mut self,
        definition: BrushDefinition,
        first: InputPoint,
        retained: Option<&crate::WetInk>,
    ) -> Result<()> {
        self.idle()?;
        if !definition.wet.enabled()
            || !definition.dual.enabled()
            || !definition.dual.color().enabled()
            || definition.brush.mode != BrushMode::Paint
        {
            return Err(Error::InvalidArgument("dual wet paint definition required"));
        }
        let second = if definition.dual.color().use_background() {
            definition.brush.background_color
        } else {
            definition.brush.color
        };
        let diameter = definition.dual.nominal_diameter(definition.brush.radius)?;
        let ink = crate::WetInk::for_stroke(
            definition.wet,
            definition.brush.radius * 2.,
            definition.brush.color,
            Some((diameter, second)),
            retained,
        )?;
        let all_layers = definition.wet.all_layers();
        self.begin_brush_stroke_inner(
            definition,
            first,
            Some(WetStroke {
                carrier: ink.primary,
                secondary: ink.secondary,
                all_layers,
                work_per_dab: 0,
            }),
            None,
            None,
        )
    }
    pub fn end_wet_ink_stroke(&mut self) -> Result<(bool, crate::WetInk)> {
        if self.stroke.as_ref().ok_or(Error::NoStroke)?.wet.is_none() {
            return Err(Error::InvalidArgument("not a wet stroke"));
        }
        let (changed, ink) = self.finish_stroke()?;
        Ok((changed, ink.expect("wet stroke")))
    }
    pub fn begin_wet_brush_stroke(
        &mut self,
        definition: BrushDefinition,
        first: InputPoint,
        carrier: &WetCarrier,
        all_layers: bool,
    ) -> Result<()> {
        if definition.wet.enabled() {
            return Err(Error::InvalidArgument("use configured wet stroke entry"));
        }
        self.begin_brush_stroke_inner(
            definition,
            first,
            Some(WetStroke {
                carrier: carrier.clone(),
                secondary: None,
                all_layers,
                work_per_dab: 0,
            }),
            None,
            None,
        )
    }
    /// Capture preset policy and start with a private, optionally retained reservoir.
    pub fn begin_configured_wet_brush_stroke(
        &mut self,
        definition: BrushDefinition,
        first: InputPoint,
        retained: Option<&WetCarrier>,
    ) -> Result<()> {
        self.begin_configured_wet_with_taper(definition, first, retained, None)
    }
    pub fn begin_configured_tapered_wet_brush_stroke(
        &mut self,
        definition: BrushDefinition,
        first: InputPoint,
        retained: Option<&WetCarrier>,
        taper: &crate::StrokeTaper,
    ) -> Result<()> {
        self.begin_configured_wet_with_taper(definition, first, retained, Some(taper))
    }
    fn begin_configured_wet_with_taper(
        &mut self,
        definition: BrushDefinition,
        first: InputPoint,
        retained: Option<&WetCarrier>,
        taper: Option<&crate::StrokeTaper>,
    ) -> Result<()> {
        self.idle()?;
        let policy = definition.wet;
        if !policy.enabled() {
            return Err(Error::InvalidArgument("wet preset is disabled"));
        }
        let mut carrier = if let Some(previous) = retained {
            previous.reconfigured(policy.mix(), definition.brush.radius * 2.)?
        } else {
            WetCarrier::new(
                policy.mix(),
                definition.brush.radius * 2.,
                Pixel::TRANSPARENT,
            )?
        };
        if policy.auto_clean() {
            carrier.clean()?;
        }
        if policy.auto_load()
            && !matches!(
                definition.brush.mode,
                BrushMode::Smudge {
                    finger_painting: false,
                    ..
                }
            )
        {
            carrier.reload(definition.brush.color)?;
        }
        let all_layers = match definition.brush.mode {
            BrushMode::Smudge { all_layers, .. } => all_layers,
            _ => policy.all_layers(),
        };
        self.begin_brush_stroke_inner(
            definition,
            first,
            Some(WetStroke {
                carrier,
                secondary: None,
                all_layers,
                work_per_dab: 0,
            }),
            taper,
            None,
        )
    }
    pub fn end_wet_brush_stroke(&mut self) -> Result<(bool, WetCarrier)> {
        if self
            .stroke
            .as_ref()
            .ok_or(Error::NoStroke)?
            .wet
            .as_ref()
            .is_some_and(|w| w.secondary.is_some())
        {
            return Err(Error::InvalidArgument("use full wet ink end"));
        }
        if self.stroke.as_ref().ok_or(Error::NoStroke)?.wet.is_none() {
            return Err(Error::InvalidArgument("not a wet stroke"));
        }
        let (changed, wet) = self.finish_stroke()?;
        Ok((changed, wet.expect("validated wet stroke").primary))
    }
    pub(super) fn validate_wet_start(
        &self,
        program: &BrushProgram,
        brush: Brush,
        first: InputPoint,
        wet: &mut WetStroke,
    ) -> Result<()> {
        if brush.mode == BrushMode::Erase
            || first.tool == Tool::Eraser
            || (program.dual.as_ref().is_some_and(|d| d.color.enabled()) && wet.secondary.is_none())
        {
            return Err(Error::InvalidArgument("unsupported wet dual color or tool"));
        }
        if wet.all_layers && self.layer(self.active_layer).is_some_and(|l| l.mask) {
            return Err(Error::InvalidArgument("all-layer wet sampling on mask"));
        }
        let setting = wet.carrier.settings();
        let reads = setting.wetness() > 0. && (setting.pickup() > 0. || setting.mix() > 0.);
        let layers = if wet.all_layers {
            self.layers.len().saturating_mul(16).max(1)
        } else {
            1
        };
        let sample = if reads {
            layers
                .saturating_mul(4)
                .saturating_add(if program.has_mask() { 8 } else { 1 })
                .saturating_add(if program.has_texture() { 8 } else { 0 })
                .saturating_add(if program.dual.is_some() { 8 } else { 0 })
        } else {
            0
        };
        wet.work_per_dab = wet
            .carrier
            .edge()
            .saturating_pow(2)
            .saturating_mul(6usize.saturating_add(sample))
            .saturating_add(if program.color.active() { 64 } else { 0 });
        if let Some(secondary) = &wet.secondary {
            let dual = program.dual.as_ref().expect("wet pair");
            wet.work_per_dab = wet
                .work_per_dab
                .saturating_add(
                    secondary
                        .edge()
                        .saturating_pow(2)
                        .saturating_mul(6usize.saturating_add(sample)),
                )
                .saturating_add(
                    dual.colored_work(1, crate::BlendMode::Normal)
                        .saturating_mul(8),
                )
                .saturating_add(
                    ((brush.radius * 2. + 3.).ceil() as usize)
                        .saturating_pow(2)
                        .saturating_mul(32),
                );
        }
        Ok(())
    }
    pub(super) fn prepare_wet<F>(
        &self,
        stroke: &Stroke,
        point: InputPoint,
        radius: f64,
        geometry: TipGeometry,
        coverage: F,
    ) -> Result<Option<WetDab>>
    where
        F: FnMut(f64, f64) -> Result<f32>,
    {
        let Some(wet) = &stroke.wet else {
            return Ok(None);
        };
        self.prepare_wet_carrier(
            stroke,
            &wet.carrier,
            geometry.wet_geometry(point, radius),
            coverage,
        )
        .map(Some)
    }
    pub(super) fn prepare_wet_carrier<F>(
        &self,
        stroke: &Stroke,
        carrier: &WetCarrier,
        geometry: crate::WetDabGeometry,
        mut coverage: F,
    ) -> Result<WetDab>
    where
        F: FnMut(f64, f64) -> Result<f32>,
    {
        let wet = stroke.wet.as_ref().expect("wet stroke");
        // Four bilinear taps usually share one page. Hold only the most recent
        // page during pickup, releasing it before loading another (even at budget 1).
        let layer = self
            .layer(stroke.layer)
            .ok_or(Error::LayerNotFound(stroke.layer))?;
        let settings = carrier.settings();
        let mut weights = Vec::new();
        if wet.secondary.is_none() && !wet.all_layers && !layer.mask && geometry.diameter >= 256.
            && !stroke.first_dab && self.compute.stamp_supported() && layer.appearance.offset_x == 0
            && layer.appearance.offset_y == 0 && settings.wetness() > 0.
            && (settings.pickup() > 0. || settings.mix() > 0.) {
            if let Some(dab) = self.device_wet_mix(layer, carrier, geometry, &mut |x,y| {
                let weight = coverage(x,y)?;
                weights.push(weight);
                Ok(weight)
            })? { return Ok(dab); }
        }
        let mut weights = weights.into_iter();
        let mut cached_coord = None;
        let mut cached_pixels = None;
        carrier.prepare_dab(geometry, |x, y| {
            let weight = match weights.next() {
                Some(value) => value,
                None => coverage(x, y)?,
            };
            if weight == 0. {
                return Ok(WetSample {
                    color: Pixel::TRANSPARENT,
                    pickup_weight: 0.,
                });
            }
            let sx = x - 0.5;
            let sy = y - 0.5;
            let ix = sx.floor() as i64;
            let iy = sy.floor() as i64;
            let fx = (sx - ix as f64) as f32;
            let fy = (sy - iy as f64) as f32;
            let mut sample = |x: i64, y: i64| -> Result<Pixel> {
                if x < 0 || y < 0 || x >= i64::from(self.width) || y >= i64::from(self.height) {
                    return Ok(Pixel::TRANSPARENT);
                }
                if wet.all_layers {
                    self.try_pixel(x as u32, y as u32)
                } else {
                    let x = x - i64::from(layer.appearance.offset_x);
                    let y = y - i64::from(layer.appearance.offset_y);
                    let bound = i64::from(crate::MAX_DIMENSION) * 2;
                    if !(-bound..bound).contains(&x) || !(-bound..bound).contains(&y) {
                        return Err(Error::InvalidArgument("sample outside coordinate budget"));
                    }
                    let coord =
                        TileCoord::from_signed(x.div_euclid(64) as i32, y.div_euclid(64) as i32);
                    if cached_coord != Some(coord) {
                        drop(cached_pixels.take());
                        cached_pixels = layer
                            .tiles
                            .get(&coord)
                            .map(|t| t.try_pixels())
                            .transpose()?;
                        cached_coord = Some(coord);
                    }
                    let value = match &cached_pixels {
                        Some(data) => data[(y.rem_euclid(64) * 64 + x.rem_euclid(64)) as usize],
                        None => layer.default_pixel(x, y),
                    };
                    if layer.mask {
                        let visible = 1. - value.alpha();
                        // Mask coverage is display gray. The wet smudge carrier
                        // stores linear color, matching foreground/manual loads.
                        let visible = if matches!(stroke.brush.mode, BrushMode::Smudge { .. }) {
                            if visible <= 0.04045 {
                                visible / 12.92
                            } else {
                                ((visible + 0.055) / 1.055).powf(2.4)
                            }
                        } else {
                            visible
                        };
                        Pixel::from_straight([visible, visible, visible, 1.])
                    } else {
                        Ok(value)
                    }
                }
            };
            let top = if fx == 0. {
                sample(ix, iy)?
            } else {
                sample(ix, iy)?.mix(sample(ix + 1, iy)?, fx)
            };
            let color = if fy == 0. {
                top
            } else {
                let bottom = if fx == 0. {
                    sample(ix, iy + 1)?
                } else {
                    sample(ix, iy + 1)?.mix(sample(ix + 1, iy + 1)?, fx)
                };
                top.mix(bottom, fy)
            };
            Ok(WetSample {
                color,
                pickup_weight: weight,
            })
        })
    }
    pub(super) fn commit_wet(stroke: &mut Stroke, dab: Option<WetDab>) -> Result<()> {
        if let Some(dab) = dab {
            stroke
                .wet
                .as_mut()
                .expect("prepared wet stroke")
                .carrier
                .commit(dab)?;
        }
        Ok(())
    }
    pub(super) fn wet_secondary_coverage(
        stroke: &Stroke,
        x: f64,
        y: f64,
        appearance: crate::LayerAppearance,
    ) -> Result<f32> {
        let x = x.floor() as i64 - i64::from(appearance.offset_x);
        let y = y.floor() as i64 - i64::from(appearance.offset_y);
        let coord = TileCoord::from_signed(x.div_euclid(64) as i32, y.div_euclid(64) as i32);
        stroke.dual_coverage.get(&coord).map_or(Ok(0.), |t| {
            Ok(t.try_pixels()?[(y.rem_euclid(64) * 64 + x.rem_euclid(64)) as usize].alpha())
        })
    }
    pub(super) fn wet_contribution(
        before: Pixel,
        ink: Pixel,
        coverage: f32,
        ceiling: f32,
    ) -> Result<Pixel> {
        let old = before.components();
        let source = ink.components();
        let cap = ceiling.max(old[3]);
        let q = coverage * source[3];
        let alpha = (old[3] + q * (cap - old[3])).clamp(0., 1.);
        Pixel::from_premultiplied([
            (old[0] * (1. - q) + source[0] * coverage * cap).clamp(0., alpha),
            (old[1] * (1. - q) + source[1] * coverage * cap).clamp(0., alpha),
            (old[2] * (1. - q) + source[2] * coverage * cap).clamp(0., alpha),
            alpha,
        ])
    }
}

#[cfg(test)]
#[path = "document_wet_dual_tests.rs"]
mod dual_tests;
#[cfg(test)]
#[path = "tests/document_wet_tests.rs"]
mod tests;

impl Document {
    // Keep double precision document coordinates on the host. The device gathers
    // resident samples and performs ordered bilinear pickup, mixing and deposit.
    fn device_wet_mix(&self, layer: &Layer, carrier:&WetCarrier, geometry:crate::WetDabGeometry,
        weight:&mut impl FnMut(f64,f64)->Result<f32>) -> Result<Option<WetDab>> {
        let edge=carrier.edge();
        let mut taps=vec![(0u64,0u32);edge*edge*4];
        let mut sources=vec![None; taps.len()];
        let mut weights=Vec::with_capacity(edge*edge);
        let (s,c)=f64::from(geometry.angle).to_radians().sin_cos();
        let settings=carrier.settings();
        let decay=carrier.decay(geometry)?;
        for row in 0..edge {
            for col in 0..edge {
                let x=((col as f64+0.5)/edge as f64-0.5)*f64::from(geometry.diameter);
                let y=((row as f64+0.5)/edge as f64-0.5)*f64::from(geometry.diameter)*f64::from(geometry.roundness);
                let px=geometry.x+x*c-y*s;
                let py=geometry.y+x*s+y*c;
                let w=weight(px,py)?;
                if !(0. ..=1.).contains(&w) {return Err(Error::InvalidArgument("wet pickup weight"));}
                let ix=(px-0.5).floor() as i64;
                let iy=(py-0.5).floor() as i64;
                let fx=(px-0.5-ix as f64) as f32;
                let fy=(py-0.5-iy as f64) as f32;
                weights.push([fx,fy,w*settings.wetness(),decay]);
                if w==0. { continue; }
                for dy in 0..=i64::from(fy!=0.) { for dx in 0..=i64::from(fx!=0.) {
                    let (x,y)=(ix+dx,iy+dy);
                    if x<0 || y<0 || x>=self.width as i64 || y>=self.height as i64 {continue;}
                    let coord=TileCoord::from_signed((x/64) as i32,(y/64) as i32);
                    let i=(row*edge+col)*4+(dy*2+dx) as usize;
                    if let Some(t)=layer.tiles.get(&coord) {
                        taps[i]=(t.id,((y%64)*64+x%64) as u32);
                        sources[i]=Some(t);
                    } else if layer.default_pixel(x,y)==Pixel::WHITE {taps[i].1=1;}
                }}
            }
        }
        let initial=carrier.initial_ink();
        let input=paint_ops::WetMixInput{prior:carrier.device.as_ref(),initial:&initial,taps:&taps,
            weights:&weights,settings:[settings.pickup(),settings.mix(),settings.deposit(),0.]};
        let handle=self.compute.wet_mix(input,&|i|{
            Some(sources[i]?.try_pixels().ok()?[taps[i].1 as usize].components())
        });
        Ok(handle.map(|h|carrier.device_dab(geometry,h)))
    }
}

impl Document {
    pub(super) fn paint_wet_tiles(&mut self, before:&mut BTreeMap<TileCoord, Option<Arc<Tile>>>,
        coverage:&mut BTreeMap<TileCoord, Arc<Tile>>, index:usize, stamp:&paint_ops::Stamp<'_>,
        dab:&WetDab, radius:f64, roundness:f32) -> Result<Option<bool>> {
        let [x0,y0,x1,y1]=stamp.bounds;
        let count=((x1.div_ceil(64)-x0/64)*(y1.div_ceil(64)-y0/64)) as usize;
        if count>4096 || count*4>self.options.max_resident_tiles || count==0 {return Ok(None);}
        let layer=&self.layers[index];
        let mut tiles=Vec::with_capacity(count);
        let mut sources=Vec::with_capacity(count);
        for ty in y0/64..y1.div_ceil(64) {
            for tx in x0/64..x1.div_ceil(64) {
                let coord=TileCoord::from_signed(tx as i32,ty as i32);
                let now=layer.tiles.get(&coord);
                let base=before.get(&coord).map_or(now,Option::as_ref);
                let src=[now,base,coverage.get(&coord)];
                tiles.push(paint_ops::StampTile{implicit_coat:false,xy:[tx,ty],taps:[0;4],versions:src.map(|v|v.map_or(0,|t|t.id)),
                    next:[Tile::reserve_id(),Tile::reserve_id()]});
                sources.push(src);
            }
        }
        let ink:Vec<_>=dab.output().iter().map(|p|p.components()).collect();
        let grid=paint_ops::WetGrid{resident_tiles:self.options.max_resident_tiles,device:dab.device.as_ref(),ink:&ink,edge:dab.edge() as u32,
            diameter:[radius as f32*2.,radius as f32*2.*roundness]};
        let Some(out)=self.compute.wet_stamp(stamp,&grid,&tiles,&|i,k|{
            Some(sources[i][k]?.try_pixels().ok()?.iter().map(|p|p.components()).collect())
        }) else {return Ok(None)};
        if out.len()!=tiles.len(){return Ok(None);}
        let mut count=self.tile_count();
        for (tile,(image,ledger)) in tiles.into_iter().zip(out) {
            let coord=TileCoord::from_signed(tile.xy[0] as i32,tile.xy[1] as i32);
            if let Some(raw)=ledger {
                if !coverage.contains_key(&coord) && coverage.len()>=self.options.max_document_tiles {
                    return Err(Error::ResourceLimit("wet pressure tile limit"));
                }
                let t=Arc::new(Tile::pending_rgba(tile.next[1],raw));
                self.pool.attach(&t)?;
                coverage.insert(coord,t);
            }
            count+=usize::from(!self.layers[index].tiles.contains_key(&coord));
            if count>self.options.max_document_tiles {return Err(Error::ResourceLimit("wet document tile limit"));}
            let t=Arc::new(Tile::pending_rgba(tile.next[0],image));
            self.pool.attach(&t)?;
            let previous=self.layers[index].tiles.insert(coord,t);
            before.entry(coord).or_insert(previous);
            self.dirty_tile(coord);
            self.pool.trim()?;
        }
        Ok(Some(true))
    }
}
