use crate::{Error, Result};

/// Linear premultiplied components. Construction preserves 0 <= RGB <= alpha <= 1.
/// HDR/unbounded scene color will need a separate validated color policy.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
#[repr(transparent)]
pub struct Pixel([f32; 4]);

impl Pixel {
    pub const TRANSPARENT: Self = Self([0.0; 4]);
    pub const WHITE: Self = Self([1.0; 4]);

    pub fn from_straight(rgba: [f32; 4]) -> Result<Self> {
        if rgba
            .iter()
            .any(|v| !v.is_finite() || !(0.0..=1.0).contains(v))
        {
            return Err(Error::InvalidArgument(
                "color must be finite normalized linear RGBA",
            ));
        }
        let a = rgba[3];
        Ok(Self([rgba[0] * a, rgba[1] * a, rgba[2] * a, a]))
    }

    pub(crate) fn from_device(rgba:[f32;4])->Self {
        Self(rgba)
    }
    pub fn components(self) -> [f32; 4] {
        self.0
    }

    pub(crate) fn from_premultiplied(rgba: [f32; 4]) -> Result<Self> {
        if rgba
            .iter()
            .any(|v| !v.is_finite() || !(0.0..=1.0).contains(v))
            || rgba[..3].iter().any(|v| *v > rgba[3])
        {
            return Err(Error::HistoryStorage("invalid premultiplied pixel".into()));
        }
        Ok(Self(rgba))
    }

    pub fn alpha(self) -> f32 {
        self.0[3]
    }
    /// Premultiplied interpolation used at pass-through group boundaries.
    pub fn mix(self, source: Self, amount: f32) -> Self {
        let amount = if amount.is_nan() {
            0.
        } else {
            amount.clamp(0., 1.)
        };
        let alpha = self.0[3] * (1. - amount) + source.0[3] * amount;
        Self([
            (self.0[0] * (1. - amount) + source.0[0] * amount).min(alpha),
            (self.0[1] * (1. - amount) + source.0[1] * amount).min(alpha),
            (self.0[2] * (1. - amount) + source.0[2] * amount).min(alpha),
            alpha,
        ])
    }

    pub fn scaled(self, amount: f32) -> Self {
        let amount = if amount.is_nan() {
            0.
        } else {
            amount.clamp(0.0, 1.0)
        };
        Self(self.0.map(|v| v * amount))
    }

    /// Paint with the original alpha, using normalized coverage.
    pub fn paint_preserving_alpha(self, color: Self, amount: f32) -> Self {
        let amount = if amount.is_nan() {
            0.
        } else {
            amount.clamp(0., 1.)
        };
        let remaining = 1. - color.alpha() * amount;
        Self([
            (self.0[0] * remaining + color.0[0] * amount * self.alpha()).min(self.alpha()),
            (self.0[1] * remaining + color.0[1] * amount * self.alpha()).min(self.alpha()),
            (self.0[2] * remaining + color.0[2] * amount * self.alpha()).min(self.alpha()),
            self.alpha(),
        ])
    }
    pub(crate) fn paint_blended_preserving_alpha(
        self,
        color: Self,
        amount: f32,
        mode: crate::BlendMode,
        position: (u32, u32),
        seed: u64,
    ) -> Result<Self> {
        if self.alpha() == 0. {
            return Ok(self);
        }
        let rgba = self.components();
        let target =
            Self::from_straight([rgba[0] / rgba[3], rgba[1] / rgba[3], rgba[2] / rgba[3], 1.])?;
        let mixed = crate::blend_pixel(
            color.scaled(amount),
            target,
            mode,
            position.0,
            position.1,
            seed,
        );
        let result = mixed.components();
        Self::from_straight([
            result[0] / result[3],
            result[1] / result[3],
            result[2] / result[3],
            self.alpha(),
        ])
    }
    /// Porter-Duff source-over in linear space. No gamma-encoded compositing.
    pub fn over(self, destination: Self) -> Self {
        let remaining = 1.0 - self.alpha();
        Self(std::array::from_fn(|i| {
            (self.0[i] + destination.0[i] * remaining).min(1.0)
        }))
    }
}

#[cfg(test)]
#[path = "tests/pixel_tests.rs"]
mod tests;
