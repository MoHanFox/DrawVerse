use super::*;
use crate::{
    abr_conversion::ConvertedPreset,
    ps_descriptor::{Class, Descriptor},
};
use paint_core::{
    BrushDynamics, BrushSettings, DualBrush, DualMode, DynamicsSource, DynamicsSourceMatrix,
    FadeDynamics, PressureControl, PressureCurve, SecondaryTip, TiltDynamics,
};

fn preset(version: u32) -> ConvertedPreset<'static> {
    let control =
        PressureControl::new(PressureCurve::new(vec![(0., 0.), (1., 1.)]).unwrap(), 0.)
            .unwrap();
    let mut settings = BrushSettings {
        dynamics: BrushDynamics {
            tilt: TiltDynamics::new(
                true,
                control.clone(),
                PressureControl::default(),
                PressureControl::default(),
            ),
            matrix: DynamicsSourceMatrix::new(
                DynamicsSource::Tilt,
                DynamicsSource::All,
                DynamicsSource::All,
            ),
            ..Default::default()
        },
        ..Default::default()
    };
    if version >= 10 {
        settings.dynamics.fade = FadeDynamics::new(
            true,
            4,
            control,
            PressureControl::default(),
            PressureControl::default(),
        )
        .unwrap();
    }
    if version >= 11 {
        settings.dual = DualBrush::new(
            true,
            DualMode::Multiply,
            SecondaryTip::new(
                4.,
                paint_core::BrushTip::default(),
                None,
                BrushDynamics::default(),
            )
            .unwrap()
            .with_spacing(0.25)
            .unwrap(),
        );
    }
    ConvertedPreset {
        converter_version: version,
        name: "device",
        settings,
        source: Box::leak(Box::new(Descriptor {
            class: Class {
                name: String::new(),
                id: b"brushPreset".to_vec(),
            },
            entries: Vec::new(),
        })),
        issues: Vec::new(),
    }
}

#[test]
fn converter_nine_source_baseline_keeps_device_matrix() {
    let info =
        SourceArchive::capture_info("a".repeat(64), (6, Some(1)), 0, &preset(9), None).unwrap();
    assert!(info.baseline.tilt_dynamics.is_some());
    assert!(info.baseline.source_matrix.is_some());
    info.validate().unwrap();
    assert!(
        SourceArchive::capture_info("a".repeat(64), (6, Some(1)), 0, &preset(8), None,)
            .is_err()
    );
}
#[test]
fn converter_ten_source_baseline_keeps_fade_dynamics() {
    let info = SourceArchive::capture_info("b".repeat(64), (6, Some(1)), 0, &preset(10), None)
        .unwrap();
    assert!(info.baseline.fade_dynamics.is_some());
    info.validate().unwrap();
    let mut fade_only = preset(10);
    fade_only.settings.dynamics.tilt = Default::default();
    fade_only.settings.dynamics.matrix = Default::default();
    let fade_only_info =
        SourceArchive::capture_info("c".repeat(64), (6, Some(1)), 0, &fade_only, None).unwrap();
    fade_only_info.validate().unwrap();
    let mut downgraded = preset(10);
    downgraded.converter_version = 9;
    assert!(
        SourceArchive::capture_info("b".repeat(64), (6, Some(1)), 0, &downgraded, None,)
            .is_err()
    );
}
#[test]
fn converter_eleven_source_baseline_keeps_dual_brush() {
    let info = SourceArchive::capture_info("d".repeat(64), (6, Some(1)), 0, &preset(11), None)
        .unwrap();
    assert!(info.dual_brush.is_some());
    assert_eq!(info.version, 3);
    info.validate().unwrap();
    let mut masked = preset(11);
    let mask = paint_core::BrushMask::new(2, 2, vec![255; 4])
        .unwrap()
        .with_resource_id("e".repeat(64))
        .unwrap();
    let secondary = masked
        .settings
        .dual
        .secondary()
        .clone()
        .with_mask(Arc::new(mask))
        .unwrap();
    masked.settings.dual = masked.settings.dual.clone().with_secondary(secondary);
    let masked_info =
        SourceArchive::capture_info("f".repeat(64), (6, Some(1)), 0, &masked, None).unwrap();
    assert!(masked_info
        .dual_brush
        .as_ref()
        .and_then(|dual| dual.resource_id())
        .is_some());
    masked_info.validate().unwrap();
}
