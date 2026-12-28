use paint_core::*;
use paint_gpu::Gpu;
use std::sync::Arc;

#[test]
fn mixed_soft_airbrush_tiles() {
    if paint_gpu::hardware().is_empty() {
        return;
    }
    let gpu = Arc::new(Gpu::open("auto").unwrap());
    for white in [false, true] {
        let mut reference = Vec::new();
        for (accelerated, limit) in [(false, 4096), (true, 4096), (true, 8192)] {
            let mut doc = Document::with_options(2049, 257, DocumentOptions {
                max_resident_tiles: limit,
                ..Default::default()
            }).unwrap();
            if white {
                doc.initialize_white_background().unwrap();
            }
            if accelerated {
                doc.set_compute_executor(gpu.clone()).unwrap();
            }
            for (x, rgb) in [
                (200., [0.8, 0.2, 0.1, 1.]),
                (1210., [0.1, 0.4, 0.9, 1.]),
                (700., [0.2, 0.9, 0.3, 1.]),
            ] {
                let mut pt = InputPoint::new(x, 120., 1.);
                doc.begin_brush_stroke(
                    BrushDefinition {
                        brush: Brush {
                            radius: 1000.,
                            color: Pixel::from_straight(rgb).unwrap(),
                            ..Default::default()
                        },
                        tip: BrushTip {
                            pressure_size: false,
                            pressure_flow: false,
                            hardness: 0.,
                            ..Default::default()
                        },
                        airbrush: Airbrush::new(true, 50.).unwrap(),
                        ..Default::default()
                    },
                    pt,
                ).unwrap();
                pt.timestamp_ns = 60_000_000;
                doc.airbrush_tick(pt).unwrap();
                pt.timestamp_ns += 60_000_000;
                doc.airbrush_tick(pt).unwrap();
                pt.x += 610.;
                pt.timestamp_ns += 60_000_000;
                doc.stroke_to(pt).unwrap();
                pt.timestamp_ns += 60_000_000;
                doc.airbrush_tick(pt).unwrap();
                doc.end_stroke().unwrap();
            }
            let sample = |d: &Document| (0..2049)
                .flat_map(|x| d.pixel(x, x % 257).components()).collect::<Vec<_>>();
            let result = sample(&doc);
            assert!(doc.undo().unwrap());
            assert_ne!(sample(&doc), result);
            assert!(doc.redo().unwrap());
            assert_eq!(sample(&doc), result);
            if accelerated {
                for (a, b) in result.iter().zip(&reference) {
                    assert!((a - b).abs() < 0.0001, "{a} vs {b}");
                }
            } else {
                reference = result;
            }
        }
    }
}
#[test]
fn raster_tools() {
    if paint_gpu::hardware().is_empty() {
        return;
    }
    let gpu = Arc::new(Gpu::open("auto").unwrap());
    for mode in [
        BrushMode::Paint,
        BrushMode::Erase,
        BrushMode::Smudge {
            all_layers: false,
            finger_painting: false,
            pressure_strength: false,
        },
        BrushMode::Smudge {
            all_layers: false,
            finger_painting: true,
            pressure_strength: false,
        },
    ] {
        for image in [false, true] {
            let mut reference = vec![];
            for accelerated in [false, true] {
                let mut d = Document::new(420, 320).unwrap();
                if matches!(
                    mode,
                    BrushMode::Smudge {
                        finger_painting: true,
                        ..
                    }
                ) {
                    d.initialize_white_background().unwrap();
                }
                let start = InputPoint::new(178., 143., 1.);
                d.begin_stroke(
                    Brush {
                        radius: 55.,
                        color: if image {
                            Pixel::from_straight([0.12, 0.52, 0.86, 0.7]).unwrap()
                        } else {
                            Pixel::WHITE
                        },
                        ..Default::default()
                    },
                    start,
                )
                .unwrap();
                d.end_stroke().unwrap();
                if image && matches!(mode, BrushMode::Smudge { .. }) {
                    let shape = SelectionShape::polygon(
                        vec![[20., 30.], [380., 64.], [160., 296.]],
                        true,
                        3.,
                    )
                    .unwrap();
                    d.set_selection(
                        Selection::default()
                            .apply(shape, SelectionOperation::Replace, 420, 320)
                            .unwrap(),
                    )
                    .unwrap();
                }
                if accelerated {
                    d.set_compute_executor(gpu.clone()).unwrap();
                }
                let before = gpu.submissions();
                let batches = gpu.brush_stats().0;
                let tip = BrushTip {
                    hardness: 0.,
                    pressure_size: false,
                    pressure_flow: false,
                    ..Default::default()
                };
                d.begin_brush_stroke(
                    BrushDefinition {
                        brush: Brush {
                            mode,
                            radius: match mode {
                                BrushMode::Paint => 160.,
                                BrushMode::Erase => 168.,
                                _ => 200.,
                            },
                            spacing: 0.125,
                            ..Default::default()
                        },
                        tip,
                        mask: image.then(|| {
                            Arc::new(BrushMask::new(3, 2, vec![0, 50, 150, 255, 100, 90]).unwrap())
                        }),
                        ..Default::default()
                    },
                    start,
                )
                .unwrap();
                d.stroke_to(InputPoint::new(218., 143., 1.)).unwrap();
                if matches!(mode, BrushMode::Smudge { .. }) {
                    d.stroke_to(InputPoint::new(131.25, 177.75, 1.)).unwrap();
                }
                d.end_stroke().unwrap();
                let actual: Vec<_> = (0..320)
                    .flat_map(|y| (0..420).map(move |x| (x, y)))
                    .map(|(x, y)| d.pixel(x, y).components())
                    .collect();
                if accelerated {
                    assert!(gpu.submissions() > before);
                    if matches!(mode, BrushMode::Smudge { .. }) || mode == BrushMode::Paint {
                        assert!(gpu.brush_stats().0 > batches);
                    }
                    eprintln!("{mode:?} submissions {}", gpu.submissions() - before);
                    let error = actual
                        .iter()
                        .flatten()
                        .zip(reference.iter().flatten())
                        .map(|(a, b): (&f32, &f32)| (a - b).abs())
                        .fold(0f32, f32::max);
                    eprintln!("max error {error}");
                    assert!(error < 0.0001);
                    assert!(d.undo().unwrap());
                } else {
                    reference = actual;
                }
            }
        }
    }
    assert!(gpu.submissions() > 0);
}
#[test]
#[ignore = "manual large textured brush timing"]
fn textured_soft_tool_timing() {
    use paint_core::{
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
        if std::env::var_os("DV_SMUDGE_ONLY").is_some() && !matches!(mode, BrushMode::Smudge { .. })
        {
            continue;
        }
        let white = std::env::var_os("DV_TEST_WHITE").is_some();
        let pressure_base = std::env::var_os("DV_TEST_PRESSURE_BASE").is_some();
        if pressure_base && mode != BrushMode::Paint { continue; }
        if white && mode != BrushMode::Paint {
            continue;
        }
        if std::env::var_os("DV_TEST_WET").is_some() && mode == BrushMode::Erase {
            continue;
        }
        let gpu = Arc::new(paint_gpu::Accelerated::new("auto"));
        let mut baseline: Option<Vec<Pixel>> = None;
        let radius = if std::env::var_os("DV_TEST_5000").is_some() {
            2500.
        } else {
            1000.
        };
        let step_px = f64::from(radius) * 0.14;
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
            if white { doc.initialize_white_background().unwrap(); }
            if pressure_base || mode != BrushMode::Paint || std::env::var_os("DV_TEST_WET").is_some() {
                doc.begin_stroke(
                    Brush {
                        radius,
                        color: Pixel::WHITE,
                        ..Default::default()
                    },
                    InputPoint::new(4444., 3333., 1.),
                )
                .unwrap();
                doc.end_stroke().unwrap();
            }
            if !reference {
                doc.set_compute_executor(gpu.clone()).unwrap();
            }
            let mut brush = BrushDefinition {
                brush: Brush {
                    mode,
                    radius,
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
                mask: std::env::var_os("DV_TEST_IMAGE_TIP").map(|_| {
                    Arc::new(
                        BrushMask::new(
                            1024,
                            1024,
                            (0..1024 * 1024)
                                .map(|i| ((i % 1024 + i / 1024) / 8) as u8)
                                .collect(),
                        )
                        .unwrap(),
                    )
                }),
                texture: BrushTexture::new(
                    true,
                    TextureSettings::new(TextureSpace::Document, 1., 0., 1., false, 0., 0.)
                        .unwrap(),
                    Some(Arc::new(TextureResource::new(Arc::new(
                        if std::env::var_os("DV_TEST_LARGE_PAPER").is_some() {
                            BrushMask::new(
                                1024,
                                1024,
                                (0..1024 * 1024u32)
                                    .map(|i| i.wrapping_mul(2654435761).rotate_left(9) as u8)
                                    .collect(),
                            )
                            .unwrap()
                        } else {
                            BrushMask::new(2, 2, vec![0, 85, 170, 255]).unwrap()
                        },
                    )))),
                )
                .unwrap(),
                ..Default::default()
            };
            if let Some(dir) = std::env::var_os("DV_CHALK") {
                let mask = |name: &str, w, h| {
                    Arc::new(
                        BrushMask::new(
                            w,
                            h,
                            std::fs::read(std::path::Path::new(&dir).join(name)).unwrap(),
                        )
                        .unwrap(),
                    )
                };
                brush.mask = Some(mask("ae303a.bin", 36, 25));
                brush.tip.hardness = 1.;
                brush.texture = BrushTexture::new(
                    true,
                    TextureSettings::new(TextureSpace::Tip, 1., 0., 1., true, 0., 0.)
                        .unwrap()
                        .with_mode(TextureMode::ColorBurn),
                    Some(Arc::new(TextureResource::new(mask("ffec66.bin", 400, 400)))),
                )
                .unwrap();
                brush.dual = DualBrush::new(
                    true,
                    DualMode::Darken,
                    SecondaryTip::new(
                        20.,
                        brush.tip,
                        Some(mask("6bcd9.bin", 40, 40)),
                        Default::default(),
                    )
                    .unwrap()
                    .with_spacing(0.3)
                    .unwrap(),
                )
                .with_sizing(
                    DualSizing::new_ratio(
                        DualSizeMode::Relative,
                        1.1111112,
                        DualWidthRule::FollowPressure,
                    )
                    .unwrap(),
                );
            }
            if pressure_base {
                brush.dynamics.pressure_opacity = true;
                brush.tip.pressure_flow = true;
            }
            if std::env::var_os("DV_SOFT").is_some() {
                brush.texture = Default::default();
            }
            if !reference {
                let preset = paint_core::BrushSettings {
                    mask: brush.mask.clone(),
                    texture: brush.texture.clone(),
                    dual: brush.dual.clone(),
                    dynamics: brush.dynamics.clone(),
                    tip: brush.tip,
                    diameter: radius * 2.,
                    ..Default::default()
                };
                preset.prepare_stamp();
                preset.prepare_material(gpu.as_ref());
            }
            let wet = std::env::var_os("DV_TEST_WET").is_some();
            let start = Instant::now();
            let first = InputPoint::new(4444., 3333., 1.);
            if wet {
                let ink = paint_core::WetCarrier::new(
                    paint_core::WetMix::default(),
                    radius * 2., brush.brush.color,
                ).unwrap();
                doc.begin_wet_brush_stroke(brush, first, &ink, false).unwrap();
            } else {
                doc.begin_brush_stroke(brush, first).unwrap();
            }
            let advance = |doc: &mut Document, p| {
                doc.begin_stroke_input(p).unwrap();
                while doc.stroke_input_pending() {
                    doc.continue_stroke_page(InputScheduleBudget::default())
                        .unwrap();
                }
            };
            let down = start.elapsed();
            advance(&mut doc, InputPoint::new(4444. + step_px, 3333., 1.));
            let elapsed = start.elapsed();
            let initial_uploads = gpu.material_uploads();
            let warm_batches = gpu.brush_stats().0;
            let mut times = Vec::new();
            let steps = if std::env::var_os("DV_LONG").is_some() {
                48
            } else {
                4
            };
            for step in 1..=steps {
                let t = Instant::now();
                let pos = 8 - ((step + 8) % 32 - 16i32).abs();
                advance(
                    &mut doc,
                    InputPoint::new(4444. + step_px * (1 + pos) as f64, 3333.,
                        if pressure_base { [0.3,0.8,0.55,0.95][(step-1) as usize%4] } else { 1. }),
                );
                times.push(t.elapsed());
            }
            if !reference {
                let uploads = gpu.material_uploads();
                eprintln!("material uploads after warmup={initial_uploads} final={uploads}");
                assert_eq!(initial_uploads, uploads, "material was uploaded again during movement");
            }
            times.sort();
            let avg = times.iter().sum::<std::time::Duration>() / steps as u32;
            eprintln!(
                "{mode:?} cpu={reference} avg={avg:?} p95={:?} max={:?} cache={:?}",
                times[(times.len() * 95).div_ceil(100) - 1],
                times.last().unwrap(),
                gpu.brush_stats()
            );
            if wet {
                assert!(doc.end_wet_brush_stroke().unwrap().0);
            } else {
                assert!(doc.end_stroke().unwrap());
            }
            let read = Instant::now();
            let samples: Vec<_> = (2000..4800)
                .step_by(64)
                .flat_map(|y| (2800..6100).step_by(64).map(move |x| (x, y)))
                .map(|(x, y)| doc.pixel(x, y))
                .collect();
            let read_time = read.elapsed();
            assert!(doc.undo().unwrap());
            assert!(doc.redo().unwrap());
            let restored: Vec<_> = (2000..4800)
                .step_by(64)
                .flat_map(|y| (2800..6100).step_by(64).map(move |x| (x, y)))
                .map(|(x, y)| doc.pixel(x, y))
                .collect();
            assert_eq!(samples, restored);
            if reference {
                baseline = Some(samples);
            } else {
                let error = samples
                    .iter()
                    .zip(baseline.as_ref().unwrap())
                    .flat_map(|(p, q)| {
                        p.components()
                            .into_iter()
                            .zip(q.components())
                            .map(|(a, b)| (a - b).abs())
                    })
                    .fold(0f32, f32::max);
                eprintln!("max deviation {error}");
                assert!(error < 0.0001, "{mode:?} deviation {error}");
                if !wet {
                    let (batches, reused) = gpu.brush_stats();
                    if mode == BrushMode::Paint && std::env::var_os("DV_SOFT").is_some()
                        && std::env::var_os("DV_TEST_IMAGE_TIP").is_none() && std::env::var_os("DV_CHALK").is_none() && radius == 1000. && std::thread::available_parallelism().is_ok_and(|n| n.get() >= 4)
                    {
                        // Plain soft strokes start on resident scalar planes.
                        assert_eq!(warm_batches, 0);
                        assert_eq!(batches, warm_batches);
                    } else {
                        assert!(reused > 0);
                    }
                }
            }
            eprintln!("{mode:?} cpu={reference} down={down:?} elapsed={elapsed:?} avg={avg:?} read={read_time:?} cache={:?}",gpu.brush_stats());
        }
    }
}
#[test]
fn textured_airbrush_ticks() {
    if paint_gpu::hardware().is_empty() {
        return;
    }
    let gpu = Arc::new(Gpu::open("auto").unwrap());
    let mut reference = Vec::new();
    for accelerated in [false, true] {
        let mut doc = Document::new(320, 320).unwrap();
        if accelerated {
            doc.set_compute_executor(gpu.clone()).unwrap();
        }
        let mut pt = InputPoint::new(160., 160., 1.);
        doc.begin_brush_stroke(
            BrushDefinition {
                brush: Brush {
                    radius: 160.,
                    opacity: 0.6,
                    ..Default::default()
                },
                tip: BrushTip {
                    pressure_size: false,
                    pressure_flow: false,
                    hardness: 0.,
                    ..Default::default()
                },
                airbrush: Airbrush::new(true, 50.).unwrap(),
                texture: BrushTexture::new(
                    true,
                    TextureSettings::new(TextureSpace::Document, 1., 0., 1., false, 0., 0.)
                        .unwrap(),
                    Some(Arc::new(TextureResource::new(Arc::new(
                        BrushMask::new(3, 2, vec![0, 51, 115, 130, 188, 255]).unwrap(),
                    )))),
                )
                .unwrap(),
                ..Default::default()
            },
            pt,
        )
        .unwrap();
        let before = gpu.brush_stats().0;
        pt.timestamp_ns = 60_000_000;
        doc.airbrush_tick(pt).unwrap();
        if accelerated {
            assert!(gpu.brush_stats().0 > before);
        }
        doc.end_stroke().unwrap();
        let samples: Vec<f32> = (0..320)
            .flat_map(|x| doc.pixel(x, 159 + x % 2).components())
            .collect();
        if accelerated {
            for (a, b) in samples.iter().zip(&reference) {
                assert!((a - b).abs() < 0.0001, "{a} vs {b}");
            }
        } else {
            reference = samples;
        }
    }
}
