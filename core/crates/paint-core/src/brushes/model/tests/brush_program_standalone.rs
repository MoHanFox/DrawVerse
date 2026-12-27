#[test]
fn photocraft_round_tip_coverage_stays_bounded() {
    for radius in [0.001, 0.25, 0.5, 1., 3.7, 64., 128., 256.] {
        for hardness in [0., 0.1, 0.5, 0.99, 1.] {
            let definition = BrushDefinition {
                tip: BrushTip {
                    hardness,
                    pressure_size: false,
                    pressure_flow: false,
                    ..Default::default()
                },
                ..Default::default()
            };
            let program = BrushProgram::compile(definition).unwrap();
            for i in 0..800 {
                let angle = i as f64 * 0.231;
                let distance = (i % 137) as f64 / 136. * (radius + 2.);
                let (dx, dy) = (distance * angle.cos(), distance * angle.sin());
                let d = dx.hypot(dy);
                let coverage = program.procedural_coverage(dx, dy, radius);
                assert!(
                    coverage.is_finite() && (0. ..=1.).contains(&coverage),
                    "r={radius} h={hardness} d={d} coverage={coverage}"
                );
            }
        }
    }
}
#[test]
fn source_matrix_selects_dynamics_per_target_channel() {
    use crate::{
        DistanceDynamics, DynamicsSource, DynamicsSourceMatrix, PressureControl, PressureCurve,
        RotationDynamics, SpeedDynamics, TangentDynamics, TiltDynamics,
    };
    let control = |value| {
        PressureControl::new(PressureCurve::new(vec![(0., 1.), (1., value)]).unwrap(), 0.).unwrap()
    };
    let definition = BrushDefinition {
        dynamics: BrushDynamics {
            speed: SpeedDynamics::new(true, 1000., control(0.2), control(0.3), control(0.4))
                .unwrap(),
            tangent: TangentDynamics::new(true, control(0.5), control(0.6), control(0.7)),
            distance: DistanceDynamics::new(true, 1000., control(0.8), control(0.9), control(0.1))
                .unwrap(),
            tilt: TiltDynamics::new(true, control(0.11), control(0.12), control(0.13)),
            rotation: RotationDynamics::new(true, control(0.14), control(0.15), control(0.16)),
            direction: crate::DirectionDynamics::new(
                true,
                control(0.17),
                control(0.18),
                control(0.19),
            ),
            ..Default::default()
        },
        ..Default::default()
    };
    let program = BrushProgram::compile(definition.clone()).unwrap();
    let all = program.factor_all(1000., 1., 1000., 1., 1., 1., 0);
    let expected = (
        0.2 * 0.5 * 0.8 * 0.11 * 0.14 * 0.17,
        0.3 * 0.6 * 0.9 * 0.12 * 0.15 * 0.18,
        0.4 * 0.7 * 0.1 * 0.13 * 0.16 * 0.19,
    );
    for (actual, expected) in [
        (all.0, expected.0),
        (all.1, expected.1),
        (all.2, expected.2),
    ] {
        assert!((actual - expected).abs() < 1e-6);
    }

    let mut selected = definition;
    selected.dynamics.matrix = DynamicsSourceMatrix::new(
        DynamicsSource::Distance,
        DynamicsSource::Tilt,
        DynamicsSource::Rotation,
    );
    let factors = BrushProgram::compile(selected)
        .unwrap()
        .factor_all(1000., 1., 1000., 1., 1., 1., 0);
    assert!((factors.0 - 0.8).abs() < 1e-6);
    assert!((factors.1 - 0.12).abs() < 1e-6);
    assert!((factors.2 - 0.16).abs() < 1e-6);
}
#[test]
fn smudge_sampling_is_bounded_and_paint_keeps_preset_spacing() {
    let program = BrushProgram::compile(BrushDefinition::default()).unwrap();
    for radius in [0.5, 12., crate::MAX_BRUSH_RADIUS] {
        for spacing in [0.02, 0.25, 1.] {
            let brush = Brush {
                radius,
                spacing,
                ..Default::default()
            };
            assert_eq!(program.step(brush), brush.step());
            let brush = Brush {
                mode: crate::BrushMode::Smudge {
                    all_layers: false,
                    finger_painting: false,
                    pressure_strength: false,
                },
                ..brush
            };
            let step = program.step(brush);
            if radius >= 64. {
                assert_eq!(step, f64::from(radius * spacing.min(0.14)));
                continue;
            }
            assert!((0.25..=2.).contains(&step));
            assert_eq!(
                step,
                program.step(Brush {
                    spacing: 0.02,
                    ..brush
                })
            );
        }
    }
}
