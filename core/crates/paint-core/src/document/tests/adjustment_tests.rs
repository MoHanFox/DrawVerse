use super::*;
fn settings(kind: u32) -> Adjustment {
    Adjustment {
        kind,
        parameters: [0.; 4],
        lut: (0..=4096)
            .map(|i| {
                let x = i as f32 / 4096.;
                [x, x, x, 1.]
            })
            .collect(),
    }
}
#[test]
fn path_blur_bend_changes_output_and_radius_is_bounded() {
    let mut s = settings(5);
    s.parameters = [1000., 2., 0.5, 0.5];
    s.lut[0] = [0., 0.5, -1., 0.];
    s.lut[1] = [1., 0.5, 0., 0.];
    s.validate().unwrap();
    s.parameters[0] = 1001.;
    assert!(s.validate().is_err());
    s.parameters[0] = 18.;
    let mut d = Document::new(64, 64).unwrap();
    d.initialize_white_background().unwrap();
    d.layers[0].appearance.offset_y = 32;
    d.begin_adjustment(5).unwrap();
    d.update_adjustment(&s).unwrap();
    let flat = d.pixel(32, 31);
    assert_eq!(flat, Pixel::TRANSPARENT);
    s.lut[1][3] = 0.4;
    d.update_adjustment(&s).unwrap();
    assert_ne!(d.pixel(32, 31), flat);
    s.lut[0][3] = 1.;
    d.update_adjustment(&s).unwrap();
    assert_eq!(d.pixel(32, 31), Pixel::TRANSPARENT);
    s.lut[1][2] = 1.;
    assert!(s.validate().is_err());
}
#[test]
fn effects_preview_cancel_and_history() {
    for kind in 7..=10 {
        let mut d = Document::new(320, 64).unwrap();
        d.initialize_white_background().unwrap();
        let mut s = settings(8);
        s.parameters = [35., 0., 1., 0.];
        let before = d.pixel(255, 32);
        d.begin_adjustment(8).unwrap();
        d.update_adjustment(&s).unwrap();
        assert!(d.finish_adjustment(true).unwrap());
        let noisy = d.pixel(255, 32);
        let snapshot = |d: &Document| (240..280).map(|x| d.pixel(x, 32)).collect::<Vec<_>>();
        let source = snapshot(&d);
        s.kind = kind;
        s.parameters = [17., 1., 0., 0.];
        d.begin_adjustment(kind).unwrap();
        d.update_adjustment(&s).unwrap();
        let preview = snapshot(&d);
        assert_ne!(preview, source);
        if kind == 9 {
            assert_eq!(preview[15], preview[16]);
        }
        d.finish_adjustment(false).unwrap();
        assert_eq!(snapshot(&d), source);
        d.begin_adjustment(kind).unwrap();
        d.update_adjustment(&s).unwrap();
        assert!(d.finish_adjustment(true).unwrap());
        assert!(d.undo().unwrap());
        assert_eq!(d.pixel(255, 32), noisy);
        assert!(d.undo().unwrap());
        assert_eq!(d.pixel(255, 32), before);
    }
}
#[test]
fn blur_crosses_tiles_and_restores_original() {
    for kind in [3, 5, 6] {
        let mut d = Document::new(320, 64).unwrap();
        d.initialize_white_background().unwrap();
        d.layers[0].appearance.offset_x = 256;
        let before = d.pixel(255, 32);
        let mut s = settings(kind);
        s.parameters = [9., 0., 0., 0.5];
        if kind == 5 {
            s.parameters[1] = 2.;
            s.lut[0] = [0., 0.5, -1., 0.];
            s.lut[1] = [1., 0.5, 0., 0.];
        }
        d.begin_adjustment(kind).unwrap();
        d.update_adjustment(&s).unwrap();
        let blurred = d.pixel(255, 32);
        assert_ne!(blurred, before);
        d.update_adjustment(&s).unwrap();
        assert_eq!(d.pixel(255, 32), blurred);
        d.finish_adjustment(false).unwrap();
        assert_eq!(d.pixel(255, 32), before);
        d.begin_adjustment(kind).unwrap();
        d.update_adjustment(&s).unwrap();
        assert!(d.finish_adjustment(true).unwrap());
        assert!(d.undo().unwrap());
        assert_eq!(d.pixel(255, 32), before);
        assert!(d.redo().unwrap());
        assert_eq!(d.pixel(255, 32), blurred);
    }
}
#[test]
fn adjustment_histogram_tracks_original_selection_and_colorize() {
    let mut d = Document::new(65, 65).unwrap();
    d.initialize_white_background().unwrap();
    d.set_selection(crate::Selection::all(65, 65)).unwrap();
    d.begin_adjustment(2).unwrap();
    let hist = d.adjustment_histogram().unwrap();
    assert_eq!(hist.len(), 1024);
    for c in 0..4 {
        assert_eq!(hist[c * 256 + 255], 4225.);
        assert_eq!(hist[c * 256..(c + 1) * 256].iter().sum::<f32>(), 4225.);
    }
    let mut s = settings(2);
    s.parameters = [0.3, 1., -0.5, 1.];
    d.update_adjustment(&s).unwrap();
    assert_eq!(*d.adjustment_histogram().unwrap(), *hist);
    assert!(d.finish_adjustment(true).unwrap());
    assert_ne!(d.pixel(32, 32), Pixel::WHITE);
    d.undo().unwrap();
    assert_eq!(d.pixel(32, 32), Pixel::WHITE);
    assert!(d.adjustment_histogram().is_none());
}
#[test]
fn adjustment_neutral_cancel_commit_history_and_selection() {
    for kind in 0..3 {
        let mut d = Document::new(96, 80).unwrap();
        d.initialize_white_background().unwrap();
        let original = d.snapshot();
        let undo = d.history_depth().0;
        d.begin_adjustment(kind).unwrap();
        assert!(d.undo().is_err());
        d.update_adjustment(&settings(kind)).unwrap();
        assert!(!d.finish_adjustment(true).unwrap());
        assert_eq!(d.history_depth().0, undo);
        let mut s = settings(kind);
        if kind == 2 {
            s.parameters = [0., 0., -0.5, 0.];
        } else {
            for p in &mut s.lut {
                p[0] = 0.;
                p[1] = 0.;
                p[2] = 0.;
            }
        }
        d.begin_adjustment(kind).unwrap();
        d.update_adjustment(&s).unwrap();
        assert_ne!(d.pixel(20, 20), original.pixel(20, 20));
        assert_eq!(d.history_depth().0, undo);
        d.finish_adjustment(false).unwrap();
        assert_eq!(d.pixel(20, 20), original.pixel(20, 20));
        d.set_selection(crate::Selection::all(96, 80)).unwrap();
        let undo = d.history_depth().0;
        d.begin_adjustment(kind).unwrap();
        d.update_adjustment(&s).unwrap();
        d.finish_adjustment(true).unwrap();
        let adjusted = d.pixel(20, 20);
        assert_eq!(d.history_depth().0, undo + 1);
        d.undo().unwrap();
        assert_eq!(d.pixel(20, 20), original.pixel(20, 20));
        d.redo().unwrap();
        assert_eq!(d.pixel(20, 20), adjusted);
    }
}
#[test]
fn adjustment_latest_is_from_original_invalid_request_keeps_preview() {
    let mut d = Document::new(65, 65).unwrap();
    d.initialize_white_background().unwrap();
    d.begin_adjustment(2).unwrap();
    let mut s = settings(2);
    s.parameters[2] = -0.5;
    d.update_adjustment(&s).unwrap();
    let p = d.pixel(32, 32);
    d.update_adjustment(&s).unwrap();
    assert_eq!(d.pixel(32, 32), p);
    s.parameters[2] = f32::NAN;
    assert!(d.update_adjustment(&s).is_err());
    assert_eq!(d.pixel(32, 32), p);
    d.finish_adjustment(false).unwrap();
    assert_eq!(d.pixel(32, 32), Pixel::WHITE);
}
#[test]
fn adjustment_feather_offsets_alpha_and_paged_history() {
    for offset in [-7, 13] {
        let mut d = Document::with_options(
            130,
            96,
            DocumentOptions {
                max_resident_tiles: 1,
                max_history_bytes: 2 * TILE_BYTES + 256,
                ..Default::default()
            },
        )
        .unwrap();
        d.initialize_white_background().unwrap();
        d.layers[0].appearance.offset_x = offset;
        let mut shape = crate::SelectionShape::geometry(
            crate::SelectionKind::Rectangle,
            23.,
            17.,
            38.,
            31.,
            true,
        );
        shape.feather = 5.;
        d.selection = crate::Selection::default()
            .apply(shape, crate::SelectionOperation::Replace, 130, 96)
            .unwrap();
        let original = d.snapshot();
        let selection = d.selection.clone();
        let mut s = settings(0);
        for p in &mut s.lut {
            p[0] = 0.;
            p[1] = 0.;
            p[2] = 0.;
        }
        d.begin_adjustment(0).unwrap();
        d.update_adjustment(&s).unwrap();
        for y in 0..96 {
            for x in 0..130 {
                let before = original.pixel(x, y);
                let expected = before.mix(
                    Pixel::from_straight([0., 0., 0., before.alpha()]).unwrap(),
                    selection.coverage(x as f64 + 0.5, y as f64 + 0.5),
                );
                assert_eq!(d.pixel(x, y), expected, "{offset} {x} {y}");
            }
        }
        d.finish_adjustment(true).unwrap();
        let after = d.snapshot();
        d.undo().unwrap();
        for y in 0..96 {
            for x in 0..130 {
                assert_eq!(d.pixel(x, y), original.pixel(x, y));
            }
        }
        d.redo().unwrap();
        assert_eq!(d.selection, selection);
        for y in 0..96 {
            for x in 0..130 {
                assert_eq!(d.pixel(x, y), after.pixel(x, y));
            }
        }
    }
}
