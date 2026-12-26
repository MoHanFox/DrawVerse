use super::*;
fn document() -> Document {
    let mut doc = Document::new(128, 128).unwrap();
    doc.begin_brush_stroke(
        crate::BrushDefinition::default(),
        InputPoint::new(32., 32., 1.),
    )
    .unwrap();
    doc
}
#[test]
fn initial_heading_ignores_subpixel_jitter_and_resets() {
    let mut doc = document();
    let stroke = doc.stroke.as_mut().unwrap();
    for (x, y) in [(32.2, 32.1), (31.9, 32.2), (32.1, 31.8)] {
        stroke.update_tip_direction(InputPoint::new(x, y, 1.));
    }
    assert_eq!(stroke.initial_direction, None);
    stroke.update_tip_direction(InputPoint::new(32., 34., 1.));
    assert!((stroke.initial_direction.unwrap() - std::f64::consts::FRAC_PI_2).abs() < 1e-12);
    stroke.update_tip_direction(InputPoint::new(40., 34., 1.));
    assert!((stroke.initial_direction.unwrap() - std::f64::consts::FRAC_PI_2).abs() < 1e-12);
    assert_eq!(document().stroke.unwrap().initial_direction, None);
}
#[test]
fn heading_wraps_shortest_way_and_real_turn_converges() {
    let mut doc = document();
    let s = doc.stroke.as_mut().unwrap();
    s.tip_direction = Some(179_f64.to_radians());
    let target = (-179_f64).to_radians();
    s.update_tip_direction(InputPoint::new(32. + target.cos(), 32. + target.sin(), 1.));
    assert!((s.tip_direction.unwrap() - 179_f64.to_radians()).abs() < 2.1_f64.to_radians());
    let a = s.tip_direction.unwrap();
    let p = s.tip_direction_anchor;
    s.update_tip_direction(InputPoint::new(p.x, p.y + 1., 1.));
    assert!(
        s.tip_direction.unwrap() < a && s.tip_direction.unwrap() > std::f64::consts::FRAC_PI_2
    );
    for _ in 0..64 {
        let p = s.tip_direction_anchor;
        s.update_tip_direction(InputPoint::new(p.x, p.y + 1., 1.));
    }
    assert!((s.tip_direction.unwrap() - std::f64::consts::FRAC_PI_2).abs() < 1e-6);
}
