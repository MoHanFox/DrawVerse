//! Immutable paired secondary tips. No nested operators or per-pixel allocation.
use crate::brush_program::{MaskDab, TipGeometry};
use crate::{
    BrushDefinition, BrushDynamics, BrushMask, BrushProgram, BrushTip, Error, InputPoint, Result,
    TextureMode,
};
use std::sync::{Arc, OnceLock};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum DualSizeMode {
    #[default]
    Independent,
    Relative,
}
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum DualWidthRule {
    #[default]
    FollowPressure,
    FixedWidth,
}
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct DualSizing {
    mode: DualSizeMode,
    diameter_offset: f32,
    width_rule: DualWidthRule,
    diameter_ratio: Option<f32>,
}
impl DualSizing {
    pub fn new(
        mode: DualSizeMode,
        diameter_offset: f32,
        width_rule: DualWidthRule,
    ) -> Result<Self> {
        let limit = crate::MAX_BRUSH_RADIUS * 2. - 1.;
        if !diameter_offset.is_finite() || !(-limit..=limit).contains(&diameter_offset) {
            return Err(Error::InvalidArgument("secondary diameter offset"));
        }
        Ok(Self {
            mode,
            diameter_offset,
            width_rule,
            diameter_ratio: None,
        })
    }
    pub fn new_ratio(
        mode: DualSizeMode,
        diameter_ratio: f32,
        width_rule: DualWidthRule,
    ) -> Result<Self> {
        let limit = crate::MAX_BRUSH_RADIUS * 2.;
        if !diameter_ratio.is_finite() || !(limit.recip()..=limit).contains(&diameter_ratio) {
            return Err(Error::InvalidArgument("secondary diameter ratio"));
        }
        Ok(Self {
            mode,
            diameter_offset: 0.,
            width_rule,
            diameter_ratio: Some(diameter_ratio),
        })
    }
    pub fn diameter_ratio(self) -> Option<f32> {
        self.diameter_ratio
    }
    fn relative_radius(self, primary: f64) -> f64 {
        self.diameter_ratio
            .map_or(primary + f64::from(self.diameter_offset) / 2., |ratio| {
                primary * f64::from(ratio)
            })
            .clamp(0.5, f64::from(crate::MAX_BRUSH_RADIUS))
    }
    pub fn mode(self) -> DualSizeMode {
        self.mode
    }
    pub fn diameter_offset(self) -> f32 {
        self.diameter_offset
    }
    pub fn width_rule(self) -> DualWidthRule {
        self.width_rule
    }
    fn fixed(self) -> bool {
        self.mode == DualSizeMode::Relative && self.width_rule == DualWidthRule::FixedWidth
    }
    pub(crate) fn nominal_radius(self, primary: f32, secondary: f32) -> f32 {
        match self.mode {
            DualSizeMode::Independent => secondary,
            DualSizeMode::Relative => {
                // Preserve the original f32 offset evaluation for legacy presets.
                if let Some(ratio) = self.diameter_ratio {
                    (primary * ratio).clamp(0.5, crate::MAX_BRUSH_RADIUS)
                } else {
                    (primary + self.diameter_offset / 2.).clamp(0.5, crate::MAX_BRUSH_RADIUS)
                }
            }
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum DualMode {
    #[default]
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
    LinearHeight,
}
impl DualMode {
    pub fn is_extended(self) -> bool {
        matches!(
            self,
            Self::ColorBurn
                | Self::LinearBurn
                | Self::ColorDodge
                | Self::LinearDodge
                | Self::Overlay
                | Self::SoftLight
                | Self::HardLight
                | Self::Exclusion
                | Self::HardMix
                | Self::VividLight
                | Self::LinearLight
                | Self::PinLight
                | Self::Divide
                | Self::LinearHeight
        )
    }
    pub fn combine(self, a: f32, b: f32) -> f32 {
        if a == 0. {
            return 0.;
        }
        let mode = match self {
            Self::Multiply => TextureMode::Multiply,
            Self::Darken => TextureMode::Darken,
            Self::Lighten => TextureMode::Lighten,
            Self::Subtract => return (a * (1. - b)).clamp(0., 1.),
            Self::Difference => TextureMode::Difference,
            Self::Screen => TextureMode::Screen,
            Self::ColorBurn => TextureMode::ColorBurn,
            Self::LinearBurn => TextureMode::LinearBurn,
            Self::ColorDodge => TextureMode::ColorDodge,
            Self::LinearDodge => TextureMode::LinearDodge,
            Self::Overlay => TextureMode::Overlay,
            Self::SoftLight => TextureMode::SoftLight,
            Self::HardLight => TextureMode::HardLight,
            Self::Exclusion => TextureMode::Exclusion,
            Self::HardMix => TextureMode::HardMix,
            Self::VividLight => TextureMode::VividLight,
            Self::LinearLight => TextureMode::LinearLight,
            Self::PinLight => TextureMode::PinLight,
            Self::Divide => TextureMode::Divide,
            Self::LinearHeight => TextureMode::LinearHeight,
        };
        mode.combine(a, b).clamp(0., 1.)
    }
}
#[derive(Clone, Debug)]
pub struct SecondaryTip {
    radius: f32,
    tip: BrushTip,
    mask: Option<Arc<BrushMask>>,
    texture: crate::BrushTexture,
    dynamics: BrushDynamics,
    spacing: Option<f32>,
    flip: bool,
    flip_x: bool,
    flip_y: bool,
}
impl Default for SecondaryTip {
    fn default() -> Self {
        Self {
            radius: 12.,
            tip: BrushTip::default(),
            mask: None,
            texture: Default::default(),
            dynamics: BrushDynamics::default(),
            spacing: None,
            flip: false,
            flip_x: false,
            flip_y: false,
        }
    }
}
impl SecondaryTip {
    pub fn new(
        radius: f32,
        tip: BrushTip,
        mask: Option<Arc<BrushMask>>,
        dynamics: BrushDynamics,
    ) -> Result<Self> {
        if !radius.is_finite()
            || !(0.5..=crate::MAX_BRUSH_RADIUS).contains(&radius)
            || dynamics.pressure_opacity
            || dynamics.opacity != Default::default()
            || dynamics.color != Default::default()
            || dynamics.speed != Default::default()
            || dynamics.tangent != Default::default()
            || dynamics.distance != Default::default()
            || dynamics.tilt != Default::default()
            || dynamics.rotation != Default::default()
            || dynamics.direction != Default::default()
            || dynamics.matrix != Default::default()
            || dynamics.fade != Default::default()
        {
            return Err(Error::InvalidArgument("secondary tip parameters"));
        }
        tip.validate()?;
        Ok(Self {
            radius,
            tip,
            mask,
            texture: Default::default(),
            dynamics,
            spacing: None,
            flip: false,
            flip_x: false,
            flip_y: false,
        })
    }
    pub fn with_texture(mut self, texture: crate::BrushTexture) -> Self {
        self.texture = texture;
        self
    }
    pub fn texture(&self) -> &crate::BrushTexture {
        &self.texture
    }
    pub fn radius(&self) -> f32 {
        self.radius
    }
    /// Independent path distance as a fraction of the secondary nominal diameter.
    pub fn with_spacing(mut self, spacing: f32) -> Result<Self> {
        if !spacing.is_finite() || !(0.01..=1.).contains(&spacing) {
            return Err(Error::InvalidArgument("secondary spacing"));
        }
        self.spacing = Some(spacing);
        Ok(self)
    }
    pub fn with_mask(mut self, mask: Arc<BrushMask>) -> Result<Self> {
        if mask.resource_id().is_none() {
            return Err(Error::InvalidArgument("secondary mask identity"));
        }
        self.mask = Some(mask);
        Ok(self)
    }
    pub fn with_flip(mut self, flip: bool) -> Self {
        self.flip = flip;
        self
    }
    pub fn with_shape_flip(mut self, flip_x: bool, flip_y: bool) -> Self {
        self.flip_x = flip_x;
        self.flip_y = flip_y;
        self
    }
    pub fn spacing(&self) -> Option<f32> {
        self.spacing
    }
    pub fn flip(&self) -> bool {
        self.flip
    }
    pub fn shape_flip(&self) -> (bool, bool) {
        (self.flip_x, self.flip_y)
    }
    pub fn tip(&self) -> BrushTip {
        self.tip
    }
    pub fn mask(&self) -> Option<&Arc<BrushMask>> {
        self.mask.as_ref()
    }
    pub fn dynamics(&self) -> &BrushDynamics {
        &self.dynamics
    }
    fn is_default(&self) -> bool {
        self.radius == 12.
            && self.tip == BrushTip::default()
            && self.mask.is_none()
            && self.texture.is_default()
            && self.dynamics == BrushDynamics::default()
            && self.spacing == Some(0.25)
            && !self.flip
            && !self.flip_x
            && !self.flip_y
    }
}
#[derive(Clone, Debug)]
pub struct DualBrush {
    enabled: bool,
    mode: DualMode,
    secondary: Arc<SecondaryTip>,
    sizing: DualSizing,
    color: crate::DualColor,
}
impl Default for DualBrush {
    fn default() -> Self {
        static DEFAULT: OnceLock<Arc<SecondaryTip>> = OnceLock::new();
        Self {
            enabled: false,
            mode: DualMode::default(),
            sizing: DualSizing::default(),
            color: crate::DualColor::default(),
            secondary: DEFAULT
                .get_or_init(|| {
                    Arc::new(SecondaryTip {
                        spacing: Some(0.25),
                        ..SecondaryTip::default()
                    })
                })
                .clone(),
        }
    }
}
impl DualBrush {
    /// Nominal carrier size, shared by automatic and manual wet loading.
    pub fn nominal_diameter(&self, primary_radius: f32) -> Result<f32> {
        if !primary_radius.is_finite() || !(0.5..=crate::MAX_BRUSH_RADIUS).contains(&primary_radius)
        {
            return Err(Error::InvalidArgument("primary nominal radius"));
        }
        Ok(self
            .sizing
            .nominal_radius(primary_radius, self.secondary.radius)
            * 2.)
    }
    pub fn new(enabled: bool, mode: DualMode, secondary: SecondaryTip) -> Self {
        Self {
            enabled,
            mode,
            secondary: Arc::new(secondary),
            sizing: DualSizing::default(),
            color: crate::DualColor::default(),
        }
    }
    pub fn enabled(&self) -> bool {
        self.enabled
    }
    pub fn with_sizing(mut self, sizing: DualSizing) -> Self {
        self.sizing = sizing;
        self
    }
    pub fn sizing(&self) -> DualSizing {
        self.sizing
    }
    pub fn with_color(mut self, color: crate::DualColor) -> Self {
        self.color = color;
        self
    }
    pub fn color(&self) -> crate::DualColor {
        self.color
    }
    pub fn mode(&self) -> DualMode {
        self.mode
    }
    pub fn secondary(&self) -> &SecondaryTip {
        &self.secondary
    }
    pub fn with_secondary(mut self, secondary: SecondaryTip) -> Self {
        self.secondary = Arc::new(secondary);
        self
    }
    pub fn is_default(&self) -> bool {
        !self.enabled
            && self.mode == DualMode::default()
            && self.secondary.is_default()
            && self.sizing == DualSizing::default()
            && self.color == crate::DualColor::default()
    }
    pub(crate) fn compile(
        &self,
        primary_radius: f32,
        primary_pressure_size: bool,
        primary_size: &crate::PressureControl,
    ) -> Result<Option<CompiledDual>> {
        if !self.enabled {
            return Ok(None);
        }
        let secondary = &self.secondary;
        let radius = self.sizing.nominal_radius(primary_radius, secondary.radius);
        let definition = BrushDefinition {
            brush: crate::Brush {
                radius,
                ..Default::default()
            },
            tip: secondary.tip,
            mask: secondary.mask.clone(),
            texture: secondary.texture.clone(),
            dynamics: secondary.dynamics.clone(),
            ..Default::default()
        };
        let program = Box::new(BrushProgram::compile(definition)?);
        let step = secondary
            .spacing
            .map(|spacing| f64::from(radius * 2. * spacing) * program.spacing_scale());
        Ok(Some(CompiledDual {
            radius,
            maximum_radius: if self.sizing.fixed() {
                self.sizing.relative_radius(f64::from(primary_radius))
            } else {
                f64::from(radius)
            },
            sizing: self.sizing,
            color: self.color,
            primary_pressure_size,
            primary_size: primary_size.compile(),
            mode: self.mode,
            program,
            step,
            flip: secondary.flip,
            flip_x: secondary.flip_x,
            flip_y: secondary.flip_y,
        }))
    }
}
#[derive(Clone, Debug)]
pub(crate) struct CompiledDual {
    radius: f32,
    maximum_radius: f64,
    mode: DualMode,
    program: Box<BrushProgram>,
    step: Option<f64>,
    flip: bool,
    flip_x: bool,
    flip_y: bool,
    sizing: DualSizing,
    pub(crate) color: crate::DualColor,
    primary_pressure_size: bool,
    primary_size: Option<crate::brush_dynamics::CompiledPressureControl>,
}
impl CompiledDual {
    pub(crate) fn is_darken(&self) -> bool {
        self.mode == DualMode::Darken
    }
    pub fn has_mask(&self) -> bool {
        self.program.has_mask()
    }
    pub fn cursor_pose(
        &self,
        primary_nominal: f32,
        primary_actual: f32,
        point: InputPoint,
        pressure_known: bool,
        direction: Option<(f64, f64)>,
    ) -> Result<crate::BrushPose> {
        let nominal = self.sizing.nominal_radius(primary_nominal, self.radius);
        let mut pose = self
            .program
            .cursor_pose(nominal, point, pressure_known, direction)?;
        if self.sizing.fixed() {
            pose.radius = self.sizing.nominal_radius(primary_actual, self.radius);
        }
        Ok(pose)
    }
    pub fn step(&self) -> Option<f64> {
        self.step
    }
    pub(crate) fn pair_sampling_with_primary(&mut self) {
        self.step = None;
    }
    pub fn colored_work(&self, count: usize, tool_blend: crate::BlendMode) -> usize {
        let diameter = (self.maximum_radius
            * 2.
            * if self.program.has_mask() {
                std::f64::consts::SQRT_2
            } else {
                1.
            }
            + 3.)
            .ceil() as usize;
        let cost = self.colored_cost(tool_blend);
        count
            .saturating_mul(self.maximum_count())
            .saturating_mul(diameter * diameter)
            .saturating_mul(cost)
    }
    pub fn colored_cost(&self, tool_blend: crate::BlendMode) -> usize {
        4 + if self.color.primary_blend() != crate::BlendMode::Normal {
            8
        } else {
            0
        } + if self.color.secondary_blend() != crate::BlendMode::Normal {
            8
        } else {
            0
        } + if tool_blend != crate::BlendMode::Normal {
            8
        } else {
            0
        }
    }
    pub fn combine(&self, primary: f32, secondary: f32) -> f32 {
        self.mode.combine(primary, secondary)
    }
    pub fn path_work(&self, count: usize) -> (usize, usize) {
        if self.step.is_none() {
            return (0, 0);
        }
        let diameter = (self.maximum_radius
            * 2.
            * if self.program.has_mask() {
                std::f64::consts::SQRT_2
            } else {
                1.
            }
            + 2.)
            .ceil() as usize;
        (
            count.saturating_mul(self.maximum_count()),
            count
                .saturating_mul(diameter * diameter)
                .saturating_mul(self.sample_cost()),
        )
    }
    pub fn pressure_changed(&self, before: f32, after: f32) -> bool {
        let size_changed = if self.sizing.fixed() {
            self.primary_pressure_size
                && self
                    .primary_size
                    .as_ref()
                    .map_or(before, |p| p.response(before))
                    != self
                        .primary_size
                        .as_ref()
                        .map_or(after, |p| p.response(after))
        } else {
            self.program.tip.pressure_size
                && self.program.size_pressure(before) != self.program.size_pressure(after)
        };
        size_changed
            || (self.program.tip.pressure_flow
                && self.program.flow_pressure(before) != self.program.flow_pressure(after))
    }
    pub fn random_active(&self) -> bool {
        self.program.scatter.enabled()
            || self.program.shape_jitter.active()
            || self.color.random_active()
    }
    pub fn sample_cost(&self) -> usize {
        self.program.scatter.maximum_count()
            * (if self.program.has_mask() { 8 } else { 1 }
                + if self.program.has_texture() { 8 } else { 0 })
    }
    pub fn maximum_count(&self) -> usize {
        self.program.scatter.maximum_count()
    }
    #[allow(clippy::too_many_arguments)]
    pub fn dab(
        &self,
        point: InputPoint,
        direction: Option<f64>,
        stroke: u64,
        logical: u64,
        primary: u32,
        primary_radius: f64,
        size_scale: f64,
    ) -> DualDab<'_> {
        let stroke = stroke ^ crate::brush_random::mix(0xa4093822299f31d0 ^ u64::from(primary));
        let plan = self.program.scatter.plan(
            self.radius,
            stroke,
            logical,
            direction,
            point,
            logical.min(u64::from(u32::MAX)) as u32,
        );
        let count = plan.as_ref().map_or(1, |p| p.count);
        let flow = self.program.tip.flow
            * if self.program.tip.pressure_flow {
                self.program.flow_pressure(point.pressure)
            } else {
                1.
            };
        let mut dabs = Vec::with_capacity(count as usize);
        for child in 0..count {
            let center = plan.as_ref().map_or(point, |p| p.point(child, point));
            let shape = self.program.shape_jitter.sample(stroke, logical, child);
            let radius = if self.sizing.fixed() {
                self.sizing.relative_radius(primary_radius)
            } else {
                f64::from(
                    self.radius
                        * shape.size
                        * if self.program.tip.pressure_size {
                            self.program.size_pressure(point.pressure)
                        } else {
                            1.
                        },
                ) * size_scale
            };
            let geometry = self.program.dab_geometry(center, direction, shape);
            let (random_x, random_y) = if self.flip {
                let key = crate::brush_random::mix(
                    stroke ^ crate::brush_random::mix(logical ^ u64::from(child)),
                );
                ((key & 1) != 0, (key & 2) != 0)
            } else {
                (false, false)
            };
            let flip_x = self.flip_x ^ random_x;
            let flip_y = self.flip_y ^ random_y;
            let mask = if radius > 0. && self.program.has_mask() {
                self.program.mask_dab_with_geometry(radius, geometry)
            } else {
                None
            };
            dabs.push(SecondaryDab {
                x: center.x,
                y: center.y,
                radius,
                geometry,
                profile: self
                    .program
                    .round_profile(radius, geometry)
                    .map(round_support),
                mask,
                texture: self.program.texture_dab(center, geometry),
                texture_document_space: self
                    .program
                    .texture
                    .as_ref()
                    .is_some_and(|t| t.document_space()),
                flip_x,
                flip_y,
            });
        }
        DualDab {
            program: &self.program,
            mode: self.mode,
            flow,
            dabs,
        }
    }
}
fn round_support(profile: (f64, f64)) -> ((f64, f64), f64) {
    let outer = profile.0 + 8. * profile.1.max(0.25);
    (profile, outer * outer)
}

struct SecondaryDab<'a> {
    x: f64,
    y: f64,
    radius: f64,
    geometry: TipGeometry,
    profile: Option<((f64, f64), f64)>,
    mask: Option<MaskDab<'a>>,
    texture: Option<crate::brush_texture::TextureDab<'a>>,
    texture_document_space: bool,
    flip_x: bool,
    flip_y: bool,
}
impl SecondaryDab<'_> {
    fn local(&self, x: f64, y: f64) -> (f64, f64) {
        let dx = x - self.x;
        let dy = y - self.y;
        (
            if self.flip_x { -dx } else { dx },
            if self.flip_y { -dy } else { dy },
        )
    }
}

pub(crate) struct DualDab<'a> {
    program: &'a BrushProgram,
    mode: DualMode,
    flow: f32,
    dabs: Vec<SecondaryDab<'a>>,
}
impl DualDab<'_> {
    pub(crate) fn paired_tip(&self) -> Option<paint_ops::PairedTip<'_>> {
        let [d] = self.dabs.as_slice() else {
            return None;
        };
        if d.radius <= 0. || d.texture.is_some() {
            return None;
        }
        let (profile, image, mask) = if let Some(m) = &d.mask {
            let (profile, image, _) = m.raster_image()?;
            (profile, image, Some(m.image_owner()))
        } else {
            let ((core, width), _) = d.profile?;
            ([core as f32, width as f32], [0, 0], None)
        };
        use DualMode::*;
        let mode = match self.mode {
            Multiply => 1,
            Darken => 2,
            Lighten => 3,
            Subtract => 4,
            Difference => 5,
            Screen => 6,
            ColorBurn => 7,
            LinearBurn => 8,
            ColorDodge => 9,
            LinearDodge => 10,
            Overlay => 11,
            SoftLight => 12,
            HardLight => 13,
            Exclusion => 14,
            HardMix => 15,
            VividLight => 16,
            LinearLight => 17,
            PinLight => 18,
            Divide => 19,
            LinearHeight => 20,
        };
        Some(paint_ops::PairedTip {
            center: [d.x as f32, d.y as f32],
            profile,
            image,
            mask,
            rotation: d.geometry.raster_axes().0,
            flip: [d.flip_x, d.flip_y].map(|f| if f { -1. } else { 1. }),
            flow: self.flow,
            mode,
        })
    }
    pub fn scaled(mut self, factor: f32) -> Self {
        if factor != 1. {
            for dab in &mut self.dabs {
                dab.radius *= f64::from(factor);
                dab.profile = self
                    .program
                    .round_profile(dab.radius, dab.geometry)
                    .map(round_support);
                dab.mask = if dab.radius > 0. && self.program.has_mask() {
                    self.program
                        .mask_dab_with_geometry(dab.radius, dab.geometry)
                } else {
                    None
                };
            }
        }
        self
    }
    pub fn count(&self) -> usize {
        self.dabs.len()
    }
    pub fn bounds(&self, index: usize) -> (f64, f64, f64, f64) {
        let dab = &self.dabs[index];
        let (x, y) = self.program.extent(dab.radius, dab.geometry);
        (
            dab.x - x - 1.,
            dab.y - y - 1.,
            dab.x + x + 1.,
            dab.y + y + 1.,
        )
    }
    pub(crate) fn wet_geometry(&self, index: usize) -> Option<crate::WetDabGeometry> {
        let dab = &self.dabs[index];
        (dab.radius > 0.).then(|| {
            dab.geometry
                .wet_geometry(InputPoint::new(dab.x, dab.y, 1.), dab.radius)
        })
    }
    pub(crate) fn wet_uv(&self, index: usize, x: f64, y: f64) -> (f64, f64) {
        let dab = &self.dabs[index];
        let (dx, dy) = dab.local(x, y);
        dab.geometry.normalized(dx, dy, dab.radius)
    }
    #[inline]
    pub(crate) fn shape_coverage(&self, index: usize, x: f64, y: f64) -> f32 {
        let dab = &self.dabs[index];
        let (dx, dy) = dab.local(x, y);
        let base = if dab.radius <= 0. {
            0.
        } else if let Some(mask) = &dab.mask {
            mask.coverage(dx, dy)
        } else if let Some((profile, outer_squared)) = dab.profile {
            // The round falloff is exactly zero beyond eight shoulder widths.
            // Scattered secondary tips often miss most of the primary stamp.
            if dx * dx + dy * dy > outer_squared {
                return 0.;
            }
            crate::document::round_coverage(dx, dy, profile)
        } else {
            self.program
                .procedural_coverage_with_geometry(dx, dy, dab.radius, dab.geometry)
        };
        if base == 0. {
            return 0.;
        }
        // Document-space texture remains anchored; tip-space texture follows the
        // reflected secondary tip, using the same TextureDab operator as primary.
        dab.texture.as_ref().map_or(base, |t| {
            if dab.texture_document_space {
                t.apply(base, x, y)
            } else {
                t.apply(base, dab.x + dx, dab.y + dy)
            }
        })
    }
    #[inline]
    pub fn coverage(&self, index: usize, x: f64, y: f64) -> f32 {
        self.shape_coverage(index, x, y) * self.flow
    }
    #[inline]
    pub fn combine(&self, primary: f32, x: f64, y: f64) -> f32 {
        if primary == 0. {
            return 0.;
        }
        if self.flow == 0. {
            return self.mode.combine(primary, 0.);
        }
        if self.dabs.len() == 1 {
            return self.mode.combine(primary, self.coverage(0, x, y));
        }
        let mut coverage = 0.;
        for index in 0..self.dabs.len() {
            let amount = self.coverage(index, x, y);
            coverage += amount * (1. - coverage);
            if coverage == 1. {
                break;
            }
        }
        self.mode.combine(primary, coverage)
    }
}

#[cfg(test)]
include!("tests/brush_dual_standalone.rs");

#[cfg(test)]
#[path = "tests/brush_dual_sizing_tests.rs"]
mod sizing_tests;
