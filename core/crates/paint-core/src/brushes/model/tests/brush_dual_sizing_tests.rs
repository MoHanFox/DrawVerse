use super::*;
#[test]
fn composite_cursor_radius_matches_actual_base_dabs() {
    for mode in [DualSizeMode::Independent, DualSizeMode::Relative] {
        for rule in [DualWidthRule::FollowPressure, DualWidthRule::FixedWidth] {
            for offset in [-511., -8., 0., 8., 511.] {
                for nominal in [0.5, 12., 256., crate::MAX_BRUSH_RADIUS] {
                    let definition =
                        DualBrush::new(true, DualMode::Multiply, SecondaryTip::default())
                            .with_sizing(DualSizing::new(mode, offset, rule).unwrap());
                    let compiled = definition
                        .compile(nominal, true, &Default::default())
                        .unwrap()
                        .unwrap();
                    for pressure in [0., 0.1, 0.5, 1.] {
                        let point = InputPoint::new(32.5, 32.5, pressure);
                        let actual = nominal * pressure;
                        let pose = compiled
                            .cursor_pose(nominal, actual, point, true, None)
                            .unwrap();
                        let dab = compiled.dab(point, None, 17, 0, 0, f64::from(actual), 1.);
                        assert_eq!(
                            pose.radius, dab.dabs[0].radius as f32,
                            "{mode:?}/{rule:?}/{offset}/{nominal}/{pressure}"
                        );
                        let hover = compiled
                            .cursor_pose(nominal, nominal, point, false, None)
                            .unwrap();
                        let dab = compiled.dab(
                            InputPoint::new(32.5, 32.5, 1.),
                            None,
                            17,
                            0,
                            0,
                            f64::from(nominal),
                            1.,
                        );
                        assert_eq!(hover.radius, dab.dabs[0].radius as f32);
                    }
                }
            }
        }
    }
}
#[test]
fn fixed_geometry_step_and_pressure_checks_use_primary_rules() {
    let tip = BrushTip {
        pressure_size: true,
        pressure_flow: false,
        ..Default::default()
    };
    let secondary = SecondaryTip::new(
        32.,
        tip,
        None,
        BrushDynamics {
            shape_jitter: crate::ShapeJitter::new(true, 0.9, 0., 0., 0., 0.01, 73).unwrap(),
            ..Default::default()
        },
    )
    .unwrap()
    .with_spacing(0.01)
    .unwrap();
    let sizing =
        DualSizing::new(DualSizeMode::Relative, 8., DualWidthRule::FixedWidth).unwrap();
    let compiled = DualBrush::new(true, DualMode::Multiply, secondary)
        .with_sizing(sizing)
        .compile(8., true, &crate::PressureControl::default())
        .unwrap()
        .unwrap();
    assert_eq!(compiled.step(), Some(f64::from(24_f32 * 0.01)));
    assert!(compiled.pressure_changed(0.25, 1.));
    for actual in [0., 2., 6.25, 8.] {
        let dab = compiled.dab(
            InputPoint::new(32.5, 32.5, 0.01),
            None,
            19,
            5,
            0,
            actual,
            1.,
        );
        assert_eq!(dab.dabs[0].radius, actual + 4.);
    }
    let lower = DualBrush::new(
        true,
        DualMode::Multiply,
        SecondaryTip::new(12., tip, None, Default::default()).unwrap(),
    )
    .with_sizing(
        DualSizing::new(DualSizeMode::Relative, -511., DualWidthRule::FixedWidth).unwrap(),
    )
    .compile(8., false, &crate::PressureControl::default())
    .unwrap()
    .unwrap();
    assert_eq!(
        lower
            .dab(InputPoint::new(1., 1., 0.), None, 1, 0, 0, 0., 1.)
            .dabs[0]
            .radius,
        0.5
    );
    assert!(!lower.pressure_changed(0., 1.));
}
