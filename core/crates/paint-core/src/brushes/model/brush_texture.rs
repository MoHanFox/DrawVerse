use crate::{BrushMask, Error, Result};
use std::sync::Arc;
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum TextureSpace {
    #[default]
    Document,
    Tip,
}
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum TextureMode {
    #[default]
    Normal,
    Dissolve,
    Multiply,
    Darken,
    Lighten,
    Subtract,
    Difference,
    Screen,
    ColorBurn,
    LinearBurn,
    ColorDodge,
    LinearDodge,
    Overlay,
    SoftLight,
    HardLight,
    Exclusion,
    HardMix,
    VividLight,
    LinearLight,
    PinLight,
    Divide,
    Height,
    LinearHeight,
}
impl TextureMode {
    pub fn combine(self, base: f32, texture: f32) -> f32 {
        match self {
            Self::Normal | Self::Multiply => base * texture,
            Self::Dissolve => base * texture,
            Self::Darken => base.min(texture),
            Self::Lighten => base.max(texture),
            Self::Subtract => (base - texture).max(0.),
            Self::Difference => (base - texture).abs(),
            Self::Screen => base + texture - base * texture,
            Self::ColorBurn => {
                if base >= 1. {
                    1.
                } else if texture <= 0. {
                    0.
                } else {
                    1. - ((1. - base) / texture).min(1.)
                }
            }
            Self::LinearBurn => (base + texture - 1.).max(0.),
            Self::ColorDodge => {
                if base <= 0. {
                    0.
                } else if texture >= 1. {
                    1.
                } else {
                    (base / (1. - texture)).min(1.)
                }
            }
            Self::LinearDodge => (base + texture).min(1.),
            Self::Overlay => {
                if base < 0.5 {
                    2. * base * texture
                } else {
                    1. - 2. * (1. - base) * (1. - texture)
                }
            }
            Self::SoftLight => {
                if texture <= 0.5 {
                    base - (1. - 2. * texture) * base * (1. - base)
                } else {
                    let d = if base <= 0.25 {
                        ((16. * base - 12.) * base + 4.) * base
                    } else {
                        base.sqrt()
                    };
                    base + (2. * texture - 1.) * (d - base)
                }
            }
            Self::HardLight => {
                if texture < 0.5 {
                    2. * base * texture
                } else {
                    1. - 2. * (1. - base) * (1. - texture)
                }
            }
            Self::Exclusion => base + texture - 2. * base * texture,
            Self::HardMix => {
                if base + texture >= 1. {
                    1.
                } else {
                    0.
                }
            }
            Self::VividLight => {
                if texture <= 0.5 {
                    let texture = texture * 2.;
                    if base >= 1. {
                        1.
                    } else if texture <= 0. {
                        0.
                    } else {
                        1. - ((1. - base) / texture).min(1.)
                    }
                } else {
                    let texture = (texture - 0.5) * 2.;
                    if base <= 0. {
                        0.
                    } else if texture >= 1. {
                        1.
                    } else {
                        (base / (1. - texture)).min(1.)
                    }
                }
            }
            Self::LinearLight => (base + 2. * texture - 1.).clamp(0., 1.),
            Self::PinLight => {
                if texture < 0.5 {
                    base.min(2. * texture)
                } else {
                    base.max(2. * texture - 1.)
                }
            }
            Self::Divide => {
                if texture <= 0. {
                    1.
                } else {
                    (base / texture).min(1.)
                }
            }
            Self::Height | Self::LinearHeight => {
                return self.combine_height(base, texture, 1.);
            }
        }
        .clamp(0., 1.)
    }
    /// Krita-compatible height coverage. `depth` is the texture strength.
    pub fn combine_height(self, base: f32, texture: f32, depth: f32) -> f32 {
        let inverse = 1. - 0.99 * depth.clamp(0., 1.);
        match self {
            Self::Height => (base / inverse - (texture + inverse)).clamp(0., 1.),
            Self::LinearHeight => {
                let modified = base / inverse - inverse;
                let multiply = if texture <= 0. {
                    1.
                } else {
                    modified / texture
                };
                multiply.max(modified - texture).clamp(0., 1.)
            }
            _ => self.combine(base, texture),
        }
    }
}
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct TextureSettings {
    space: TextureSpace,
    mode: TextureMode,
    scale: f32,
    angle: f32,
    depth: f32,
    brightness: f32,
    contrast: f32,
    minimum_depth: f32,
    depth_jitter: f32,
    depth_pressure: bool,
    invert: bool,
    offset_x: f64,
    offset_y: f64,
}
impl Default for TextureSettings {
    fn default() -> Self {
        Self {
            space: TextureSpace::Document,
            mode: TextureMode::Normal,
            scale: 1.,
            angle: 0.,
            depth: 1.,
            brightness: 0.,
            contrast: 0.,
            minimum_depth: 0.,
            depth_jitter: 0.,
            depth_pressure: false,
            invert: false,
            offset_x: 0.,
            offset_y: 0.,
        }
    }
}
impl TextureSettings {
    pub fn new(
        space: TextureSpace,
        scale: f32,
        angle: f32,
        depth: f32,
        invert: bool,
        offset_x: f64,
        offset_y: f64,
    ) -> Result<Self> {
        if !scale.is_finite()
            || !(0.01..=100.).contains(&scale)
            || !angle.is_finite()
            || !(-180. ..=180.).contains(&angle)
            || !depth.is_finite()
            || !(0. ..=1.).contains(&depth)
            || [offset_x, offset_y]
                .iter()
                .any(|v| !v.is_finite() || v.abs() > 1_000_000.)
        {
            return Err(Error::InvalidArgument("texture parameters"));
        }
        Ok(Self {
            space,
            mode: TextureMode::Normal,
            scale,
            angle,
            depth,
            brightness: 0.,
            contrast: 0.,
            minimum_depth: 0.,
            depth_jitter: 0.,
            depth_pressure: false,
            invert,
            offset_x,
            offset_y,
        })
    }
    pub fn with_mode(mut self, mode: TextureMode) -> Self {
        self.mode = mode;
        self
    }
    pub fn with_adjustments(mut self, brightness: f32, contrast: f32) -> Result<Self> {
        if !brightness.is_finite()
            || !(-1. ..=1.).contains(&brightness)
            || !contrast.is_finite()
            || !(-1. ..=1.).contains(&contrast)
        {
            return Err(Error::InvalidArgument("texture adjustments"));
        }
        self.brightness = brightness;
        self.contrast = contrast;
        Ok(self)
    }
    pub fn with_depth_dynamics(
        mut self,
        minimum_depth: f32,
        depth_jitter: f32,
        depth_pressure: bool,
    ) -> Result<Self> {
        if !minimum_depth.is_finite()
            || !(0. ..=1.).contains(&minimum_depth)
            || !depth_jitter.is_finite()
            || !(0. ..=1.).contains(&depth_jitter)
            || minimum_depth > self.depth
        {
            return Err(Error::InvalidArgument("texture depth dynamics"));
        }
        self.minimum_depth = minimum_depth;
        self.depth_jitter = depth_jitter;
        self.depth_pressure = depth_pressure;
        Ok(self)
    }
    pub fn space(self) -> TextureSpace {
        self.space
    }
    pub fn mode(self) -> TextureMode {
        self.mode
    }
    pub fn scale(self) -> f32 {
        self.scale
    }
    pub fn angle(self) -> f32 {
        self.angle
    }
    pub fn depth(self) -> f32 {
        self.depth
    }
    pub fn brightness(self) -> f32 {
        self.brightness
    }
    pub fn contrast(self) -> f32 {
        self.contrast
    }
    pub fn minimum_depth(self) -> f32 {
        self.minimum_depth
    }
    pub fn depth_jitter(self) -> f32 {
        self.depth_jitter
    }
    pub fn depth_pressure(self) -> bool {
        self.depth_pressure
    }
    pub fn invert(self) -> bool {
        self.invert
    }
    pub fn offset(self) -> (f64, f64) {
        (self.offset_x, self.offset_y)
    }
}
#[derive(Debug)]
struct Level {
    width: u32,
    height: u32,
    coverage: Box<[u8]>,
}
#[derive(Debug)]
pub struct TextureResource {
    source: Arc<BrushMask>,
    levels: Vec<Level>,
    uniform: Option<u8>,
}
impl TextureResource {
    pub fn new(source: Arc<BrushMask>) -> Self {
        let (ow, oh) = source.dimensions();
        let mut levels: Vec<Level> = Vec::new();
        let mut stride = 1u32;
        loop {
            let (w, h, bytes) = levels.last().map_or((ow, oh, source.coverage()), |l| {
                (l.width, l.height, l.coverage.as_ref())
            });
            if w == 1 && h == 1 {
                break;
            }
            let nw = w.div_ceil(2);
            let nh = h.div_ceil(2);
            let mut next = vec![0; (nw * nh) as usize];
            for y in 0..nh {
                for x in 0..nw {
                    let mut sum = 0u64;
                    let mut area = 0u64;
                    for sy in y * 2..(y * 2 + 2).min(h) {
                        for sx in x * 2..(x * 2 + 2).min(w) {
                            let weight = u64::from((ow - sx * stride).min(stride))
                                * u64::from((oh - sy * stride).min(stride));
                            sum += u64::from(bytes[(sy * w + sx) as usize]) * weight;
                            area += weight;
                        }
                    }
                    next[(y * nw + x) as usize] = ((sum + area / 2) / area) as u8;
                }
            }
            levels.push(Level {
                width: nw,
                height: nh,
                coverage: next.into_boxed_slice(),
            });
            stride *= 2;
        }
        let first = source.coverage()[0];
        let uniform = source
            .coverage()
            .iter()
            .all(|p| *p == first)
            .then_some(first);
        Self {
            source,
            levels,
            uniform,
        }
    }
    pub fn source(&self) -> &Arc<BrushMask> {
        &self.source
    }
    pub fn mip_bytes(&self) -> usize {
        self.levels.iter().map(|l| l.coverage.len()).sum()
    }
    fn level(&self, index: usize) -> View<'_> {
        if index == 0 {
            let (width, height) = self.source.dimensions();
            View {
                width,
                height,
                bytes: self.source.coverage(),
            }
        } else {
            let l = &self.levels[index - 1];
            View {
                width: l.width,
                height: l.height,
                bytes: &l.coverage,
            }
        }
    }
}
#[derive(Clone, Debug, Default)]
pub struct BrushTexture {
    enabled: bool,
    settings: TextureSettings,
    resource: Option<Arc<TextureResource>>,
}
impl BrushTexture {
    pub fn new(
        enabled: bool,
        settings: TextureSettings,
        resource: Option<Arc<TextureResource>>,
    ) -> Result<Self> {
        if enabled && resource.is_none() {
            return Err(Error::InvalidArgument(
                "enabled texture requires a resource",
            ));
        }
        Ok(Self {
            enabled,
            settings,
            resource,
        })
    }
    pub fn enabled(&self) -> bool {
        self.enabled
    }
    pub fn settings(&self) -> TextureSettings {
        self.settings
    }
    pub fn resource(&self) -> Option<&Arc<TextureResource>> {
        self.resource.as_ref()
    }
    pub fn is_default(&self) -> bool {
        !self.enabled && self.settings == TextureSettings::default() && self.resource.is_none()
    }
    /// Run on the catalog worker. Dynamic depth and tip position stay per dab.
    pub fn prepare_stamp(&self) -> Option<Arc<Vec<f32>>> {
        if let Some(texture) = self.compile() {
            let dab = texture.dab(0., 0., 1., 0., 1.);
            if texture.document_space() || dab.native_burn().is_some() {
                return texture.repeat(&dab).map(|(_, data)| data);
            }
        }
        None
    }
    pub(crate) fn compile(&self) -> Option<CompiledTexture> {
        if !self.enabled || self.settings.depth == 0. {
            return None;
        }
        if self
            .resource
            .as_ref()
            .is_some_and(|r| r.uniform == Some(if self.settings.invert { 0 } else { 255 }))
        {
            return None;
        }
        let (sine, cosine) = f64::from(self.settings.angle).to_radians().sin_cos();
        Some(CompiledTexture {
            resource: self.resource.as_ref().expect("validated texture").clone(),
            settings: self.settings,
            sine,
            cosine,
        })
    }
}
#[derive(Clone, Debug)]
pub(crate) struct CompiledTexture {
    resource: Arc<TextureResource>,
    settings: TextureSettings,
    sine: f64,
    cosine: f64,
}
#[derive(Clone, Copy)]
struct View<'a> {
    width: u32,
    height: u32,
    bytes: &'a [u8],
}
impl View<'_> {
    fn sample(self, u: f64, v: f64) -> f32 {
        // Exact texel centres on power-of-two textures need no interpolation.
        if self.width.is_power_of_two() && self.height.is_power_of_two() {
            let x = u * f64::from(self.width) - 0.5;
            let y = v * f64::from(self.height) - 0.5;
            if x == f64::from(x as i32) && y == f64::from(y as i32) {
                let ix = x as i32 as u32 & (self.width - 1);
                let iy = y as i32 as u32 & (self.height - 1);
                return (f64::from(self.bytes[(iy * self.width + ix) as usize]) / 255.) as f32;
            }
        }
        let x = (u * f64::from(self.width) - 0.5).rem_euclid(f64::from(self.width));
        let y = (v * f64::from(self.height) - 0.5).rem_euclid(f64::from(self.height));
        let x = if x >= f64::from(self.width) { 0. } else { x };
        let y = if y >= f64::from(self.height) { 0. } else { y };
        let x0 = x.floor() as u32;
        let y0 = y.floor() as u32;
        let x1 = if x0 + 1 == self.width { 0 } else { x0 + 1 };
        let y1 = if y0 + 1 == self.height { 0 } else { y0 + 1 };
        let at = |x, y| f64::from(self.bytes[(y * self.width + x) as usize]) / 255.;
        if x == f64::from(x0) && y == f64::from(y0) {
            return at(x0, y0) as f32;
        }
        let a = at(x0, y0) + (at(x1, y0) - at(x0, y0)) * (x - f64::from(x0));
        let b = at(x0, y1) + (at(x1, y1) - at(x0, y1)) * (x - f64::from(x0));
        (a + (b - a) * (y - f64::from(y0))) as f32
    }
}
pub(crate) struct TextureDab<'a> {
    lower: View<'a>,
    upper: View<'a>,
    mix: f32,
    sine: f64,
    cosine: f64,
    origin_x: f64,
    origin_y: f64,
    period_x: f64,
    period_y: f64,
    depth: f32,
    brightness: f32,
    contrast: f32,
    stamp_x: f64,
    stamp_y: f64,
    invert: bool,
    mode: TextureMode,
}
impl CompiledTexture {
    // The four most recent immutable patterns are shared across tools and
    // documents. Cache misses are built outside the lock. At most 64 MiB
    // of expanded samples can be retained by this cache.
    pub(crate) fn repeat(&self, dab: &TextureDab<'_>) -> Option<([u32; 2], Arc<Vec<f32>>)> {
        use std::sync::{Mutex, Weak};
        struct Entry {
            resource: Weak<TextureResource>,
            settings: TextureSettings,
            data: Option<([u32; 2], Arc<Vec<f32>>)>,
        }
        static CACHE: Mutex<Vec<Entry>> = Mutex::new(Vec::new());
        let key = Arc::downgrade(&self.resource);
        let matches = |e: &Entry| e.resource.ptr_eq(&key) && e.settings == self.settings;
        {
            let mut cache = CACHE.lock().unwrap_or_else(|e| e.into_inner());
            if let Some(i) = cache.iter().position(matches) {
                let entry = cache.remove(i);
                let data = entry.data.clone();
                cache.push(entry);
                return data;
            }
        }
        let data = if self.document_space() {
            dab.paper_repeat().map(|(dims, values)| (dims, Arc::new(values)))
        } else {
            let (dims, _, bytes) = dab.native_burn()?;
            Some((dims, Arc::new(bytes.iter().map(|&v| v as f32 / 255.).collect())))
        };
        let mut cache = CACHE.lock().unwrap_or_else(|e| e.into_inner());
        if let Some(entry) = cache.iter().find(|e| matches(e)) {
            return entry.data.clone();
        }
        cache.retain(|e| e.resource.strong_count() != 0);
        if cache.len() >= 4 { cache.remove(0); }
        cache.push(Entry { resource: key, settings: self.settings, data: data.clone() });
        data
    }
    pub(crate) fn document_space(&self) -> bool {
        self.settings.space == TextureSpace::Document
    }
    pub(crate) fn dab(
        &self,
        x: f64,
        y: f64,
        pressure: f32,
        tip_sine: f64,
        tip_cosine: f64,
    ) -> TextureDab<'_> {
        let s = self.settings;
        let (sine, cosine, ox, oy) = if s.space == TextureSpace::Document {
            (self.sine, self.cosine, 0., 0.)
        } else {
            (
                self.sine * tip_cosine + self.cosine * tip_sine,
                self.cosine * tip_cosine - self.sine * tip_sine,
                x,
                y,
            )
        };
        let lod = (1. / f64::from(s.scale))
            .log2()
            .clamp(0., self.resource.levels.len() as f64);
        let lower = lod.floor() as usize;
        let (w, h) = self.resource.source.dimensions();
        let mut depth = s.depth;
        if s.depth_pressure {
            depth = s.minimum_depth + (depth - s.minimum_depth) * pressure;
        }
        if s.depth_jitter > 0. {
            let mut hash =
                (x.to_bits() ^ y.to_bits().rotate_left(17)).wrapping_mul(0x9e3779b97f4a7c15);
            hash ^= hash >> 29;
            let random = (hash as f64 / (u64::MAX as f64 + 1.)) as f32;
            depth *= 1. - s.depth_jitter * random;
            depth = depth.max(s.minimum_depth);
        }
        TextureDab {
            lower: self.resource.level(lower),
            upper: self
                .resource
                .level((lower + 1).min(self.resource.levels.len())),
            mix: (lod - lower as f64) as f32,
            sine,
            cosine,
            origin_x: ox + s.offset_x,
            origin_y: oy + s.offset_y,
            period_x: f64::from(w) * f64::from(s.scale),
            period_y: f64::from(h) * f64::from(s.scale),
            depth,
            brightness: s.brightness,
            contrast: s.contrast,
            stamp_x: x,
            stamp_y: y,
            invert: s.invert,
            mode: s.mode,
        }
    }
}
impl TextureDab<'_> {
    pub(crate) fn native_burn(&self) -> Option<([u32; 2], [f64; 2], &[u8])> {
        (self.mode == TextureMode::ColorBurn
            && self.invert
            && self.mix == 0.
            && self.brightness == 0.
            && self.contrast == 0.
            && self.period_x == self.lower.width as f64
            && self.period_y == self.lower.height as f64
            && self.sine == 0.
            && self.cosine == 1.
            && self.lower.bytes.len() <= 2048 * 2048)
            .then_some((
                [self.lower.width, self.lower.height],
                [self.origin_x, self.origin_y],
                self.lower.bytes,
            ))
    }
    pub(crate) fn paper_depth(&self) -> f32 {
        self.depth
    }
    // Integer-aligned document texture: cache one repeat of the complete
    // adjustment before pressure-dependent depth, avoiding two divisions per canvas pixel.
    pub(crate) fn paper_repeat(&self) -> Option<([u32; 2], Vec<f32>)> {
        let w = self.period_x as usize;
        let h = self.period_y as usize;
        if w == 0
            || h == 0
            || w.saturating_mul(h) > 2048 * 2048
            || w as f64 != self.period_x
            || h as f64 != self.period_y
            || self.sine != 0.
            || self.cosine != 1.
        {
            return None;
        }
        // Aligned paper at native resolution needs no UV divisions or interpolation.
        // Fold brightness/contrast and inversion into one byte lookup.
        if self.mix == 0.
            && self.lower.width as usize == w
            && self.lower.height as usize == h
            && self.origin_x == 0.
            && self.origin_y == 0.
        {
            let lut: [f32; 256] = std::array::from_fn(|i| self.adjust((i as f64 / 255.) as f32));
            let pixels = self.lower.bytes.iter().map(|&v| lut[v as usize]).collect();
            return Some(([w as u32, h as u32], pixels));
        }
        let mut samples = Vec::with_capacity(w * h);
        for y in 0..h {
            for x in 0..w {
                samples.push(self.raw_sample(x as f64 + 0.5, y as f64 + 0.5));
            }
        }
        Some(([w as u32, h as u32], samples))
    }

    fn raw_sample(&self, x: f64, y: f64) -> f32 {
        let x = x - self.origin_x;
        let y = y - self.origin_y;
        let u = (x * self.cosine + y * self.sine) / self.period_x;
        let v = (-x * self.sine + y * self.cosine) / self.period_y;
        let a = self.lower.sample(u, v);
        let value = if self.mix == 0. {
            a
        } else {
            a + (self.upper.sample(u, v) - a) * self.mix
        };
        self.adjust(value)
    }
    fn adjust(&self, mut value: f32) -> f32 {
        if self.brightness != 0. {
            value = (value + self.brightness).clamp(0., 1.);
        }
        if self.contrast != 0. {
            value = ((value - 0.5) * (1. + self.contrast) + 0.5).clamp(0., 1.);
        }
        if self.invert {
            value = 1. - value;
        }
        value
    }
    fn sample(&self, x: f64, y: f64) -> f32 {
        let value = self.raw_sample(x, y);
        let depth = self.depth;
        1. - depth * (1. - value)
    }
    pub(crate) fn apply(&self, base: f32, x: f64, y: f64) -> f32 {
        if self.mode == TextureMode::Dissolve {
            let threshold = base * self.sample(x, y);
            let mut hash = (x.to_bits()
                ^ y.to_bits().rotate_left(21)
                ^ self.stamp_x.to_bits().rotate_left(7)
                ^ self.stamp_y.to_bits().rotate_left(13))
            .wrapping_mul(0x9e37_79b9_7f4a_7c15);
            hash ^= hash >> 29;
            hash = hash.wrapping_mul(0xbf58_476d_1ce4_e5b9);
            hash ^= hash >> 31;
            let random = (hash as u32 as f64 / (u32::MAX as f64 + 1.)) as f32;
            return if random < threshold { 1. } else { 0. };
        }
        if matches!(self.mode, TextureMode::Height | TextureMode::LinearHeight) {
            self.mode
                .combine_height(base, self.raw_sample(x, y), self.depth)
        } else {
            self.mode.combine(base, self.sample(x, y))
        }
    }
    pub(crate) fn coverage(&self, x: f64, y: f64) -> f32 {
        self.sample(x, y)
    }
}

#[cfg(test)]
#[path = "tests/brush_texture_tests.rs"]
mod tests;
