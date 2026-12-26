#[test]
fn dual_flip_is_seeded_per_stamp() {
    let tip = SecondaryTip::default().with_flip(true);
    let dual = DualBrush::new(true, DualMode::Multiply, tip);
    let compiled = dual
        .compile(8., false, &crate::PressureControl::default())
        .unwrap()
        .unwrap();
    let point = InputPoint::new(8., 8., 1.);
    let mut saw_flip = false;
    let mut saw_plain = false;
    for logical in 0..32 {
        let dab = compiled.dab(point, None, 7, logical, 0, 8., 1.);
        let flipped = dab.dabs[0].flip_x || dab.dabs[0].flip_y;
        saw_flip |= flipped;
        saw_plain |= !flipped;
    }
    assert!(saw_flip && saw_plain);
    let fixed = SecondaryTip::default().with_shape_flip(true, false);
    let dual = DualBrush::new(true, DualMode::Multiply, fixed);
    let compiled = dual
        .compile(8., false, &crate::PressureControl::default())
        .unwrap()
        .unwrap();
    let dab = compiled.dab(point, None, 1, 0, 0, 8., 1.);
    assert!(dab.dabs[0].flip_x);
    assert!(!dab.dabs[0].flip_y);
}
