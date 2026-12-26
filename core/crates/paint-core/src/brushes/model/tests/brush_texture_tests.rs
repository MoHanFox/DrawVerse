use super::*;
#[test]
fn texture_modes_match_ps_style_coverage_combinations() {
    let base = 0.25;
    let texture = 0.75;
    assert_eq!(TextureMode::Normal.combine(base, texture), base * texture);
    assert_eq!(TextureMode::Multiply.combine(base, texture), base * texture);
    assert_eq!(TextureMode::Darken.combine(base, texture), base);
    assert_eq!(TextureMode::Lighten.combine(base, texture), texture);
    assert_eq!(TextureMode::Subtract.combine(base, texture), 0.);
    assert_eq!(TextureMode::Difference.combine(base, texture), 0.5);
    assert_eq!(TextureMode::Screen.combine(base, texture), 0.8125);
    assert_eq!(TextureMode::ColorBurn.combine(base, texture), 0.);
    assert_eq!(TextureMode::ColorBurn.combine(0.75, 0.25), 0.);
    assert_eq!(TextureMode::ColorBurn.combine(0.25, 1.), 0.25);
    assert_eq!(TextureMode::LinearBurn.combine(0.75, 0.75), 0.5);
    assert_eq!(TextureMode::ColorDodge.combine(0.25, 0.5), 0.5);
    assert_eq!(TextureMode::LinearDodge.combine(0.25, 0.5), 0.75);
    assert_eq!(TextureMode::Overlay.combine(0.25, 0.5), 0.25);
    assert_eq!(TextureMode::SoftLight.combine(0.5, 0.5), 0.5);
    assert_eq!(TextureMode::HardLight.combine(0.25, 0.75), 0.625);
    assert_eq!(TextureMode::Exclusion.combine(0.5, 0.5), 0.5);
    assert_eq!(TextureMode::HardMix.combine(0.5, 0.5), 1.);
    assert_eq!(TextureMode::VividLight.combine(0.25, 0.25), 0.);
    assert_eq!(TextureMode::VividLight.combine(0.75, 0.75), 1.);
    assert_eq!(TextureMode::LinearLight.combine(0.5, 0.75), 1.);
    assert_eq!(TextureMode::PinLight.combine(0.3, 0.75), 0.5);
    assert_eq!(TextureMode::Divide.combine(0.5, 0.25), 1.);
    assert_eq!(TextureMode::Height.combine_height(0.5, 0.5, 0.5), 0.);
    assert!(
        (TextureMode::LinearHeight.combine_height(0.5, 0.5, 0.5) - 0.970_198_04).abs() < 1e-6
    );
    assert_eq!(TextureMode::Height.combine_height(0.5, 0.5, 1.), 1.);
    assert_eq!(TextureMode::LinearHeight.combine_height(0.5, 0.5, 1.), 1.);
    let adjusted = TextureSettings::new(TextureSpace::Document, 1., 0., 1., false, 0., 0.)
        .unwrap()
        .with_adjustments(-0.25, 0.5)
        .unwrap();
    assert_eq!(adjusted.brightness(), -0.25);
    assert_eq!(adjusted.contrast(), 0.5);
}
#[test]
fn periodic_seams_negative_coordinates_and_odd_mips() {
    let resource = Arc::new(TextureResource::new(Arc::new(
        BrushMask::new(2, 1, vec![0, 255]).unwrap(),
    )));
    let texture = BrushTexture::new(true, TextureSettings::default(), Some(resource))
        .unwrap()
        .compile()
        .unwrap();
    let dab = texture.dab(0., 0., 1., 0., 1.);
    assert_eq!(dab.coverage(0.5, 0.5), 0.);
    assert_eq!(dab.coverage(1.5, 0.5), 1.);
    assert_eq!(dab.coverage(2.5, 0.5), 0.);
    assert_eq!(dab.coverage(-0.5, 0.5), 1.);
    assert!((dab.coverage(0., 0.) - 0.5).abs() < 1e-6);
    let resource = Arc::new(TextureResource::new(Arc::new(
        BrushMask::new(3, 1, vec![0, 0, 255]).unwrap(),
    )));
    let settings =
        TextureSettings::new(TextureSpace::Document, 0.01, 0., 1., false, 0., 0.).unwrap();
    let texture = BrushTexture::new(true, settings, Some(resource))
        .unwrap()
        .compile()
        .unwrap();
    assert!((texture.dab(0., 0., 1., 0., 1.).coverage(0.5, 0.5) - 1. / 3.).abs() < 1. / 255.);
}
#[test]
fn brightness_and_contrast_adjust_sampled_coverage_before_invert_and_depth() {
    let resource = Arc::new(TextureResource::new(Arc::new(
        BrushMask::new(1, 1, vec![128]).unwrap(),
    )));
    for (brightness, contrast, expected) in [
        (0., 0., 128. / 255.),
        (0.25, 0., 128. / 255. + 0.25),
        (-0.25, 0., 128. / 255. - 0.25),
        (0., 0.5, (128. / 255. - 0.5) * 1.5 + 0.5),
    ] {
        let settings = TextureSettings::new(TextureSpace::Document, 1., 0., 1., false, 0., 0.)
            .unwrap()
            .with_adjustments(brightness, contrast)
            .unwrap();
        let texture = BrushTexture::new(true, settings, Some(resource.clone()))
            .unwrap()
            .compile()
            .unwrap();
        assert!((texture.dab(0., 0., 1., 0., 1.).coverage(0.5, 0.5) - expected).abs() < 1e-6);
    }
}
#[test]
fn dissolve_mode_dithers_coverage_deterministically() {
    let resource = Arc::new(TextureResource::new(Arc::new(
        BrushMask::new(2, 1, vec![255, 254]).unwrap(),
    )));
    let settings = TextureSettings::default().with_mode(TextureMode::Dissolve);
    let texture = BrushTexture::new(true, settings, Some(resource))
        .unwrap()
        .compile()
        .unwrap();
    let dab = texture.dab(0., 0., 1., 0., 1.);
    let mut ones = 0;
    for i in 0..10_000 {
        let value = dab.apply(0.5, f64::from(i) + 0.5, 0.5);
        assert!(value == 0. || value == 1.);
        ones += usize::from(value == 1.);
    }
    assert!((0.45..=0.55).contains(&(ones as f32 / 10_000.)));
    assert_eq!(dab.apply(0., 0.5, 0.5), 0.);
    assert_eq!(dab.apply(1., 0.5, 0.5), 1.);
    assert_eq!(dab.apply(0.5, 123.5, 45.5), dab.apply(0.5, 123.5, 45.5));
}
#[test]
fn texture_depth_pressure_respects_minimum_depth() {
    let resource = Arc::new(TextureResource::new(Arc::new(
        BrushMask::new(1, 1, vec![0]).unwrap(),
    )));
    let settings = TextureSettings::new(TextureSpace::Document, 1., 0., 1., false, 0., 0.)
        .unwrap()
        .with_depth_dynamics(0.2, 0., true)
        .unwrap();
    let texture = BrushTexture::new(true, settings, Some(resource))
        .unwrap()
        .compile()
        .unwrap();
    assert!((texture.dab(0., 0., 0., 0., 1.).coverage(0.5, 0.5) - 0.8).abs() < 1e-6);
    assert!((texture.dab(0., 0., 0.5, 0., 1.).coverage(0.5, 0.5) - 0.4).abs() < 1e-6);
    assert!((texture.dab(0., 0., 1., 0., 1.).coverage(0.5, 0.5) - 0.).abs() < 1e-6);
}
#[test]
fn roundoff_and_invalid_settings_do_not_escape_resource() {
    let source = Arc::new(BrushMask::new(2, 1, vec![0, 255]).unwrap());
    let resource = Arc::new(TextureResource::new(source));
    let settings = TextureSettings::new(
        TextureSpace::Document,
        1.,
        0.,
        1.,
        false,
        f64::EPSILON / 2.,
        0.,
    )
    .unwrap();
    let texture = BrushTexture::new(true, settings, Some(resource))
        .unwrap()
        .compile()
        .unwrap();
    assert!(texture.dab(0., 0., 1., 0., 1.).coverage(0.5, 0.5) < 1e-6);
    assert!(BrushTexture::new(true, TextureSettings::default(), None).is_err());
    for bad in [f32::NAN, f32::INFINITY, -1.] {
        assert!(
            TextureSettings::new(TextureSpace::Document, bad, 0., 1., false, 0., 0.).is_err()
        );
        assert!(TextureSettings::new(
            TextureSpace::Tip,
            1.,
            if bad.is_finite() { 181. } else { bad },
            1.,
            false,
            0.,
            0.
        )
        .is_err());
        assert!(TextureSettings::new(TextureSpace::Tip, 1., 0., bad, false, 0., 0.).is_err());
    }
    assert!(TextureSettings::new(TextureSpace::Tip, 1., 0., 1., false, f64::NAN, 0.).is_err());
    assert!(TextureSettings::new(TextureSpace::Tip, 1., 181., 1., false, 0., 0.).is_err());
    assert!(
        TextureSettings::new(TextureSpace::Tip, 1., 0., 1., false, 1_000_001., 0.).is_err()
    );
}
