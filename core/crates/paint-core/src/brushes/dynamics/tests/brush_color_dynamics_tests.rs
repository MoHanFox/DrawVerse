use super::*;
#[test]
fn prepared_color_transform_preserves_legacy_sampling_bits() {
    let colors = [
        Pixel::TRANSPARENT,
        Pixel::WHITE,
        Pixel::from_straight([1., 0., 0., 0.17]).unwrap(),
        Pixel::from_straight([0.2, 0.7, 0.4, 0.5]).unwrap(),
        Pixel::from_straight([0., 0., 1., 1.]).unwrap(),
        Pixel::from_straight([0.13, 0.13, 0.13, 0.8]).unwrap(),
    ];
    for enabled in [false, true] {
        for per_tip in [false, true] {
            for parameters in [
                [0., 0., 0., 0.],
                [1., 0., 0., 0.],
                [0., 1., 1., 1.],
                [0.5, 0.7, 0.2, 0.3],
            ] {
                for seed in [0, u64::MAX] {
                    let d = ColorDynamics::new(
                        enabled,
                        parameters[0],
                        parameters[1],
                        parameters[2],
                        parameters[3],
                        per_tip,
                        seed,
                    )
                    .unwrap();
                    for stroke in [1, 19] {
                        for index in [0, 1, 999] {
                            for child in [0, 3, 15] {
                                for foreground in colors {
                                    for background in colors {
                                        let expected = d
                                            .reference_sample(
                                                foreground, background, stroke, index, child,
                                            )
                                            .components()
                                            .map(f32::to_bits);
                                        let prepared =
                                            d.prepare(background, stroke, index, child);
                                        assert_eq!(
                                            prepared
                                                .apply(foreground)
                                                .components()
                                                .map(f32::to_bits),
                                            expected
                                        );
                                        assert_eq!(
                                            d.sample(
                                                foreground, background, stroke, index, child
                                            )
                                            .components()
                                            .map(f32::to_bits),
                                            expected
                                        );
                                    }
                                }
                            }
                        }
                    }
                }
            }
        }
    }
}
#[test]
fn invalid_settings_and_color_frequency_are_bounded() {
    for bad in [f32::NAN, f32::INFINITY, -0.1, 1.1] {
        for values in [
            [bad, 0., 0., 0.],
            [0., bad, 0., 0.],
            [0., 0., bad, 0.],
            [0., 0., 0., bad],
        ] {
            assert!(ColorDynamics::new(
                true, values[0], values[1], values[2], values[3], true, 0
            )
            .is_err());
        }
    }
    let red = Pixel::from_straight([1., 0., 0., 0.5]).unwrap();
    let blue = Pixel::from_straight([0., 0., 1., 0.8]).unwrap();
    let d = ColorDynamics::new(true, 1., 1., 1., 1., false, u64::MAX).unwrap();
    let first = d.sample(red, blue, 1, 0, 0);
    for i in 0..1000 {
        assert_eq!(d.sample(red, blue, 1, i, 15), first);
        let p = ColorDynamics::new(true, 1., 1., 1., 1., true, u64::MAX)
            .unwrap()
            .sample(red, blue, 1, i, 3);
        assert_eq!(p.alpha(), 0.5);
        assert!(p
            .components()
            .iter()
            .all(|v| v.is_finite() && (0. ..=0.5).contains(v)));
    }
    assert_ne!(d.sample(red, blue, 2, 0, 0), first);
    let mix = ColorDynamics::new(true, 1., 0., 0., 0., true, 12).unwrap();
    assert_eq!(mix.sample(red, Pixel::TRANSPARENT, 1, 2, 3), red);
    assert_eq!(
        mix.sample(Pixel::TRANSPARENT, blue, 1, 2, 3),
        Pixel::TRANSPARENT
    );
    let p = mix.sample(red, blue, 1, 0, 0).components();
    assert!(p[0] > 0. && p[2] > 0. && p[1] == 0.);
}
