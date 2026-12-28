use crate::{
    brush_dynamics::{
        CompiledDirectionDynamics, CompiledDistanceDynamics, CompiledFadeDynamics,
        CompiledPressureControl, CompiledRotationDynamics, CompiledSpeedDynamics,
        CompiledTangentDynamics, CompiledTiltDynamics,
    },
    AngleControl, Brush, BrushDynamics, BrushMask, DynamicsSource, Error, InputPoint, Result,
    TipDynamics,
};
use std::sync::Arc;

/// Procedural tip parameters. Defaults preserve the legacy round brush.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct BrushTip {
    pub hardness: f32,
    pub roundness: f32,
    pub angle: f32,
    pub flow: f32,
    pub pressure_size: bool,
    pub pressure_flow: bool,
}

impl Default for BrushTip {
    fn default() -> Self {
        Self {
            hardness: 1.,
            roundness: 1.,
            angle: 0.,
            flow: 1.,
            pressure_size: true,
            pressure_flow: true,
        }
    }
}

impl BrushTip {
    pub fn validate(self) -> Result<()> {
        for (value, minimum, maximum) in [
            (self.hardness, 0., 1.),
            (self.roundness, 0.01, 1.),
            (self.angle, -180., 180.),
            (self.flow, 0., 1.),
        ] {
            if !value.is_finite() || !(minimum..=maximum).contains(&value) {
                return Err(Error::InvalidArgument("brush tip parameter out of range"));
            }
        }
        Ok(())
    }
}

#[derive(Clone, Debug, Default)]
pub struct BrushDefinition {
    pub brush: Brush,
    pub tip: BrushTip,
    pub mask: Option<Arc<BrushMask>>,
    pub dynamics: BrushDynamics,
    pub texture: crate::BrushTexture,
    pub dual: crate::DualBrush,
    pub smoothing: crate::BrushSmoothing,
    pub wet: crate::WetSettings,
    pub taper: crate::StrokeTaper,
    pub outline: crate::StrokeOutline,
    pub airbrush: crate::Airbrush,
    pub write_blend: crate::BlendMode,
}

impl From<Brush> for BrushDefinition {
    fn from(brush: Brush) -> Self {
        Self {
            brush,
            tip: BrushTip::default(),
            mask: None,
            dynamics: BrushDynamics::default(),
            texture: Default::default(),
            dual: Default::default(),
            smoothing: Default::default(),
            wet: Default::default(),
            taper: Default::default(),
            outline: Default::default(),
            airbrush: Default::default(),
            write_blend: Default::default(),
        }
    }
}

/// A validated immutable execution plan shared by all stroke operators.
#[derive(Clone, Debug)]
pub struct BrushProgram {
    pub(crate) outline_work: bool,
    pub(crate) taper: crate::StrokeTaper,
    pub(crate) airbrush: crate::Airbrush,
    pub(crate) smoothing: crate::BrushSmoothing,
    wet: crate::WetSettings,
    pub(crate) write_blend: crate::BlendMode,
    pub(crate) tip: BrushTip,
    sine: f64,
    cosine: f64,
    mask: Option<Arc<BrushMask>>,
    size_response: Option<CompiledPressureControl>,
    flow_response: Option<CompiledPressureControl>,
    opacity_response: Option<CompiledPressureControl>,
    pressure_opacity: bool,
    pub(crate) tip_dynamics: TipDynamics,
    pub(crate) scatter: crate::ScatterDynamics,
    pub(crate) shape_jitter: crate::ShapeJitter,
    pub(crate) transfer_jitter: crate::TransferJitter,
    pub(crate) color: crate::ColorDynamics,
    pub(crate) texture: Option<crate::brush_texture::CompiledTexture>,
    pub(crate) dual: Option<crate::brush_dual::CompiledDual>,
    speed: Option<CompiledSpeedDynamics>,
    tangent: Option<CompiledTangentDynamics>,
    distance: Option<CompiledDistanceDynamics>,
    tilt: Option<CompiledTiltDynamics>,
    rotation: Option<CompiledRotationDynamics>,
    direction: Option<CompiledDirectionDynamics>,
    fade: Option<CompiledFadeDynamics>,
    matrix: crate::DynamicsSourceMatrix,
}
#[derive(Clone, Copy, Debug)]
pub struct BrushPose {
    pub radius: f32,
    pub angle: f32,
    pub roundness: f32,
}

/// Base tip geometry only; randomized scatter and shape jitter are not sampled.
#[derive(Clone, Copy, Debug)]
pub struct CompositeBrushPose {
    pub primary: BrushPose,
    pub secondary: Option<BrushPose>,
    pub primary_image: bool,
    pub secondary_image: bool,
    pub secondary_overflow: bool,
}

#[derive(Clone, Copy)]
pub(crate) struct TipGeometry {
    sine: f64,
    cosine: f64,
    roundness: f32,
}

impl TipGeometry {
    pub(crate) fn raster_axes(self) -> ([f32; 2], f32) {
        ([self.cosine as f32, self.sine as f32], self.roundness)
    }
    pub(crate) fn texture_dab(
        self,
        texture: &crate::brush_texture::CompiledTexture,
        point: InputPoint,
    ) -> crate::brush_texture::TextureDab<'_> {
        texture.dab(point.x, point.y, point.pressure, self.sine, self.cosine)
    }
    pub(crate) fn wet_geometry(self, point: InputPoint, radius: f64) -> crate::WetDabGeometry {
        crate::WetDabGeometry {
            x: point.x,
            y: point.y,
            diameter: (radius * 2.) as f32,
            angle: self.sine.atan2(self.cosine).to_degrees() as f32,
            roundness: self.roundness,
        }
    }
    pub(crate) fn normalized(self, dx: f64, dy: f64, radius: f64) -> (f64, f64) {
        (
            (dx * self.cosine + dy * self.sine) / (2. * radius) + 0.5,
            (-dx * self.sine + dy * self.cosine) / (2. * radius * f64::from(self.roundness)) + 0.5,
        )
    }
}

/// Geometry and minification compiled once for one pressure-sized image dab.
pub(crate) struct MaskDab<'a> {
    mask: &'a BrushMask,
    sine: f64,
    cosine: f64,
    rx: f64,
    ry: f64,
    inv_rx2: f64,
    inv_ry2: f64,
    inner_x: f64,
    inner_y: f64,
    lod: (usize, usize, f32),
}
impl MaskDab<'_> {
    pub(crate) fn image_owner(&self) -> &Arc<[u8]> {
        self.mask.shared_bytes()
    }
    pub(crate) fn raster_image(&self) -> Option<([f32; 2], [u32; 2], &[u8])> {
        // Preserve trilinear minification on the reference path.
        if self.lod.0 != 0 || self.lod.2 != 0. {
            return None;
        }
        let (w, h) = self.mask.dimensions();
        Some((
            [self.rx as f32, self.ry as f32],
            [w, h],
            self.mask.coverage(),
        ))
    }
    #[inline]
    pub(crate) fn coverage(&self, dx: f64, dy: f64) -> f32 {
        let (x, y) = if self.sine == 0. && self.cosine == 1. {
            (dx, dy)
        } else {
            (
                dx * self.cosine + dy * self.sine,
                -dx * self.sine + dy * self.cosine,
            )
        };
        if x.abs() >= self.rx + 0.5 || y.abs() >= self.ry + 0.5 {
            return 0.;
        }
        if x.abs() < self.inner_x && y.abs() < self.inner_y {
            return self.mask.sample(
                x * self.inv_rx2 + 0.5,
                y * self.inv_ry2 + 0.5,
                self.lod,
            );
        }
        let edge_x = if x.abs() < self.inner_x {
            1.
        } else {
            (self.rx + 0.5 - x.abs()).clamp(0., 1.).min(self.rx * 2.)
        };
        let edge_y = if y.abs() < self.inner_y {
            1.
        } else {
            (self.ry + 0.5 - y.abs()).clamp(0., 1.).min(self.ry * 2.)
        };
        let edge = edge_x * edge_y;
        if edge == 0. {
            return 0.;
        }
        self.mask
            .sample(x * self.inv_rx2 + 0.5, y * self.inv_ry2 + 0.5, self.lod)
            * edge as f32
    }
}

impl BrushProgram {
    pub fn cursor_pose(
        &self,
        radius: f32,
        point: InputPoint,
        pressure_known: bool,
        direction: Option<(f64, f64)>,
    ) -> Result<BrushPose> {
        if !radius.is_finite() || !(0.5..=crate::MAX_BRUSH_RADIUS).contains(&radius) {
            return Err(Error::InvalidArgument("pose radius"));
        }
        point.validate()?;
        let direction = match direction {
            Some((x, y)) if x.is_finite() && y.is_finite() && x.hypot(y) > 1e-9 => Some(y.atan2(x)),
            Some(_) => return Err(Error::InvalidArgument("pose direction")),
            None => None,
        };
        let geometry = self.geometry(point, direction);
        Ok(BrushPose {
            radius: radius
                * if pressure_known && self.tip.pressure_size {
                    self.size_pressure(point.pressure)
                } else {
                    1.
                },
            angle: geometry.sine.atan2(geometry.cosine).to_degrees() as f32,
            roundness: geometry.roundness,
        })
    }
    pub fn cursor_poses(
        &self,
        radius: f32,
        point: InputPoint,
        pressure_known: bool,
        direction: Option<(f64, f64)>,
    ) -> Result<CompositeBrushPose> {
        let primary = self.cursor_pose(radius, point, pressure_known, direction)?;
        let secondary = self
            .dual
            .as_ref()
            .map(|dual| dual.cursor_pose(radius, primary.radius, point, pressure_known, direction))
            .transpose()?;
        Ok(CompositeBrushPose {
            primary,
            secondary,
            primary_image: self.has_mask(),
            secondary_image: self.dual.as_ref().is_some_and(|dual| dual.has_mask()),
            secondary_overflow: self
                .dual
                .as_ref()
                .is_some_and(|dual| dual.color.enabled() && dual.color.overflow()),
        })
    }
    pub fn wet_settings(&self) -> crate::WetSettings {
        self.wet
    }
    pub fn compile(definition: BrushDefinition) -> Result<Self> {
        Self::compile_inner(definition, false)
    }
    pub(crate) fn compile_wet_pair(definition: BrushDefinition) -> Result<Self> {
        Self::compile_inner(definition, true)
    }
    fn compile_inner(definition: BrushDefinition, wet_pair: bool) -> Result<Self> {
        definition.brush.validate()?;
        definition.tip.validate()?;
        definition.outline.validate()?;
        if definition.write_blend == crate::BlendMode::PassThrough
            || (definition.write_blend != crate::BlendMode::Normal
                && definition.brush.mode != crate::BrushMode::Paint)
        {
            return Err(Error::InvalidArgument("brush write blend mode"));
        }
        let (sine, cosine) = f64::from(definition.tip.angle).to_radians().sin_cos();
        let mut dual = definition.dual.compile(
            definition.brush.radius,
            definition.tip.pressure_size,
            &definition.dynamics.size,
        )?;
        if matches!(definition.brush.mode, crate::BrushMode::Smudge { .. }) {
            if let Some(secondary) = dual.as_mut() {
                secondary.pair_sampling_with_primary();
            }
        }
        // Dual color is meaningful for painting and finger-painting smudge.
        // Other tools retain grayscale secondary coverage but ignore colors.
        let preserve_dual_color = match definition.brush.mode {
            crate::BrushMode::Paint => true,
            crate::BrushMode::Smudge {
                finger_painting: true,
                ..
            } => !definition.wet.enabled() && dual.as_ref().is_some_and(|d| d.step().is_none()),
            _ => false,
        };
        if !preserve_dual_color {
            if let Some(d) = dual.as_mut() {
                d.color = Default::default();
            }
        }
        if dual.as_ref().is_some_and(|d| {
            d.color.enabled()
                && d.color.model() == crate::DualColorModel::InterleavedStamp
                && (d.step().is_some() || definition.wet.enabled())
        }) {
            return Err(Error::InvalidArgument(
                "interleaved dual color requires paired paint dabs without wet mixing",
            ));
        }
        if definition.wet.enabled()
            && (definition.brush.mode == crate::BrushMode::Erase
                || (!wet_pair
                    && !definition.wet.dual_color()
                    && dual.as_ref().is_some_and(|d| d.color.enabled())))
        {
            return Err(Error::InvalidArgument(
                "wet preset requires paint/smudge and declared dual-color policy",
            ));
        }
        Ok(Self {
            outline_work: false,
            wet: definition.wet,
            taper: definition.taper,
            airbrush: definition.airbrush,
            smoothing: definition.smoothing,
            write_blend: definition.write_blend,
            tip: definition.tip,
            sine,
            cosine,
            mask: definition.mask,
            size_response: definition.dynamics.size.compile(),
            flow_response: definition.dynamics.flow.compile(),
            opacity_response: definition.dynamics.opacity.compile(),
            pressure_opacity: definition.dynamics.pressure_opacity,
            tip_dynamics: definition.dynamics.tip,
            scatter: definition.dynamics.scatter,
            shape_jitter: definition.dynamics.shape_jitter,
            transfer_jitter: definition.dynamics.transfer_jitter,
            color: definition.dynamics.color,
            texture: definition.texture.compile(),
            dual,
            speed: definition.dynamics.speed.compile(),
            tangent: definition.dynamics.tangent.compile(),
            distance: definition.dynamics.distance.compile(),
            tilt: definition.dynamics.tilt.compile(),
            rotation: definition.dynamics.rotation.compile(),
            direction: definition.dynamics.direction.compile(),
            fade: definition.dynamics.fade.compile(),
            matrix: definition.dynamics.matrix,
        })
    }

    #[inline]
    pub(crate) fn size_pressure(&self, pressure: f32) -> f32 {
        self.size_response
            .as_ref()
            .map_or(pressure, |curve| curve.response(pressure))
    }
    #[inline]
    pub(crate) fn flow_pressure(&self, pressure: f32) -> f32 {
        self.flow_response
            .as_ref()
            .map_or(pressure, |curve| curve.response(pressure))
    }
    // Specialize the stroke-local program only. A pressure-capable pen can
    // start at 100% and lose pressure later, so it must retain the ledger.
    pub(crate) fn specialize_full_pressure_mouse(&mut self) {
        if self.opacity_pressure(1.) == Some(1.)
            && self.speed.is_none() && self.fade.is_none() && self.distance.is_none()
            && self.tilt.is_none() && self.direction.is_none() && self.rotation.is_none()
            && self.tangent.is_none() && !self.transfer_jitter.active()
            && !self.color.active() && self.dual.is_none()
        {
            self.pressure_opacity = false;
        }
    }
    pub(crate) fn opacity_pressure(&self, pressure: f32) -> Option<f32> {
        self.pressure_opacity.then(|| {
            self.opacity_response
                .as_ref()
                .map_or(pressure, |curve| curve.response(pressure))
        })
    }
    #[allow(clippy::too_many_arguments)]
    pub(crate) fn factor_all(
        &self,
        speed: f32,
        tangent: f32,
        distance: f32,
        tilt: f32,
        rotation: f32,
        direction: f32,
        fade_index: u32,
    ) -> (f32, f32, f32) {
        let factors = [
            self.speed.as_ref().map_or([None; 3], |compiled| {
                let (size, flow, opacity) = compiled.factors_optional(speed);
                [size, flow, opacity]
            }),
            self.tangent.as_ref().map_or([None; 3], |compiled| {
                let (size, flow, opacity) = compiled.factors_optional(tangent);
                [size, flow, opacity]
            }),
            self.distance.as_ref().map_or([None; 3], |compiled| {
                let (size, flow, opacity) = compiled.factors_optional(distance);
                [size, flow, opacity]
            }),
            self.tilt.as_ref().map_or([None; 3], |compiled| {
                let (size, flow, opacity) = compiled.factors_optional(tilt);
                [size, flow, opacity]
            }),
            self.rotation.as_ref().map_or([None; 3], |compiled| {
                let (size, flow, opacity) = compiled.factors_optional(rotation);
                [size, flow, opacity]
            }),
            self.direction.as_ref().map_or([None; 3], |compiled| {
                let (size, flow, opacity) = compiled.factors_optional(direction);
                [size, flow, opacity]
            }),
        ];
        let active = [
            self.speed.is_some(),
            self.tangent.is_some(),
            self.distance.is_some(),
            self.tilt.is_some(),
            self.rotation.is_some(),
            self.direction.is_some(),
        ];
        let inputs = [
            self.speed
                .as_ref()
                .map_or(0., |compiled| compiled.normalized(speed)),
            self.tangent
                .as_ref()
                .map_or(0., |compiled| compiled.normalized(tangent)),
            self.distance
                .as_ref()
                .map_or(0., |compiled| compiled.normalized(distance)),
            self.tilt
                .as_ref()
                .map_or(0., |compiled| compiled.normalized(tilt)),
            self.rotation
                .as_ref()
                .map_or(0., |compiled| compiled.normalized(rotation)),
            self.direction
                .as_ref()
                .map_or(0., |compiled| compiled.normalized(direction)),
        ];
        let pick = |source: DynamicsSource, channel: usize| match source {
            DynamicsSource::All => factors
                .iter()
                .map(|factor| factor[channel].unwrap_or(1.))
                .product(),
            DynamicsSource::Speed if active[0] => factors[0][channel].unwrap_or(inputs[0]),
            DynamicsSource::Tangent if active[1] => factors[1][channel].unwrap_or(inputs[1]),
            DynamicsSource::Distance if active[2] => factors[2][channel].unwrap_or(inputs[2]),
            DynamicsSource::Tilt if active[3] => factors[3][channel].unwrap_or(inputs[3]),
            DynamicsSource::Rotation if active[4] => factors[4][channel].unwrap_or(inputs[4]),
            DynamicsSource::Direction if active[5] => factors[5][channel].unwrap_or(inputs[5]),
            _ => 1.,
        };
        let fade = self
            .fade
            .as_ref()
            .map_or((1., 1., 1.), |compiled| compiled.factors(fade_index));
        (
            pick(self.matrix.size(), 0) * fade.0,
            pick(self.matrix.flow(), 1) * fade.1,
            pick(self.matrix.opacity(), 2) * fade.2,
        )
    }
    pub(crate) fn direction_unit(direction: Option<f64>) -> f32 {
        direction.map_or(0., |angle| {
            (angle.rem_euclid(std::f64::consts::TAU) / std::f64::consts::TAU) as f32
        })
    }
    #[inline]
    /// Base tip coverage; the document executor binds dual/texture dab operators.
    pub fn coverage(&self, dx: f64, dy: f64, radius: f64) -> f32 {
        if self.has_mask() {
            self.mask_dab(radius).map_or(0., |dab| dab.coverage(dx, dy))
        } else {
            self.procedural_coverage(dx, dy, radius)
        }
    }
    pub(crate) fn has_texture(&self) -> bool {
        self.texture.is_some()
    }
    pub(crate) fn texture_dab(
        &self,
        point: InputPoint,
        geometry: TipGeometry,
    ) -> Option<crate::brush_texture::TextureDab<'_>> {
        self.texture
            .as_ref()
            .map(|t| geometry.texture_dab(t, point))
    }
    pub fn has_mask(&self) -> bool {
        self.mask.is_some()
    }
    pub(crate) fn spacing_scale(&self) -> f64 {
        self.mask
            .as_ref()
            .map_or(1., |mask| mask.spacing_scale(self.tip.roundness))
    }
    pub(crate) fn step(&self, brush: Brush) -> f64 {
        if matches!(brush.mode, crate::BrushMode::Smudge { .. }) {
            // Replaying a 5000 px footprint every two pixels stalls the
            // carrier. Keep wet, dual and composite pickup more closely
            // spaced than dry transport, respecting tighter user spacing.
            if brush.radius >= 64. {
                let dense = self.wet.enabled()
                    || self.dual.is_some()
                    || matches!(
                        brush.mode,
                        crate::BrushMode::Smudge {
                            all_layers: true,
                            ..
                        }
                    );
                let fraction = if dense { 0.08 } else { 0.14 };
                return brush
                    .step()
                    .min(f64::from(brush.radius * self.tip.roundness * fraction))
                    .max(0.25);
            }
            // Transport a continuous field rather than inherit the preset's stamp spacing.
            // Bound both tiny-tip sampling and large-tip work; paging still limits each input.
            (f64::from(brush.radius * self.tip.roundness) * self.spacing_scale() / 10.)
                .clamp(0.25, 2.)
        } else {
            brush.step() * self.spacing_scale()
        }
    }
    fn base_geometry(&self) -> TipGeometry {
        TipGeometry {
            sine: self.sine,
            cosine: self.cosine,
            roundness: self.tip.roundness,
        }
    }
    pub(crate) fn geometry(&self, point: InputPoint, direction: Option<f64>) -> TipGeometry {
        if self.tip_dynamics == TipDynamics::default() {
            return self.base_geometry();
        }
        let tilt = point.capabilities & 2 != 0;
        let tilt_length = f64::from(point.tilt_x).hypot(f64::from(point.tilt_y));
        let angle = match self.tip_dynamics.angle() {
            AngleControl::Fixed => None,
            AngleControl::Direction | AngleControl::InitialDirection => direction,
            AngleControl::PenRotation => {
                (point.capabilities & 4 != 0).then(|| f64::from(point.rotation).to_radians())
            }
            AngleControl::Tilt => (tilt && tilt_length > 1e-9)
                .then(|| f64::from(point.tilt_y).atan2(f64::from(point.tilt_x))),
        };
        let (sine, cosine) = angle.map_or((self.sine, self.cosine), |angle| {
            (angle + f64::from(self.tip.angle).to_radians()).sin_cos()
        });
        let roundness = if tilt && self.tip_dynamics.tilt_roundness() {
            (self.tip.roundness
                * (tilt_length.min(90.).to_radians().cos() as f32)
                    .max(self.tip_dynamics.minimum_roundness()))
            .max(0.01)
        } else {
            self.tip.roundness
        };
        TipGeometry {
            sine,
            cosine,
            roundness,
        }
    }
    pub(crate) fn dab_geometry(
        &self,
        point: InputPoint,
        direction: Option<f64>,
        sample: crate::brush_shape_jitter::ShapeSample,
    ) -> TipGeometry {
        let mut geometry = self.geometry(point, direction);
        if sample.angle != 0. {
            let (s, c) = sample.angle.sin_cos();
            let sine = geometry.sine * c + geometry.cosine * s;
            geometry.cosine = geometry.cosine * c - geometry.sine * s;
            geometry.sine = sine;
        }
        if sample.roundness != 1. {
            geometry.roundness = (geometry.roundness * sample.roundness).max(0.01);
        }
        geometry
    }
    fn mask_dab(&self, radius: f64) -> Option<MaskDab<'_>> {
        self.mask_dab_with_geometry(radius, self.base_geometry())
    }
    fn procedural_coverage(&self, dx: f64, dy: f64, radius: f64) -> f32 {
        self.procedural_coverage_with_geometry(dx, dy, radius, self.base_geometry())
    }
    pub(crate) fn round_profile(&self, radius: f64, geometry: TipGeometry) -> Option<(f64, f64)> {
        (geometry.roundness == 1.).then(|| self.procedural_shape(radius))
    }

    pub(crate) fn procedural_shape(&self, radius: f64) -> (f64, f64) {
        const SHAPE: [(f64, f64); 11] = [
            (0.00, 0.664),
            (0.14, 0.58),
            (0.28, 0.50),
            (0.40, 0.44),
            (0.52, 0.36),
            (0.63, 0.29),
            (0.70, 0.24),
            (0.78, 0.19),
            (0.84, 0.15),
            (0.89, 0.11),
            (1.00, 0.0),
        ];
        let h = f64::from(self.tip.hardness.clamp(0., 1.)) * 10.;
        let i = h.floor().min(9.) as usize;
        let t = h - i as f64;
        (
            (SHAPE[i].0 + (SHAPE[i + 1].0 - SHAPE[i].0) * t) * radius,
            (SHAPE[i].1 + (SHAPE[i + 1].1 - SHAPE[i].1) * t) * radius,
        )
    }
    pub(crate) fn extent(&self, radius: f64, geometry: TipGeometry) -> (f64, f64) {
        if let Some(mask) = &self.mask {
            let (w, h) = mask.dimensions();
            let scale = radius / f64::from(w.max(h));
            let (x, y) = (
                f64::from(w) * scale,
                f64::from(h) * scale * f64::from(geometry.roundness),
            );
            (
                geometry.cosine.abs() * x + geometry.sine.abs() * y,
                geometry.sine.abs() * x + geometry.cosine.abs() * y,
            )
        } else {
            let (core, shoulder) = self.procedural_shape(radius);
            // Falloff starts at the solid core. Keep the legacy envelope for
            // additive tip textures that can amplify faint tails.
            let reach = if self.texture.as_ref().is_some_and(|t| !t.document_space()) {
                radius + 2.6 * shoulder
            } else {
                (core + 2.6 * shoulder).max(radius)
            };
            let y = reach * f64::from(geometry.roundness);
            (
                geometry.cosine.abs() * reach + geometry.sine.abs() * y,
                geometry.sine.abs() * reach + geometry.cosine.abs() * y,
            )
        }
    }
    pub(crate) fn mask_dab_with_geometry(
        &self,
        radius: f64,
        geometry: TipGeometry,
    ) -> Option<MaskDab<'_>> {
        if radius <= 0. {
            return None;
        }
        let mask = self.mask.as_ref().expect("image path");
        let (w, h) = mask.dimensions();
        let scale = radius / f64::from(w.max(h));
        let (rx, ry) = (
            f64::from(w) * scale,
            f64::from(h) * scale * f64::from(geometry.roundness),
        );
        Some(MaskDab {
            mask,
            sine: geometry.sine,
            cosine: geometry.cosine,
            rx,
            ry,
            inv_rx2: 0.5 / rx,
            inv_ry2: 0.5 / ry,
            inner_x: (rx - 0.5).max(0.),
            inner_y: (ry - 0.5).max(0.),
            lod: mask.lod(radius * 2. * f64::from(geometry.roundness)),
        })
    }
    #[inline]
    pub(crate) fn procedural_coverage_with_geometry(
        &self,
        dx: f64,
        dy: f64,
        radius: f64,
        geometry: TipGeometry,
    ) -> f32 {
        if radius <= 0. {
            return 0.;
        }
        // Use the PhotoCraft/Photoshop round-tip falloff: hardness controls a
        // solid core and a Gaussian shoulder which is allowed to extend past
        // the nominal radius. The extent calculation and coverage share this
        // curve, so soft large brushes do not get clipped at the edge.
        let (distance, gradient) = if geometry.roundness == 1. {
            (dx.hypot(dy), 1.)
        } else {
            let u = dx * geometry.cosine + dy * geometry.sine;
            let v = -dx * geometry.sine + dy * geometry.cosine;
            let aspect = f64::from(geometry.roundness);
            let distance = u.hypot(v / aspect);
            let gradient = if distance > 1e-12 {
                u.hypot(v / (aspect * aspect)) / distance
            } else {
                1.
            };
            (distance, gradient)
        };
        let (core, width) = self.procedural_shape(radius);
        if distance <= core {
            return 1.;
        }
        let u = (distance - core) / width.max(0.25);
        let mut g = (1. - (u * u) / 64.).clamp(0., 1.);
        for _ in 0..6 {
            g *= g;
        }
        (g * gradient).clamp(0., 1.) as f32
    }
}

#[cfg(test)]
include!("tests/brush_program_standalone.rs");
