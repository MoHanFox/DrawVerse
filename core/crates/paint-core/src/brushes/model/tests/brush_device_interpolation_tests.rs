use super::*;
#[test]
fn shortest_rotation_and_missing_channels_have_explicit_fallbacks() {
    let mut a = InputPoint::new(0., 0., 1.);
    let mut b = InputPoint::new(8., 0., 1.);
    a.capabilities = 4;
    b.capabilities = 4;
    a.rotation = 350.;
    b.rotation = 10.;
    assert!(a.interpolate(b, 0.5).rotation.abs() < 1e-6);
    a.capabilities = 0;
    b.capabilities = 6;
    b.rotation = 90.;
    b.tilt_x = 60.;
    b.tilt_y = 30.;
    let mid = a.interpolate(b, 0.5);
    assert_eq!(mid.rotation, 90.);
    assert_eq!(mid.tilt_x, 60.);
    assert_eq!(mid.tilt_y, 30.);
    a.capabilities = 2;
    a.tilt_x = 0.;
    a.tilt_y = 0.;
    let mid = a.interpolate(b, 0.5);
    assert_eq!(mid.tilt_x, 30.);
    assert_eq!(mid.tilt_y, 15.);
}
