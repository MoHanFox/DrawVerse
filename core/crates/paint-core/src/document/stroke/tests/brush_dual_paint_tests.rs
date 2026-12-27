use super::*;
fn definition(
    path: bool,
    front: bool,
    overflow: bool,
    mode: crate::BlendMode,
) -> BrushDefinition {
    let tip = crate::BrushTip {
        hardness: 0.4,
        flow: 0.4,
        pressure_size: false,
        pressure_flow: false,
        ..Default::default()
    };
    let second = crate::SecondaryTip::new(6., tip, None, Default::default()).unwrap();
    let second = if path {
        second.with_spacing(0.25).unwrap()
    } else {
        second
    };
    let color = crate::DualColor::new(
        true,
        true,
        overflow,
        if front {
            crate::DualColorOrder::SecondInFront
        } else {
            crate::DualColorOrder::SecondBehind
        },
        mode,
        crate::BlendMode::Screen,
    )
    .unwrap();
    BrushDefinition {
        brush: Brush {
            radius: 4.,
            spacing: 0.5,
            opacity: 0.4,
            color: Pixel::from_straight([0.8, 0.2, 0.1, 0.7]).unwrap(),
            background_color: Pixel::from_straight([0.1, 0.3, 0.8, 0.8]).unwrap(),
            ..Default::default()
        },
        tip,
        dynamics: crate::BrushDynamics {
            pressure_opacity: true,
            color: crate::ColorDynamics::new(true, 0.5, 0.1, 0.2, 0.2, true, 17).unwrap(),
            ..Default::default()
        },
        dual: crate::DualBrush::new(true, crate::DualMode::Multiply, second).with_color(color),
        write_blend: mode,
        ..Default::default()
    }
}
fn records(d: &Document) -> Vec<Vec<(TileCoord, Vec<Pixel>)>> {
    d.layers
        .iter()
        .map(|l| {
            l.tiles
                .iter()
                .map(|(c, t)| (*c, t.try_pixels().unwrap().to_vec()))
                .collect()
        })
        .collect()
}
#[test]
fn changed_pixels_match_full_tiles_all_modes_targets_paths_orders_and_overflow() {
    for id in 0..27 {
        for target in 0..3 {
            for path in [false, true] {
                for front in [false, true] {
                    for overflow in [false, true] {
                        let mode = crate::BlendMode::from_id(id).unwrap();
                        let mut fast = Document::new(32, 32).unwrap();
                        let mut reference = Document::new(32, 32).unwrap();
                        reference.reference_color_tiles = true;
                        for d in [&mut fast, &mut reference] {
                            d.initialize_white_background().unwrap();
                            if target == 1 {
                                let mut a = d.layer(1).unwrap().appearance();
                                a.locks = crate::LOCK_TRANSPARENCY;
                                d.set_layer_appearance(1, a).unwrap();
                            }
                            if target == 2 {
                                d.add_mask(1).unwrap();
                            }
                            d.set_selection(
                                crate::Selection::default()
                                    .apply(
                                        crate::SelectionShape::geometry(
                                            crate::SelectionKind::Ellipse,
                                            3.,
                                            3.,
                                            25.,
                                            25.,
                                            true,
                                        ),
                                        crate::SelectionOperation::Replace,
                                        32,
                                        32,
                                    )
                                    .unwrap(),
                            )
                            .unwrap();
                            d.begin_brush_stroke(
                                definition(path, front, overflow, mode),
                                InputPoint::new(8.5, 16.5, 0.3),
                            )
                            .unwrap();
                            for (x, p) in [(24.5, 0.8), (8.5, 0.5), (24.5, 1.)] {
                                d.stroke_to(InputPoint::new(x, 16.5, p)).unwrap();
                            }
                            d.end_stroke().unwrap();
                        }
                        assert_eq!(records(&fast),records(&reference),"mode={id} target={target} path={path} front={front} overflow={overflow}");
                        assert_eq!(fast.history_depth(), reference.history_depth());
                        fast.undo().unwrap();
                        reference.undo().unwrap();
                        assert_eq!(records(&fast), records(&reference));
                        fast.redo().unwrap();
                        reference.redo().unwrap();
                        assert_eq!(records(&fast), records(&reference));
                    }
                }
            }
        }
    }
}
#[test]
fn color_private_writes_keep_before_and_shared_snapshots_immutable() {
    let mut d = Document::new(64, 64).unwrap();
    d.begin_brush_stroke(
        definition(false, false, true, crate::BlendMode::Normal),
        InputPoint::new(16.5, 32.5, 1.),
    )
    .unwrap();
    let coord = TileCoord::from_signed(0, 0);
    let id = d.layers[0].tiles[&coord].id;
    d.stroke_to(InputPoint::new(24.5, 32.5, 1.)).unwrap();
    assert_eq!(d.layers[0].tiles[&coord].id, id);
    let snapshot = d.snapshot();
    let pixels = snapshot.layers[0].tiles[&coord]
        .try_pixels()
        .unwrap()
        .to_vec();
    d.stroke_to(InputPoint::new(40.5, 32.5, 1.)).unwrap();
    assert_ne!(d.layers[0].tiles[&coord].id, id);
    assert_eq!(
        snapshot.layers[0].tiles[&coord]
            .try_pixels()
            .unwrap()
            .to_vec(),
        pixels
    );
    d.cancel_stroke().unwrap();
    assert_eq!(d.tile_count(), 0);
    assert_eq!(d.history_depth(), (0, 0));
}
#[test]
fn one_percent_dense_segment_is_accepted_and_matches_split_input() {
    for path in [false, true] {
        let mut b = definition(path, false, true, crate::BlendMode::Normal);
        b.brush.spacing = 0.02;
        let second = crate::SecondaryTip::new(6., b.tip, None, Default::default()).unwrap();
        let second = if path {
            second.with_spacing(0.01).unwrap()
        } else {
            second
        };
        b.dual = crate::DualBrush::new(true, crate::DualMode::Multiply, second)
            .with_color(b.dual.color());
        let mut whole = Document::new(64, 64).unwrap();
        let mut split = Document::new(64, 64).unwrap();
        for d in [&mut whole, &mut split] {
            d.begin_brush_stroke(b.clone(), InputPoint::new(8.5, 32.5, 1.))
                .unwrap();
        }
        whole.stroke_to(InputPoint::new(56.5, 32.5, 1.)).unwrap();
        for i in 1..=48 {
            split
                .stroke_to(InputPoint::new(8.5 + i as f64, 32.5, 1.))
                .unwrap();
        }
        whole.end_stroke().unwrap();
        split.end_stroke().unwrap();
        assert_eq!(records(&whole), records(&split));
        assert_eq!(whole.history_depth(), (1, 0));
    }
}
#[test]
fn color_storage_failure_rolls_back_the_whole_active_stroke() {
    let mut d = Document::with_options(
        192,
        64,
        DocumentOptions {
            max_resident_tiles: 1,
            ..Default::default()
        },
    )
    .unwrap();
    let tip = crate::BrushTip {
        pressure_size: false,
        pressure_flow: false,
        ..Default::default()
    };
    let color = crate::DualColor::new(
        true,
        true,
        true,
        crate::DualColorOrder::SecondBehind,
        crate::BlendMode::Normal,
        crate::BlendMode::Normal,
    )
    .unwrap();
    let b = BrushDefinition {
        brush: Brush {
            radius: 4.,
            spacing: 0.5,
            ..Default::default()
        },
        tip,
        dual: crate::DualBrush::new(
            true,
            crate::DualMode::Multiply,
            crate::SecondaryTip::new(8., tip, None, Default::default()).unwrap(),
        )
        .with_color(color),
        ..Default::default()
    };
    d.begin_brush_stroke(b.clone(), InputPoint::new(32.5, 32.5, 1.))
        .unwrap();
    crate::page_pool::fail_writes_for_test(true);
    let result = d.stroke_to(InputPoint::new(150.5, 32.5, 1.));
    crate::page_pool::fail_writes_for_test(false);
    assert!(matches!(result, Err(Error::Storage(_))));
    assert!(!d.stroke_active());
    assert_eq!(d.history_depth(), (0, 0));
    assert_eq!(d.tile_count(), 0);
    d.begin_brush_stroke(b, InputPoint::new(32.5, 32.5, 1.))
        .unwrap();
    d.end_stroke().unwrap();
    assert_eq!(d.history_depth(), (1, 0));
}

#[test]
fn interleaved_stamp_order_overlays_later_secondary_on_earlier_primary() {
    let tip = crate::BrushTip {
        hardness: 1.,
        flow: 1.,
        pressure_size: false,
        pressure_flow: false,
        ..Default::default()
    };
    let red = Pixel::from_straight([1., 0., 0., 1.]).unwrap();
    let blue = Pixel::from_straight([0., 0., 1., 1.]).unwrap();
    for model in [
        crate::DualColorModel::SeparatedStroke,
        crate::DualColorModel::InterleavedStamp,
    ] {
        let color = crate::DualColor::new_with_model(
            model,
            true,
            true,
            true,
            crate::DualColorOrder::SecondBehind,
            crate::BlendMode::Normal,
            crate::BlendMode::Normal,
        )
        .unwrap();
        let definition = BrushDefinition {
            brush: Brush {
                radius: 6.,
                spacing: 1.,
                opacity: 1.,
                color: red,
                background_color: blue,
                ..Default::default()
            },
            tip,
            dual: crate::DualBrush::new(
                true,
                crate::DualMode::Multiply,
                crate::SecondaryTip::new(14., tip, None, Default::default()).unwrap(),
            )
            .with_color(color),
            ..Default::default()
        };
        let mut d = Document::new(64, 64).unwrap();
        d.begin_brush_stroke(definition, InputPoint::new(-100., -100., 1.))
            .unwrap();
        let mut stroke = d.stroke.take().unwrap();
        d.dab(&mut stroke, InputPoint::new(16.5, 32.5, 1.)).unwrap();
        d.dab(&mut stroke, InputPoint::new(32.5, 32.5, 1.)).unwrap();
        d.stroke = Some(stroke);
        d.end_stroke().unwrap();
        assert_eq!(
            d.pixel(20, 32),
            if model == crate::DualColorModel::InterleavedStamp {
                blue
            } else {
                red
            },
            "{model:?}"
        );
    }
}
