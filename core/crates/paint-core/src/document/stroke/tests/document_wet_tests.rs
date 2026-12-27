use super::*;
#[test]
fn filtered_stationary_wet_pressure_dabs_share_one_input_budget() {
    let mut doc = Document::new(192, 128).unwrap();
    let definition = BrushDefinition {
        brush: Brush {
            radius: 256.,
            opacity: 0.4,
            ..Default::default()
        },
        tip: crate::BrushTip {
            pressure_size: true,
            pressure_flow: false,
            ..Default::default()
        },
        smoothing: crate::BrushSmoothing::new(true, 0., 8., 0., 0.).unwrap(),
        ..Default::default()
    };
    let carrier = WetCarrier::new(
        crate::WetMix::new(0., 0., 0., 1., 1., 0.).unwrap(),
        512.,
        definition.brush.color,
    )
    .unwrap();
    doc.begin_wet_brush_stroke(definition, InputPoint::new(96., 64., 0.2), &carrier, false)
        .unwrap();
    let mut point = InputPoint::new(96., 64., 1.);
    point.timestamp_ns = 24_000_000;
    assert!(matches!(doc.stroke_to(point), Err(Error::ResourceLimit(_))));
    assert!(!doc.stroke_active());
    assert_eq!(doc.history_depth(), (0, 0));
    assert_eq!(carrier.revision(), 0);
    for y in 0..128 {
        for x in 0..192 {
            assert_eq!(doc.pixel(x, y), Pixel::TRANSPARENT);
        }
    }
}
#[test]
fn scratch_failure_rolls_back_prior_wet_dabs_and_does_not_adopt_carrier() {
    for colored in [false, true] {
        let mut doc = Document::with_options(
            256,
            64,
            DocumentOptions {
                max_resident_tiles: 1,
                ..Default::default()
            },
        )
        .unwrap();
        let mut definition = BrushDefinition {
            brush: Brush {
                radius: 4.,
                spacing: 0.5,
                ..Default::default()
            },
            tip: crate::BrushTip {
                pressure_size: false,
                pressure_flow: false,
                ..Default::default()
            },
            ..Default::default()
        };
        let carrier = WetCarrier::new(
            crate::WetMix::new(0., 0., 0., 1., 1., 0.).unwrap(),
            8.,
            definition.brush.color,
        )
        .unwrap();
        if colored {
            definition.dynamics.color =
                crate::ColorDynamics::new(true, 0.4, 0.6, 0.2, 0.2, true, u64::MAX).unwrap();
        }
        doc.begin_wet_brush_stroke(definition, InputPoint::new(16., 32., 1.), &carrier, false)
            .unwrap();
        assert_ne!(doc.pixel(16, 32), Pixel::TRANSPARENT);
        crate::page_pool::fail_writes_for_test(true);
        let result = doc.stroke_to(InputPoint::new(192., 32., 1.));
        crate::page_pool::fail_writes_for_test(false);
        assert!(result.is_err());
        assert!(!doc.stroke_active());
        assert_eq!(doc.history_depth(), (0, 0));
        assert_eq!(carrier.revision(), 0);
        for y in 0..64 {
            for x in 0..256 {
                assert_eq!(doc.try_pixel(x, y).unwrap(), Pixel::TRANSPARENT);
            }
        }
    }
}
