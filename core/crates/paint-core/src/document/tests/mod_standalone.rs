#[test]
#[ignore = "large brush release timing"]
fn large_round_brush_timing() {
    use std::time::Instant;
    for (w, h) in [(8888, 6666), (16000, 12000)] {
        let mut baseline = None;
        for reference in [true, false] {
            let mut doc = Document::new(w, h).unwrap();
            doc.reference_round_path = reference;
            let start = Instant::now();
            doc.begin_stroke(
                Brush {
                    radius: 1000.,
                    spacing: 0.14, // 7% of diameter
                    opacity: 1.,
                    ..Default::default()
                },
                InputPoint::new(2000., 2000., 1.),
            )
            .unwrap();
            let first = start.elapsed();
            let drag = Instant::now();
            for i in 1..=8 {
                doc.begin_stroke_input(InputPoint::new(2000. + 140. * i as f64, 2000., 1.))
                    .unwrap();
                while doc.stroke_input_pending() {
                    doc.continue_stroke_page(crate::InputScheduleBudget::default())
                        .unwrap();
                }
            }
            let time = drag.elapsed();
            let end = Instant::now();
            doc.begin_stroke_finish().unwrap();
            while doc.stroke_input_pending() {
                doc.continue_stroke_page(crate::InputScheduleBudget::default())
                    .unwrap();
            }
            eprintln!(
                "{w}x{h} reference={reference} first={first:?} drag={time:?} end={:?}",
                end.elapsed()
            );
            let layer = &doc.layers[0];
            let mut hash = 0u64;
            for tile in layer.tiles.values() {
                for pixel in tile.try_pixels().unwrap().iter() {
                    for c in pixel.components() {
                        hash = hash.wrapping_mul(31).wrapping_add(c.to_bits() as u64);
                    }
                }
            }
            eprintln!("tiles {} hash {hash}", layer.tiles.len());
            if reference {
                baseline = Some(hash);
            } else {
                assert_eq!(baseline, Some(hash));
            }
            assert!(doc.undo().unwrap());
            assert!(doc.redo().unwrap());
        }
    }
}
#[test]
fn large_round_tiles_match_scalar_and_survive_partial_edits() {
    for (opacity, hardness, selected) in [
        (1., 1., false),
        (0.07, 1., false),
        (0.65, 0.9, false),
        (1., 1., true),
        (0.65, 0.9, true),
    ] {
        let mut fast = Document::new(520, 490).unwrap();
        let mut slow = Document::new(520, 490).unwrap();
        slow.reference_round_path = true;
        for doc in [&mut fast, &mut slow] {
            if selected {
                let shape = crate::SelectionShape::polygon(
                    vec![[12., 80.], [462., 26.], [400., 425.], [45., 305.]],
                    true,
                    4.,
                )
                .unwrap();
                doc.set_selection(
                    crate::Selection::all(520, 490)
                        .apply(shape, crate::SelectionOperation::Replace, 520, 490)
                        .unwrap(),
                )
                .unwrap();
            }
            let tip = crate::BrushTip {
                hardness,
                ..Default::default()
            };
            doc.begin_brush_stroke(
                BrushDefinition {
                    tip,
                    brush: Brush {
                        radius: 210.,
                        spacing: 0.4,
                        opacity,
                        ..Default::default()
                    },
                    ..Default::default()
                },
                InputPoint::new(218.25, 230.5, 1.),
            )
            .unwrap();
            doc.stroke_to(InputPoint::new(373.5, 260., 1.)).unwrap();
            assert!(doc.end_stroke().unwrap());
            doc.begin_stroke(
                Brush {
                    mode: BrushMode::Erase,
                    radius: 128.,
                    ..Default::default()
                },
                InputPoint::new(159., 159., 1.),
            )
            .unwrap();
            assert!(doc.end_stroke().unwrap());
        }
        for step in 0..5 {
            if step > 0 {
                for doc in [&mut fast, &mut slow] {
                    assert!(if step <= 2 { doc.undo() } else { doc.redo() }.unwrap());
                }
            }
            assert_eq!(fast.history_depth(), slow.history_depth());
            let tiles = &fast.layers[0].tiles;
            let reference = &slow.layers[0].tiles;
            assert_eq!(tiles.len(), reference.len());
            for (key, tile) in tiles {
                let a = tile.try_pixels().unwrap();
                let b = reference[key].try_pixels().unwrap();
                assert!(
                    a == b,
                    "opacity {opacity}, hardness {hardness}, step {step}, {key:?}"
                );
            }
        }
    }
}

#[test]
#[ignore = "manual large textured brush timing"]
fn textured_soft_tool_timing() {
    use crate::{
        BrushDefinition, BrushMask, BrushTexture, BrushTip, TextureResource, TextureSettings,
        TextureSpace,
    };
    use std::time::Instant;
    for mode in [
        BrushMode::Paint,
        BrushMode::Erase,
        BrushMode::Smudge {
            all_layers: false,
            finger_painting: false,
            pressure_strength: false,
        },
    ] {
        let mut baseline = None;
        for reference in [true, false] {
            let mut doc = Document::with_options(
                8888,
                6666,
                DocumentOptions {
                    max_resident_tiles: 32768,
                    ..Default::default()
                },
            )
            .unwrap();
            if mode != BrushMode::Paint {
                doc.begin_stroke(
                    Brush {
                        radius: 1000.,
                        color: Pixel::WHITE,
                        ..Default::default()
                    },
                    InputPoint::new(4444., 3333., 1.),
                )
                .unwrap();
                doc.end_stroke().unwrap();
            }
            doc.reference_round_path = reference;
            let brush = BrushDefinition {
                brush: Brush {
                    mode,
                    radius: 1000.,
                    spacing: 0.14,
                    opacity: 1.,
                    ..Default::default()
                },
                tip: BrushTip {
                    pressure_size: false,
                    pressure_flow: false,
                    hardness: 0.,
                    ..Default::default()
                },
                texture: BrushTexture::new(
                    true,
                    TextureSettings::new(TextureSpace::Document, 1., 0., 1., false, 0., 0.)
                        .unwrap(),
                    Some(Arc::new(TextureResource::new(Arc::new(
                        BrushMask::new(2, 2, vec![0, 85, 170, 255]).unwrap(),
                    )))),
                )
                .unwrap(),
                ..Default::default()
            };
            let start = Instant::now();
            doc.begin_brush_stroke(brush, InputPoint::new(4444., 3333., 1.))
                .unwrap();
            doc.stroke_to(InputPoint::new(4584., 3333., 1.)).unwrap();
            let elapsed = start.elapsed();
            let mut hash = 0u64;
            for tile in doc.layers[0].tiles.values() {
                for pixel in tile.try_pixels().unwrap().iter() {
                    hash = hash
                        .wrapping_mul(31)
                        .wrapping_add(pixel.alpha().to_bits() as u64);
                }
            }
            eprintln!(
                "{mode:?} reference={reference} elapsed={elapsed:?} tiles={} hash={hash}",
                doc.layers[0].tiles.len()
            );
            assert!(!doc.layers[0].tiles.is_empty());
            assert_eq!(*baseline.get_or_insert(hash), hash);
        }
    }
}
