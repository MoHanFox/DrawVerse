//! Fixed-time path filtering shared by all stroke operators.
use crate::{Error, InputPoint, Result};
const TICK: u64 = 4_000_000;
const MAX_POINTS: u64 = 4096;
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct BrushSmoothing {
    enabled: bool,
    position_ms: f64,
    pressure_ms: f64,
    speed_response: f64,
    stabilizer_px: f64,
}
impl Default for BrushSmoothing {
    fn default() -> Self {
        Self {
            enabled: false,
            position_ms: 12.,
            pressure_ms: 8.,
            speed_response: 0.5,
            stabilizer_px: 0.,
        }
    }
}
impl BrushSmoothing {
    pub fn new(
        enabled: bool,
        position_ms: f64,
        pressure_ms: f64,
        speed_response: f64,
        stabilizer_px: f64,
    ) -> Result<Self> {
        for (value, maximum) in [
            (position_ms, 250.),
            (pressure_ms, 250.),
            (speed_response, 1.),
            (stabilizer_px, 128.),
        ] {
            if !value.is_finite() || !(0. ..=maximum).contains(&value) {
                return Err(Error::InvalidArgument("smoothing parameters"));
            }
        }
        Ok(Self {
            enabled,
            position_ms,
            pressure_ms,
            speed_response,
            stabilizer_px,
        })
    }
    pub fn enabled(self) -> bool {
        self.enabled
    }
    pub fn position_ms(self) -> f64 {
        self.position_ms
    }
    pub fn pressure_ms(self) -> f64 {
        self.pressure_ms
    }
    pub fn speed_response(self) -> f64 {
        self.speed_response
    }
    pub fn stabilizer_px(self) -> f64 {
        self.stabilizer_px
    }
    pub fn is_default(self) -> bool {
        self == Self::default()
    }
    fn active(self) -> bool {
        self.enabled && (self.position_ms > 0. || self.pressure_ms > 0. || self.stabilizer_px > 0.)
    }
}
#[derive(Clone, Debug)]
pub(crate) struct PathFilter {
    settings: BrushSmoothing,
    raw: InputPoint,
    tick_raw: InputPoint,
    filtered: InputPoint,
    emitted: InputPoint,
    next: u64,
}
fn next_tick(time: u64) -> Result<u64> {
    time.checked_add(TICK)
        .ok_or(Error::InvalidArgument("smoothing time overflow"))
}
fn alpha(milliseconds: f64) -> f64 {
    if milliseconds == 0. {
        1.
    } else {
        -(-4. / milliseconds).exp_m1()
    }
}
impl PathFilter {
    pub fn new(settings: BrushSmoothing, first: InputPoint) -> Result<Option<Self>> {
        if !settings.active() {
            return Ok(None);
        }
        Ok(Some(Self {
            settings,
            raw: first,
            tick_raw: first,
            filtered: first,
            emitted: first,
            next: next_tick(first.timestamp_ns)?,
        }))
    }
    fn tick(&mut self, raw: InputPoint) -> InputPoint {
        let speed = (raw.x - self.tick_raw.x).hypot(raw.y - self.tick_raw.y) / 0.004;
        let position =
            alpha(self.settings.position_ms / (1. + self.settings.speed_response * speed / 100.));
        let pressure = alpha(self.settings.pressure_ms);
        let mut point = raw;
        point.x = self.filtered.x + (raw.x - self.filtered.x) * position;
        point.y = self.filtered.y + (raw.y - self.filtered.y) * position;
        point.pressure = (f64::from(self.filtered.pressure)
            + f64::from(raw.pressure - self.filtered.pressure) * pressure)
            .clamp(0., 1.) as f32;
        self.filtered = point;
        let distance = (point.x - self.emitted.x).hypot(point.y - self.emitted.y);
        if self.settings.stabilizer_px > 0. {
            let movement = if distance <= self.settings.stabilizer_px {
                0.
            } else {
                1. - self.settings.stabilizer_px / distance
            };
            point.x = self.emitted.x + (point.x - self.emitted.x) * movement;
            point.y = self.emitted.y + (point.y - self.emitted.y) * movement;
        }
        self.tick_raw = raw;
        self.emitted = point;
        point
    }
    pub fn push(&mut self, point: InputPoint) -> Result<Vec<InputPoint>> {
        point.validate()?;
        if point.timestamp_ns < self.raw.timestamp_ns {
            return Err(Error::InvalidArgument("tablet time must be monotonic"));
        }
        if point.timestamp_ns == self.raw.timestamp_ns {
            self.next = next_tick(point.timestamp_ns)?;
            self.raw = point;
            self.tick_raw = point;
            self.filtered = point;
            self.emitted = point;
            return Ok(vec![point]);
        }
        let count = if point.timestamp_ns < self.next {
            0
        } else {
            (point.timestamp_ns - self.next) / TICK + 1
        };
        if count > MAX_POINTS {
            return Err(Error::ResourceLimit("smoothing input time span"));
        }
        // Check arithmetic before mutating state or producing points.
        let next = self
            .next
            .checked_add(count * TICK)
            .ok_or(Error::InvalidArgument("smoothing time overflow"))?;
        let start = self.raw;
        let mut result = Vec::with_capacity(count as usize);
        for _ in 0..count {
            let t = (self.next - start.timestamp_ns) as f64
                / (point.timestamp_ns - start.timestamp_ns) as f64;
            let mut raw = start.interpolate(point, t);
            raw.timestamp_ns = self.next;
            result.push(self.tick(raw));
            self.next += TICK;
        }
        self.next = next;
        self.raw = point;
        Ok(result)
    }
}

#[cfg(test)]
#[path = "tests/brush_smoothing_tests.rs"]
mod tests;
