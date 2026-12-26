use super::*;

#[test]
fn premultiplication_and_source_over() {
    let red = Pixel::from_straight([1.0, 0.0, 0.0, 0.5]).unwrap();
    let blue = Pixel::from_straight([0.0, 0.0, 1.0, 1.0]).unwrap();
    assert_eq!(red.components(), [0.5, 0.0, 0.0, 0.5]);
    assert_eq!(red.over(blue).components(), [0.5, 0.0, 0.5, 1.0]);
}

#[test]
fn invalid_colors_are_rejected() {
    for value in [f32::NAN, f32::INFINITY, -0.1, 1.1] {
        assert!(Pixel::from_straight([value, 0.0, 0.0, 1.0]).is_err());
    }
}
#[test]
fn locked_alpha_blending_keeps_premultiplied_bounds_and_exact_alpha_bits() {
    for i in 1..1000 {
        let alpha = i as f32 / 1000.;
        let pixel = Pixel::from_straight([1., 0.3, 0., alpha]).unwrap();
        for flow in [0., 0.1, 0.43, 0.99, 1.] {
            for color in [[1.; 4], [0.7, 1., 0.2, 0.37]] {
                let changed =
                    pixel.paint_preserving_alpha(Pixel::from_straight(color).unwrap(), flow);
                assert_eq!(changed.alpha().to_bits(), alpha.to_bits());
                assert!(Pixel::from_premultiplied(changed.components()).is_ok());
            }
        }
    }
    assert_eq!(Pixel::TRANSPARENT.scaled(f32::NAN), Pixel::TRANSPARENT);
    assert_eq!(Pixel::WHITE.mix(Pixel::TRANSPARENT, f32::NAN), Pixel::WHITE);
}
