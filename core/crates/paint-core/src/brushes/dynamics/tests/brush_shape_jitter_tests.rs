use super::*;
#[test]
fn shape_samples_obey_minima_and_independent_child_channels() {
    let a = ShapeJitter::new(true, 0.9, 0.4, 0.6, 0.95, 0.3, u64::MAX).unwrap();
    let b = ShapeJitter::new(true, 0.9, 0.4, 0., 0.95, 0.3, u64::MAX).unwrap();
    let first = a.sample(1, 0, 0);
    assert_ne!(first.size, a.sample(1, 0, 1).size);
    let mut changed_child = false;
    for index in 0..1000 {
        for child in 0..16 {
            let p = a.sample(1, index, child);
            let q = b.sample(1, index, child);
            assert!((0.4..=1.).contains(&p.size));
            assert!((0.3..=1.).contains(&p.roundness));
            assert!(p.angle.abs() <= std::f64::consts::PI * 0.600001);
            assert_eq!(p.size, q.size);
            assert_eq!(p.roundness, q.roundness);
            assert_eq!(q.angle, 0.);
            if child > 0 && p.size != first.size {
                changed_child = true;
            }
        }
    }
    assert!(changed_child);
    assert_ne!(a.sample(1, 0, 0).size, a.sample(2, 0, 0).size);
    let zero = ShapeJitter::new(true, 0., 1., 0., 0., 1., 123).unwrap();
    assert!(!zero.active());
    let p = zero.sample(1, 2, 3);
    assert_eq!((p.size, p.angle, p.roundness), (1., 0., 1.));
}
#[test]
fn non_finite_and_out_of_range_settings_reject() {
    for bad in [f32::NAN, f32::INFINITY, f32::NEG_INFINITY, -0.1, 1.1] {
        assert!(ShapeJitter::new(true, bad, 0., 0., 0., 0.01, 0).is_err());
        assert!(ShapeJitter::new(true, 0., bad, 0., 0., 0.01, 0).is_err());
        assert!(ShapeJitter::new(true, 0., 0., bad, 0., 0.01, 0).is_err());
        assert!(ShapeJitter::new(true, 0., 0., 0., bad, 0.01, 0).is_err());
        assert!(ShapeJitter::new(true, 0., 0., 0., 0., bad, 0).is_err());
    }
    assert!(ShapeJitter::new(true, 0., 0., 0., 0., 0., 0).is_err());
}
