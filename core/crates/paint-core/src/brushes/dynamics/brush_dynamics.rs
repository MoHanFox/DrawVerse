use crate::{Error, Result};
use std::sync::{Arc, OnceLock};

/// Immutable, bounded pressure response. X is input pressure; Y is output ratio.
#[derive(Clone, Debug, PartialEq)]
pub struct PressureCurve {
    points: Arc<[(f32, f32)]>,
    smooth: bool,
    node_modes: Option<Arc<[bool]>>,
}
impl Default for PressureCurve {
    fn default() -> Self {
        static LINEAR: OnceLock<Arc<[(f32, f32)]>> = OnceLock::new();
        Self {
            points: LINEAR
                .get_or_init(|| Arc::from([(0., 0.), (1., 1.)]))
                .clone(),
            smooth: false,
            node_modes: None,
        }
    }
}
impl PressureCurve {
    pub fn new(points: Vec<(f32, f32)>) -> Result<Self> {
        if !(2..=17).contains(&points.len())
            || points.first().map(|p| p.0) != Some(0.)
            || points.last().map(|p| p.0) != Some(1.)
        {
            return Err(Error::InvalidArgument("pressure curve count/endpoints"));
        }
        if points.iter().any(|(x, y)| {
            !x.is_finite() || !y.is_finite() || !(0. ..=1.).contains(x) || !(0. ..=1.).contains(y)
        }) || points.windows(2).any(|p| p[0].0 >= p[1].0)
        {
            return Err(Error::InvalidArgument("pressure curve range/order"));
        }
        Ok(Self {
            points: points.into(),
            smooth: false,
            node_modes: None,
        })
    }
    /// Shape-preserving C1 cubic interpolation; legacy `new` remains piecewise linear.
    pub fn new_smooth(points: Vec<(f32, f32)>) -> Result<Self> {
        let mut curve = Self::new(points)?;
        curve.smooth = true;
        Ok(curve)
    }
    pub fn is_smooth(&self) -> bool {
        self.smooth
    }
    /// True nodes use PCHIP tangents, false nodes use each adjacent segment's secant.
    pub fn with_node_modes(mut self, modes: Vec<bool>) -> Result<Self> {
        if modes.len() != self.points.len() {
            return Err(Error::InvalidArgument("pressure node mode count"));
        }
        self.smooth = true;
        self.node_modes = Some(modes.into());
        Ok(self)
    }
    pub fn node_modes(&self) -> Option<&[bool]> {
        self.node_modes.as_deref()
    }
    pub fn points(&self) -> &[(f32, f32)] {
        &self.points
    }
    fn is_linear(&self) -> bool {
        self.points.iter().all(|(x, y)| x == y)
    }
}
#[derive(Clone, Debug, Default)]
pub struct PressureControl {
    curve: PressureCurve,
    minimum: f32,
    compiled: Arc<OnceLock<CompiledPressureControl>>,
}
impl PartialEq for PressureControl {
    fn eq(&self, other: &Self) -> bool {
        self.curve == other.curve && self.minimum == other.minimum
    }
}
impl PressureControl {
    pub fn new(curve: PressureCurve, minimum: f32) -> Result<Self> {
        if !minimum.is_finite() || !(0. ..=1.).contains(&minimum) {
            return Err(Error::InvalidArgument("pressure minimum ratio"));
        }
        Ok(Self { curve, minimum, compiled: Default::default() })
    }
    pub fn curve(&self) -> &PressureCurve {
        &self.curve
    }
    pub fn minimum(&self) -> f32 {
        self.minimum
    }
    pub fn is_identity(&self) -> bool {
        self.minimum == 0. && self.curve.is_linear()
    }
    pub fn response(&self, pressure: f32) -> Result<f32> {
        if !pressure.is_finite() || !(0. ..=1.).contains(&pressure) {
            return Err(Error::InvalidArgument("pressure input"));
        }
        Ok(self
            .compile()
            .map_or(pressure, |curve| curve.response(pressure)))
    }
    pub fn samples(&self, count: usize) -> Result<Vec<f32>> {
        if !(2..=1025).contains(&count) {
            return Err(Error::InvalidArgument("pressure sample count"));
        }
        let compiled = self.compile();
        Ok((0..count)
            .map(|i| {
                let p = i as f32 / (count - 1) as f32;
                compiled.as_ref().map_or(p, |c| c.response(p))
            })
            .collect())
    }
    pub(crate) fn compile(&self) -> Option<CompiledPressureControl> {
        if self.is_identity() {
            return None;
        }
        Some(self.compile_dynamic())
    }
    pub(crate) fn compile_dynamic(&self) -> CompiledPressureControl {
        self.compiled.get_or_init(|| self.build_response()).clone()
    }
    fn build_response(&self) -> CompiledPressureControl {
        let points = self.curve.points();
        let h: Vec<_> = points
            .windows(2)
            .map(|p| f64::from(p[1].0) - f64::from(p[0].0))
            .collect();
        let slopes: Vec<_> = points
            .windows(2)
            .zip(&h)
            .map(|(p, h)| (f64::from(p[1].1) - f64::from(p[0].1)) / h)
            .collect();
        let mut tangents = vec![0.; points.len()];
        if self.curve.smooth {
            if points.len() == 2 {
                tangents.fill(slopes[0]);
            } else {
                fn endpoint(h0: f64, h1: f64, d0: f64, d1: f64) -> f64 {
                    let m = ((2. * h0 + h1) * d0 - h0 * d1) / (h0 + h1);
                    if m.signum() != d0.signum() {
                        0.
                    } else if d0.signum() != d1.signum() && m.abs() > 3. * d0.abs() {
                        3. * d0
                    } else {
                        m
                    }
                }
                tangents[0] = endpoint(h[0], h[1], slopes[0], slopes[1]);
                let n = h.len();
                tangents[n] = endpoint(h[n - 1], h[n - 2], slopes[n - 1], slopes[n - 2]);
                for i in 1..n {
                    let (a, b) = (slopes[i - 1], slopes[i]);
                    if a != 0. && b != 0. && a.signum() == b.signum() {
                        let w1 = 2. * h[i] + h[i - 1];
                        let w2 = h[i] + 2. * h[i - 1];
                        tangents[i] = (w1 + w2) / (w1 / a + w2 / b);
                    }
                }
            }
        }
        let segments = points
            .windows(2)
            .enumerate()
            .map(|(i, p)| {
                let (y0, y1) = (f64::from(p[0].1), f64::from(p[1].1));
                let delta = y1 - y0;
                let smooth_at = |index| {
                    self.curve.smooth && self.curve.node_modes().is_none_or(|modes| modes[index])
                };
                let linear = !smooth_at(i) && !smooth_at(i + 1);
                let (b, c, d) = if !linear {
                    let b = if smooth_at(i) {
                        tangents[i] * h[i]
                    } else {
                        delta
                    };
                    let end = if smooth_at(i + 1) {
                        tangents[i + 1] * h[i]
                    } else {
                        delta
                    };
                    (b, 3. * delta - 2. * b - end, b + end - 2. * delta)
                } else {
                    (delta, 0., 0.)
                };
                Segment {
                    x0: f64::from(p[0].0),
                    x1: f64::from(p[1].0),
                    y0,
                    y1,
                    b,
                    c,
                    d,
                    linear,
                    slope: slopes[i],
                }
            })
            .collect::<Vec<_>>()
            .into();
        CompiledPressureControl {
            segments,
            minimum: self.minimum,
        }
    }
}
#[derive(Clone, Debug, Default, PartialEq)]
pub struct BrushDynamics {
    pub size: PressureControl,
    pub flow: PressureControl,
    pub opacity: PressureControl,
    pub pressure_opacity: bool,
    pub tip: TipDynamics,
    pub scatter: crate::ScatterDynamics,
    pub shape_jitter: crate::ShapeJitter,
    pub transfer_jitter: crate::TransferJitter,
    pub color: crate::ColorDynamics,
    pub speed: SpeedDynamics,
    pub tangent: TangentDynamics,
    pub distance: DistanceDynamics,
    pub tilt: TiltDynamics,
    pub rotation: RotationDynamics,
    pub direction: DirectionDynamics,
    pub matrix: DynamicsSourceMatrix,
    pub fade: FadeDynamics,
}
impl BrushDynamics {
    pub fn has_node_modes(&self) -> bool {
        [
            &self.size,
            &self.flow,
            &self.opacity,
            &self.speed.size,
            &self.speed.flow,
            &self.speed.opacity,
            &self.tangent.size,
            &self.tangent.flow,
            &self.tangent.opacity,
            &self.distance.size,
            &self.distance.flow,
            &self.distance.opacity,
            &self.tilt.size,
            &self.tilt.flow,
            &self.tilt.opacity,
            &self.rotation.size,
            &self.rotation.flow,
            &self.rotation.opacity,
            &self.direction.size,
            &self.direction.flow,
            &self.direction.opacity,
            &self.fade.size,
            &self.fade.flow,
            &self.fade.opacity,
        ]
        .iter()
        .any(|c| c.curve().node_modes().is_some())
    }
    pub fn is_identity(&self) -> bool {
        self.size.is_identity()
            && self.flow.is_identity()
            && !self.pressure_opacity
            && self.tip == TipDynamics::default()
            && self.scatter == crate::ScatterDynamics::default()
            && self.shape_jitter == crate::ShapeJitter::default()
            && self.transfer_jitter == crate::TransferJitter::default()
            && self.color == crate::ColorDynamics::default()
            && self.speed.is_default()
            && self.tangent.is_default()
            && self.distance.is_default()
            && self.tilt.is_default()
            && self.rotation.is_default()
            && self.direction.is_default()
            && self.matrix.is_default()
            && self.fade.is_default()
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum DynamicsSource {
    #[default]
    All,
    Speed,
    Tangent,
    Distance,
    Tilt,
    Rotation,
    Direction,
}
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct DynamicsSourceMatrix {
    size: DynamicsSource,
    flow: DynamicsSource,
    opacity: DynamicsSource,
}
impl DynamicsSourceMatrix {
    pub fn new(size: DynamicsSource, flow: DynamicsSource, opacity: DynamicsSource) -> Self {
        Self {
            size,
            flow,
            opacity,
        }
    }
    pub fn size(self) -> DynamicsSource {
        self.size
    }
    pub fn flow(self) -> DynamicsSource {
        self.flow
    }
    pub fn opacity(self) -> DynamicsSource {
        self.opacity
    }
    pub fn is_default(self) -> bool {
        self == Self::default()
    }
}

/// Optional speed-driven size, flow and opacity response. Input is normalized
/// against `max_speed`; identity curves leave that channel unchanged.
#[derive(Clone, Debug, PartialEq)]
pub struct SpeedDynamics {
    enabled: bool,
    max_speed: f32,
    size: PressureControl,
    flow: PressureControl,
    opacity: PressureControl,
}
impl Default for SpeedDynamics {
    fn default() -> Self {
        Self {
            enabled: false,
            max_speed: 2000.,
            size: PressureControl::default(),
            flow: PressureControl::default(),
            opacity: PressureControl::default(),
        }
    }
}
impl SpeedDynamics {
    pub fn new(
        enabled: bool,
        max_speed: f32,
        size: PressureControl,
        flow: PressureControl,
        opacity: PressureControl,
    ) -> Result<Self> {
        if !max_speed.is_finite() || !(1. ..=100_000.).contains(&max_speed) {
            return Err(Error::InvalidArgument("speed maximum"));
        }
        Ok(Self {
            enabled,
            max_speed,
            size,
            flow,
            opacity,
        })
    }
    pub fn enabled(&self) -> bool {
        self.enabled
    }
    pub fn max_speed(&self) -> f32 {
        self.max_speed
    }
    pub fn size(&self) -> &PressureControl {
        &self.size
    }
    pub fn flow(&self) -> &PressureControl {
        &self.flow
    }
    pub fn opacity(&self) -> &PressureControl {
        &self.opacity
    }
    pub fn is_default(&self) -> bool {
        *self == Self::default()
    }
    pub(crate) fn compile(&self) -> Option<CompiledSpeedDynamics> {
        if !self.enabled {
            return None;
        }
        Some(CompiledSpeedDynamics {
            max_speed: self.max_speed,
            size: self.size.compile(),
            flow: self.flow.compile(),
            opacity: self.opacity.compile(),
        })
    }
}

/// Optional tangential-pressure-driven size, flow and opacity response. The
/// signed device range -1..1 is normalized to 0..1 before evaluating curves.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct TangentDynamics {
    enabled: bool,
    size: PressureControl,
    flow: PressureControl,
    opacity: PressureControl,
}
impl TangentDynamics {
    pub fn new(
        enabled: bool,
        size: PressureControl,
        flow: PressureControl,
        opacity: PressureControl,
    ) -> Self {
        Self {
            enabled,
            size,
            flow,
            opacity,
        }
    }
    pub fn enabled(&self) -> bool {
        self.enabled
    }
    pub fn size(&self) -> &PressureControl {
        &self.size
    }
    pub fn flow(&self) -> &PressureControl {
        &self.flow
    }
    pub fn opacity(&self) -> &PressureControl {
        &self.opacity
    }
    pub fn is_default(&self) -> bool {
        *self == Self::default()
    }
    pub(crate) fn compile(&self) -> Option<CompiledTangentDynamics> {
        if !self.enabled {
            return None;
        }
        Some(CompiledTangentDynamics {
            size: self.size.compile(),
            flow: self.flow.compile(),
            opacity: self.opacity.compile(),
        })
    }
}

/// Optional stroke-distance-driven size, flow and opacity response. Distance is
/// normalized against `max_distance`; identity curves leave channels unchanged.
#[derive(Clone, Debug, PartialEq)]
pub struct DistanceDynamics {
    enabled: bool,
    max_distance: f32,
    size: PressureControl,
    flow: PressureControl,
    opacity: PressureControl,
}
impl Default for DistanceDynamics {
    fn default() -> Self {
        Self {
            enabled: false,
            max_distance: 1000.,
            size: PressureControl::default(),
            flow: PressureControl::default(),
            opacity: PressureControl::default(),
        }
    }
}
impl DistanceDynamics {
    pub fn new(
        enabled: bool,
        max_distance: f32,
        size: PressureControl,
        flow: PressureControl,
        opacity: PressureControl,
    ) -> Result<Self> {
        if !max_distance.is_finite() || !(1. ..=100_000.).contains(&max_distance) {
            return Err(Error::InvalidArgument("distance maximum"));
        }
        Ok(Self {
            enabled,
            max_distance,
            size,
            flow,
            opacity,
        })
    }
    pub fn enabled(&self) -> bool {
        self.enabled
    }
    pub fn max_distance(&self) -> f32 {
        self.max_distance
    }
    pub fn size(&self) -> &PressureControl {
        &self.size
    }
    pub fn flow(&self) -> &PressureControl {
        &self.flow
    }
    pub fn opacity(&self) -> &PressureControl {
        &self.opacity
    }
    pub fn is_default(&self) -> bool {
        *self == Self::default()
    }
    pub(crate) fn compile(&self) -> Option<CompiledDistanceDynamics> {
        if !self.enabled {
            return None;
        }
        Some(CompiledDistanceDynamics {
            max_distance: self.max_distance,
            size: self.size.compile(),
            flow: self.flow.compile(),
            opacity: self.opacity.compile(),
        })
    }
}

/// Optional tilt-magnitude-driven size, flow and opacity response. Tilt is
/// normalized 0..1 against 90 degrees; no-tilt devices leave channels at 1.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct TiltDynamics {
    enabled: bool,
    size: PressureControl,
    flow: PressureControl,
    opacity: PressureControl,
}
impl TiltDynamics {
    pub fn new(
        enabled: bool,
        size: PressureControl,
        flow: PressureControl,
        opacity: PressureControl,
    ) -> Self {
        Self {
            enabled,
            size,
            flow,
            opacity,
        }
    }
    pub fn enabled(&self) -> bool {
        self.enabled
    }
    pub fn size(&self) -> &PressureControl {
        &self.size
    }
    pub fn flow(&self) -> &PressureControl {
        &self.flow
    }
    pub fn opacity(&self) -> &PressureControl {
        &self.opacity
    }
    pub fn is_default(&self) -> bool {
        *self == Self::default()
    }
    pub(crate) fn compile(&self) -> Option<CompiledTiltDynamics> {
        if !self.enabled {
            return None;
        }
        Some(CompiledTiltDynamics {
            size: self.size.compile(),
            flow: self.flow.compile(),
            opacity: self.opacity.compile(),
        })
    }
}

/// Optional pen-rotation-driven size, flow and opacity response. Rotation is
/// normalized 0..1 over one full turn; no-rotation devices leave channels at 1.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct RotationDynamics {
    enabled: bool,
    size: PressureControl,
    flow: PressureControl,
    opacity: PressureControl,
}
impl RotationDynamics {
    pub fn new(
        enabled: bool,
        size: PressureControl,
        flow: PressureControl,
        opacity: PressureControl,
    ) -> Self {
        Self {
            enabled,
            size,
            flow,
            opacity,
        }
    }
    pub fn enabled(&self) -> bool {
        self.enabled
    }
    pub fn size(&self) -> &PressureControl {
        &self.size
    }
    pub fn flow(&self) -> &PressureControl {
        &self.flow
    }
    pub fn opacity(&self) -> &PressureControl {
        &self.opacity
    }
    pub fn is_default(&self) -> bool {
        *self == Self::default()
    }
    pub(crate) fn compile(&self) -> Option<CompiledRotationDynamics> {
        if !self.enabled {
            return None;
        }
        Some(CompiledRotationDynamics {
            size: self.size.compile(),
            flow: self.flow.compile(),
            opacity: self.opacity.compile(),
        })
    }
}

/// Optional stroke-direction-driven size, flow and opacity response. Direction
/// is normalized over one full turn; no direction preserves identity factors.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct DirectionDynamics {
    enabled: bool,
    size: PressureControl,
    flow: PressureControl,
    opacity: PressureControl,
}
impl DirectionDynamics {
    pub fn new(
        enabled: bool,
        size: PressureControl,
        flow: PressureControl,
        opacity: PressureControl,
    ) -> Self {
        Self {
            enabled,
            size,
            flow,
            opacity,
        }
    }
    pub fn enabled(&self) -> bool {
        self.enabled
    }
    pub fn size(&self) -> &PressureControl {
        &self.size
    }
    pub fn flow(&self) -> &PressureControl {
        &self.flow
    }
    pub fn opacity(&self) -> &PressureControl {
        &self.opacity
    }
    pub fn is_default(&self) -> bool {
        *self == Self::default()
    }
    pub(crate) fn compile(&self) -> Option<CompiledDirectionDynamics> {
        if !self.enabled {
            return None;
        }
        Some(CompiledDirectionDynamics {
            size: self.size.compile(),
            flow: self.flow.compile(),
            opacity: self.opacity.compile(),
        })
    }
}

/// Optional stamp-count fade response. The input is the fraction of the
/// configured step count already produced in the active stroke.
#[derive(Clone, Debug, PartialEq)]
pub struct FadeDynamics {
    enabled: bool,
    steps: u32,
    size: PressureControl,
    flow: PressureControl,
    opacity: PressureControl,
}
impl Default for FadeDynamics {
    fn default() -> Self {
        Self {
            enabled: false,
            steps: 25,
            size: PressureControl::default(),
            flow: PressureControl::default(),
            opacity: PressureControl::default(),
        }
    }
}
impl FadeDynamics {
    pub fn new(
        enabled: bool,
        steps: u32,
        size: PressureControl,
        flow: PressureControl,
        opacity: PressureControl,
    ) -> Result<Self> {
        if !(1..=10_000).contains(&steps) {
            return Err(Error::InvalidArgument("fade steps"));
        }
        Ok(Self {
            enabled,
            steps,
            size,
            flow,
            opacity,
        })
    }
    pub fn enabled(&self) -> bool {
        self.enabled
    }
    pub fn steps(&self) -> u32 {
        self.steps
    }
    pub fn size(&self) -> &PressureControl {
        &self.size
    }
    pub fn flow(&self) -> &PressureControl {
        &self.flow
    }
    pub fn opacity(&self) -> &PressureControl {
        &self.opacity
    }
    pub fn is_default(&self) -> bool {
        *self == Self::default()
    }
    pub(crate) fn compile(&self) -> Option<CompiledFadeDynamics> {
        if !self.enabled {
            return None;
        }
        Some(CompiledFadeDynamics {
            steps: self.steps,
            size: self.size.compile_dynamic(),
            flow: self.flow.compile_dynamic(),
            opacity: self.opacity.compile_dynamic(),
        })
    }
}
#[derive(Clone, Debug)]
pub(crate) struct CompiledFadeDynamics {
    steps: u32,
    size: CompiledPressureControl,
    flow: CompiledPressureControl,
    opacity: CompiledPressureControl,
}
impl CompiledFadeDynamics {
    pub(crate) fn normalized(&self, index: u32) -> f32 {
        (index as f32 / self.steps as f32).clamp(0., 1.)
    }
    pub(crate) fn factors(&self, index: u32) -> (f32, f32, f32) {
        let input = 1. - self.normalized(index);
        (
            self.size.response(input),
            self.flow.response(input),
            self.opacity.response(input),
        )
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum AngleControl {
    InitialDirection,
    #[default]
    Fixed,
    Direction,
    PenRotation,
    Tilt,
}
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct TipDynamics {
    angle: AngleControl,
    tilt_roundness: bool,
    minimum_roundness: f32,
}
impl Default for TipDynamics {
    fn default() -> Self {
        Self {
            angle: AngleControl::Fixed,
            tilt_roundness: false,
            minimum_roundness: 0.01,
        }
    }
}
impl TipDynamics {
    pub fn new(angle: AngleControl, tilt_roundness: bool, minimum_roundness: f32) -> Result<Self> {
        if !minimum_roundness.is_finite() || !(0.01..=1.).contains(&minimum_roundness) {
            return Err(Error::InvalidArgument("tip minimum roundness"));
        }
        Ok(Self {
            angle,
            tilt_roundness,
            minimum_roundness,
        })
    }
    pub fn angle(self) -> AngleControl {
        self.angle
    }
    pub fn tilt_roundness(self) -> bool {
        self.tilt_roundness
    }
    pub fn minimum_roundness(self) -> f32 {
        self.minimum_roundness
    }
}
#[derive(Clone, Debug)]
struct Segment {
    x0: f64,
    x1: f64,
    y0: f64,
    y1: f64,
    linear: bool,
    slope: f64,
    b: f64,
    c: f64,
    d: f64,
}
#[derive(Clone, Debug)]
pub(crate) struct CompiledPressureControl {
    segments: Arc<[Segment]>,
    minimum: f32,
}
#[derive(Clone, Debug)]
pub(crate) struct CompiledSpeedDynamics {
    max_speed: f32,
    size: Option<CompiledPressureControl>,
    flow: Option<CompiledPressureControl>,
    opacity: Option<CompiledPressureControl>,
}
impl CompiledSpeedDynamics {
    pub(crate) fn normalized(&self, speed: f32) -> f32 {
        if !speed.is_finite() || speed <= 0. {
            0.
        } else {
            (speed / self.max_speed).clamp(0., 1.)
        }
    }
    pub(crate) fn factors_optional(&self, speed: f32) -> (Option<f32>, Option<f32>, Option<f32>) {
        if !speed.is_finite() || speed <= 0. {
            return (None, None, None);
        }
        let input = (speed / self.max_speed).clamp(0., 1.);
        let response =
            |control: &Option<CompiledPressureControl>| control.as_ref().map(|c| c.response(input));
        (
            response(&self.size),
            response(&self.flow),
            response(&self.opacity),
        )
    }
}
#[derive(Clone, Debug)]
pub(crate) struct CompiledTangentDynamics {
    size: Option<CompiledPressureControl>,
    flow: Option<CompiledPressureControl>,
    opacity: Option<CompiledPressureControl>,
}
impl CompiledTangentDynamics {
    pub(crate) fn normalized(&self, tangent: f32) -> f32 {
        if !tangent.is_finite() {
            0.
        } else {
            (tangent.clamp(-1., 1.) + 1.) * 0.5
        }
    }
    pub(crate) fn factors_optional(&self, tangent: f32) -> (Option<f32>, Option<f32>, Option<f32>) {
        if !tangent.is_finite() {
            return (None, None, None);
        }
        let input = (tangent.clamp(-1., 1.) + 1.) * 0.5;
        let response =
            |control: &Option<CompiledPressureControl>| control.as_ref().map(|c| c.response(input));
        (
            response(&self.size),
            response(&self.flow),
            response(&self.opacity),
        )
    }
}
#[derive(Clone, Debug)]
pub(crate) struct CompiledDistanceDynamics {
    max_distance: f32,
    size: Option<CompiledPressureControl>,
    flow: Option<CompiledPressureControl>,
    opacity: Option<CompiledPressureControl>,
}
impl CompiledDistanceDynamics {
    pub(crate) fn normalized(&self, distance: f32) -> f32 {
        if !distance.is_finite() || distance < 0. {
            0.
        } else {
            (distance / self.max_distance).clamp(0., 1.)
        }
    }
    pub(crate) fn factors_optional(
        &self,
        distance: f32,
    ) -> (Option<f32>, Option<f32>, Option<f32>) {
        if !distance.is_finite() || distance < 0. {
            return (None, None, None);
        }
        let input = (distance / self.max_distance).clamp(0., 1.);
        let response =
            |control: &Option<CompiledPressureControl>| control.as_ref().map(|c| c.response(input));
        (
            response(&self.size),
            response(&self.flow),
            response(&self.opacity),
        )
    }
}
#[derive(Clone, Debug)]
pub(crate) struct CompiledTiltDynamics {
    size: Option<CompiledPressureControl>,
    flow: Option<CompiledPressureControl>,
    opacity: Option<CompiledPressureControl>,
}
impl CompiledTiltDynamics {
    pub(crate) fn normalized(&self, tilt: f32) -> f32 {
        if tilt.is_finite() {
            tilt.clamp(0., 1.)
        } else {
            0.
        }
    }
    pub(crate) fn factors_optional(&self, tilt: f32) -> (Option<f32>, Option<f32>, Option<f32>) {
        if !tilt.is_finite() {
            return (None, None, None);
        }
        let input = tilt.clamp(0., 1.);
        let response =
            |control: &Option<CompiledPressureControl>| control.as_ref().map(|c| c.response(input));
        (
            response(&self.size),
            response(&self.flow),
            response(&self.opacity),
        )
    }
}
#[derive(Clone, Debug)]
pub(crate) struct CompiledRotationDynamics {
    size: Option<CompiledPressureControl>,
    flow: Option<CompiledPressureControl>,
    opacity: Option<CompiledPressureControl>,
}
impl CompiledRotationDynamics {
    pub(crate) fn normalized(&self, rotation: f32) -> f32 {
        if rotation.is_finite() {
            rotation.clamp(0., 1.)
        } else {
            0.
        }
    }
    pub(crate) fn factors_optional(
        &self,
        rotation: f32,
    ) -> (Option<f32>, Option<f32>, Option<f32>) {
        if !rotation.is_finite() {
            return (None, None, None);
        }
        let input = rotation.clamp(0., 1.);
        let response =
            |control: &Option<CompiledPressureControl>| control.as_ref().map(|c| c.response(input));
        (
            response(&self.size),
            response(&self.flow),
            response(&self.opacity),
        )
    }
}
#[derive(Clone, Debug)]
pub(crate) struct CompiledDirectionDynamics {
    size: Option<CompiledPressureControl>,
    flow: Option<CompiledPressureControl>,
    opacity: Option<CompiledPressureControl>,
}
impl CompiledDirectionDynamics {
    pub(crate) fn normalized(&self, direction: f32) -> f32 {
        if direction.is_finite() {
            direction.clamp(0., 1.)
        } else {
            0.
        }
    }
    pub(crate) fn factors_optional(
        &self,
        direction: f32,
    ) -> (Option<f32>, Option<f32>, Option<f32>) {
        if !direction.is_finite() {
            return (None, None, None);
        }
        let input = direction.clamp(0., 1.);
        let response =
            |control: &Option<CompiledPressureControl>| control.as_ref().map(|c| c.response(input));
        (
            response(&self.size),
            response(&self.flow),
            response(&self.opacity),
        )
    }
}
impl CompiledPressureControl {
    /// Input has already been validated by the document/stroke boundary.
    pub(crate) fn response(&self, pressure: f32) -> f32 {
        let input = f64::from(pressure);
        let segment = self
            .segments
            .iter()
            .find(|s| input <= s.x1)
            .unwrap_or_else(|| self.segments.last().expect("bounded nonempty curve"));
        let t = ((input - segment.x0) / (segment.x1 - segment.x0)).clamp(0., 1.);
        let output = if segment.linear {
            (segment.y0 + (input - segment.x0) * segment.slope).clamp(0., 1.)
        } else if t == 0. {
            segment.y0
        } else if t == 1. {
            segment.y1
        } else {
            (((segment.d * t + segment.c) * t + segment.b) * t + segment.y0)
                .clamp(segment.y0.min(segment.y1), segment.y0.max(segment.y1))
        } as f32;
        (self.minimum + (1. - self.minimum) * output).clamp(0., 1.)
    }
}
