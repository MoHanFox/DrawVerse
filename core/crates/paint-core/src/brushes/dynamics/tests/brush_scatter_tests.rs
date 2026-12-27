use super::*;

fn point(pressure: f32) -> InputPoint {
    InputPoint::new(12., 18., pressure)
}

#[test]
fn controls_are_off_by_default_and_preserve_legacy_plans() {
    let scatter = ScatterDynamics::new(true, 2., true, 4, 0.25, 7).unwrap();
    assert!(!scatter.has_controls());
    let plan = scatter.plan(8., 11, 3, Some(0.5), point(0.37), 0).unwrap();
    assert!((1..=4).contains(&plan.count));
    assert!(scatter.amount_control().is_default());
    assert!(scatter.count_control().is_default());
}

#[test]
fn pressure_scales_amount_and_count_with_a_minimum() {
    let scatter = ScatterDynamics::new(true, 2., true, 8, 0., 7)
        .unwrap()
        .with_controls(
            ScatterControl::new(ScatterControlSource::Pressure, 0.25, 0).unwrap(),
            ScatterControl::new(ScatterControlSource::Pressure, 0., 0).unwrap(),
        )
        .unwrap();
    let low = scatter.plan(10., 11, 3, None, point(0.), 0).unwrap();
    let high = scatter.plan(10., 11, 3, None, point(1.), 0).unwrap();
    assert!(low.extent < high.extent);
    assert_eq!(low.count, 1);
    assert_eq!(high.count, 8);
}

#[test]
fn fade_reaches_the_minimum_and_clamps() {
    let scatter = ScatterDynamics::new(true, 2., false, 4, 0., 7)
        .unwrap()
        .with_controls(
            ScatterControl::new(ScatterControlSource::Fade, 0.2, 4).unwrap(),
            ScatterControl::off(),
        )
        .unwrap();
    let first = scatter.plan(10., 11, 3, None, point(1.), 0).unwrap();
    let middle = scatter.plan(10., 11, 3, None, point(1.), 2).unwrap();
    let end = scatter.plan(10., 11, 3, None, point(1.), 4).unwrap();
    let after = scatter.plan(10., 11, 3, None, point(1.), 99).unwrap();
    assert!(first.extent > middle.extent);
    assert!(middle.extent > end.extent);
    assert_eq!(end.extent.to_bits(), after.extent.to_bits());
    assert!((end.extent - first.extent * 0.2).abs() < 1e-5);
}

#[test]
fn tilt_direction_and_rotation_use_device_channels() {
    for (source, sample) in [
        (
            ScatterControlSource::Tilt,
            InputPoint {
                tilt_x: 45.,
                tilt_y: 0.,
                capabilities: 2,
                ..point(1.)
            },
        ),
        (ScatterControlSource::Direction, point(1.)),
        (
            ScatterControlSource::Rotation,
            InputPoint {
                rotation: 180.,
                capabilities: 4,
                ..point(1.)
            },
        ),
    ] {
        let scatter = ScatterDynamics::new(true, 1., false, 4, 0., 7)
            .unwrap()
            .with_controls(
                ScatterControl::new(source, 0., 0).unwrap(),
                ScatterControl::off(),
            )
            .unwrap();
        let plan = scatter.plan(8., 11, 3, Some(0.), sample, 0).unwrap();
        assert!(plan.count >= 1 && plan.count <= 4);
        assert!(plan.extent.is_finite());
    }
}

#[test]
fn invalid_controls_reject() {
    for (source, minimum, steps) in [
        (ScatterControlSource::Pressure, -0.1, 0),
        (ScatterControlSource::Pressure, 1.1, 0),
        (ScatterControlSource::Pressure, 0., 1),
        (ScatterControlSource::Fade, 0., 0),
        (ScatterControlSource::Off, 0.1, 0),
    ] {
        assert!(ScatterControl::new(source, minimum, steps).is_err());
    }
    let disabled = ScatterDynamics::new(false, 1., false, 1, 0., 0)
        .unwrap()
        .with_controls(
            ScatterControl::new(ScatterControlSource::Pressure, 0., 0).unwrap(),
            ScatterControl::off(),
        )
        .unwrap();
    assert!(!disabled.enabled());
    assert!(disabled.has_controls());
}
