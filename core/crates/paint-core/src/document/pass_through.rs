use super::*;

// Thresholds are display-space 8-bit values, pixels are premultiplied linear.
fn ramp(word:u32,p:Pixel,channel:usize)->f32 {
    if word==0 || p.alpha()==0. {return 1.;}
    let rgba=p.components();
    let encode=|i:usize| {
        let v=(rgba[i]/p.alpha()).clamp(0.,1.);
        255.*if v<=0.0031308 {12.92*v} else {1.055*v.powf(1./2.4)-0.055}
    };
    let x=if channel==0 {0.299*encode(0)+0.587*encode(1)+0.114*encode(2)}else{encode(channel-1)};
    let [a,b,c,d]=word.to_le_bytes().map(f32::from);
    let edge=|v:f32,lo:f32,hi:f32| if lo==hi {if v+0.0001>=lo {1.}else{0.}}else{((v-lo)/(hi-lo)).clamp(0.,1.)};
    edge(x,a,b)*edge(255.-x,d,c)
}
fn finish(l:&Layer,src:Pixel,dst:Pixel,next:Pixel)->Result<Pixel> {
    dst.finish_blending(l.appearance.advanced,src,next)
}
impl Pixel {
pub fn finish_blending(self,opts:[u32;9],src:Pixel,next:Pixel)->Result<Pixel> {
    let dst=self;
    if opts==[0;9] {return Ok(next);}
    let mut weight=1.;
    for ch in 0..4 {
        weight*=ramp(opts[1+ch*2],src,ch)*ramp(opts[2+ch*2],dst,ch);
    }
    let mut out=dst.mix(next,weight);
    if opts[0]&7==7 {return Ok(dst);}
    if opts[0]&7!=0 && out.alpha()>0. {
        let mut rgb=out.components();
        for i in 0..3 {
            rgb[i]=if opts[0]&(1<<i)==0 {rgb[i]/out.alpha()}else if dst.alpha()>0. {dst.components()[i]/dst.alpha()}else{0.};
            rgb[i]=rgb[i].clamp(0.,1.);
        }
        out=Pixel::from_straight(rgb)?;
    }
    Ok(out)
}
}

pub(super) fn composite_samples(
    layers: &[Layer],
    samples: RowSamples<'_>,
    y: u32,
    root: u64,
) -> Result<Vec<Pixel>> {
    let mut renderer = Rows {
        shown: layers
            .iter()
            .zip(visibility(layers, root))
            .map(|(l, v)| (l.id, v))
            .collect(),
        intrinsic: std::cell::RefCell::new(BTreeMap::new()),
        deep:layers.iter().any(|l|l.appearance.advanced[0]&16!=0),
        children: BTreeMap::new(),
        masks: BTreeMap::new(),
        samples,
        y,
    };
    for layer in layers {
        if layer.mask {
            renderer.masks.insert(layer.parent, layer);
        } else {
            renderer
                .children
                .entry(layer.parent)
                .or_default()
                .push(layer);
        }
    }
    renderer.stack(root, vec![Pixel::TRANSPARENT; samples.len()])
}
struct Rows<'a> {
    deep:bool,
    shown: BTreeMap<u64, bool>,
    intrinsic: std::cell::RefCell<BTreeMap<u64, Vec<Pixel>>>,
    children: BTreeMap<u64, Vec<&'a Layer>>,
    masks: BTreeMap<u64, &'a Layer>,
    samples: RowSamples<'a>,
    y: u32,
}
impl Rows<'_> {
    fn shown(&self, l: &Layer) -> bool {
        self.shown[&l.id]
    }
    fn mask(&self, l: &Layer) -> Result<Vec<f32>> {
        if let Some(mask) = self.masks.get(&l.id).filter(|m| self.shown(m)) {
            Ok(self
                .samples
                .read(mask, self.y)?
                .iter()
                .map(|p| 1. - p.alpha() * mask.properties.opacity)
                .collect())
        } else {
            Ok(vec![1.; self.samples.len()])
        }
    }
    fn raw(&self, l: &Layer) -> Result<Vec<Pixel>> {
        if !self.shown(l) {
            return Ok(vec![Pixel::TRANSPARENT; self.samples.len()]);
        }
        if l.group {
            if let Some(row) = self.intrinsic.borrow().get(&l.id) {
                return Ok(row.clone());
            }
            let row = self.stack(l.id, vec![Pixel::TRANSPARENT; self.samples.len()])?;
            self.intrinsic.borrow_mut().insert(l.id, row.clone());
            Ok(row)
        } else {
            self.samples.read(l, self.y)
        }
    }
    fn source(&self, l: &Layer) -> Result<Vec<Pixel>> {
        let mut pixels = self.raw(l)?;
        if !self.masks.get(&l.id).is_some_and(|m| self.shown(m)) {
            return Ok(pixels);
        }
        for (p, m) in pixels.iter_mut().zip(self.mask(l)?) {
            *p = p.scaled(m);
        }
        Ok(pixels)
    }
    fn clipped(&self, l: &Layer, pixels: &mut [Pixel], coverage: &[f32]) -> Result<()> {
        if !self.shown(l) {
            return Ok(());
        }
        let weight = l.properties.opacity * l.appearance.fill;
        if l.appearance.blend == crate::BlendMode::PassThrough {
            let after = self.stack(l.id, pixels.to_vec())?;
            for (((dst, src), mask), coverage) in pixels
                .iter_mut()
                .zip(after)
                .zip(self.mask(l)?)
                .zip(coverage)
            {
                if *dst == src {
                    continue;
                }
                let a = src.alpha();
                let color = if a == 0. {
                    Pixel::TRANSPARENT
                } else {
                    let c = src.components();
                    Pixel::from_straight([c[0] / a, c[1] / a, c[2] / a, dst.alpha()])?
                };
                *dst = finish(l,src,*dst,dst.mix(color, weight * mask * coverage))?;
            }
        } else {
            // An adjustment transforms the composited backdrop and never adds
            // opacity. A clipped one sees just its chain's prepared colors.
            let source = if let Some(filter)=l.adjustment_filter() {
                let mut values=Vec::with_capacity(pixels.len());
                for (dst,mask) in pixels.iter().zip(self.mask(l)?) {
                    let [r,g,b,a]=filter.filter_pixel(*dst)?.components();
                    values.push(if a==0. { Pixel::TRANSPARENT } else {
                        Pixel::from_straight([(r/a).clamp(0.,1.),(g/a).clamp(0.,1.),(b/a).clamp(0.,1.),mask])?
                    });
                }
                values
            } else { self.source(l)? };
            for (i, ((dst, src), coverage)) in
                pixels.iter_mut().zip(source).zip(coverage).enumerate()
            {
                let a = dst.alpha();
                if a == 0. {
                    continue;
                }
                let next = if l.appearance.blend == crate::BlendMode::Normal {
                    dst.paint_preserving_alpha(src, weight)
                } else {
                    let c = dst.components();
                    let opaque = Pixel::from_straight([
                        (c[0] / a).clamp(0., 1.),
                        (c[1] / a).clamp(0., 1.),
                        (c[2] / a).clamp(0., 1.),
                        1.,
                    ])?;
                    crate::blend_pixel(
                        src.scaled(weight),
                        opaque,
                        l.appearance.blend,
                        self.samples.x(i),
                        self.y,
                        u64::from(l.appearance.dissolve_seed),
                    )
                    .scaled(a)
                };
                *dst = finish(l,src,*dst,dst.mix(next, *coverage))?;
            }
        }
        Ok(())
    }
    // Deep knockout crosses isolated groups. Carry its alpha through each
    // ancestor mask without treating the transparent hole as painted color.
    fn holes(&self,parent:u64)->Result<Vec<f32>> {
        let mut row=vec![0.;self.samples.len()];
        for &child in self.children.get(&parent).into_iter().flatten() {
            if !self.shown(child) || child.clipped {continue;}
            let mut alpha=if child.appearance.advanced[0]&16!=0 {
                self.raw(child)?.iter().map(|p|p.alpha()).collect::<Vec<_>>()
            }else if child.group {self.holes(child.id)?}else{continue;};
            for ((out,a),mask) in row.iter_mut().zip(alpha.drain(..)).zip(self.mask(child)?) {
                *out+=(1.-*out)*a*child.properties.opacity*mask;
            }
        }
        Ok(row)
    }
    fn stack(&self, parent: u64, mut output: Vec<Pixel>) -> Result<Vec<Pixel>> {
        let Some(children) = self.children.get(&parent) else {
            return Ok(output);
        };
        let entry=children.iter().any(|l| l.appearance.advanced[0]&8!=0).then(||output.clone());
        let mut at = 0;
        while at < children.len() {
            let base = children[at];
            let mut end = at + 1;
            while end < children.len() && children[end].clipped {
                end += 1;
            }
            if base.clipped || !self.shown(base) {
                at = end;
                continue;
            }
            let weight = base.properties.opacity * base.appearance.fill;
            if base.filter.is_some() {
                let full=vec![1.;output.len()];
                self.clipped(base,&mut output,&full)?;
                for clip in &children[at+1..end] {
                    self.clipped(clip,&mut output,&full)?;
                }
            } else if base.appearance.blend == crate::BlendMode::PassThrough {
                let mut after = self.stack(base.id, output.clone())?;
                if end > at + 1 {
                    let coverage: Vec<_> = self.raw(base)?.iter().map(|p| p.alpha()).collect();
                    for clipped in &children[at + 1..end] {
                        self.clipped(clipped, &mut after, &coverage)?;
                    }
                }
                for ((dst, src), mask) in output.iter_mut().zip(after).zip(self.mask(base)?) {
                    if *dst != src {
                        *dst = finish(base,src,*dst,dst.mix(src, weight * mask))?;
                    }
                }
            } else {
                if self.deep && base.group {
                    for ((dst,hole),mask) in output.iter_mut().zip(self.holes(base.id)?).zip(self.mask(base)?) {
                        *dst=dst.scaled(1.-hole*mask*weight);
                    }
                }
                let mut source = self.source(base)?;
                let separate=base.appearance.advanced[0]&32!=0 && end>at+1;
                let coverage=if separate {
                    source.iter().map(|p|p.alpha()*weight).collect()
                }else{vec![1.;self.samples.len()]};
                if !separate {
                    for clipped in &children[at+1..end] {
                        self.clipped(clipped,&mut source,&coverage)?;
                    }
                }
                for (i, (dst, src)) in output.iter_mut().zip(source).enumerate() {
                    if src.alpha()==0. && base.appearance.advanced[0]&7==0 { continue; }
                    let under=match base.appearance.advanced[0]&24 {
                        8=>entry.as_ref().unwrap()[i],
                        16=>Pixel::TRANSPARENT,
                        _=>*dst,
                    };
                    let backdrop=if base.appearance.advanced[0]&24==0 {*dst}else{dst.mix(under,src.alpha()*base.properties.opacity)};
                    let next=crate::blend_pixel(
                        src.scaled(weight),
                        backdrop,
                        base.appearance.blend,
                        self.samples.x(i),
                        self.y,
                        u64::from(base.appearance.dissolve_seed),
                    );
                    *dst=finish(base,src,*dst,next)?;
                }
                if separate {
                    for clipped in &children[at+1..end] {
                        self.clipped(clipped,&mut output,&coverage)?;
                    }
                }
            }
            at = end;
        }
        Ok(output)
    }
}
