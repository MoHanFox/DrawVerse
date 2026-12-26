use super::*;

#[test]
fn dual_parameters_preserve_random_flip() {
    let dual = DualBrush::new(
        true,
        DualMode::Multiply,
        SecondaryTip::default()
            .with_flip(true)
            .with_shape_flip(true, false),
    );
    let parameters = DualParameters::from_core(&dual).unwrap();
    let restored = parameters.bind(None).unwrap();
    assert!(restored.secondary().flip());
    assert_eq!(restored.secondary().shape_flip(), (true, false));
}
