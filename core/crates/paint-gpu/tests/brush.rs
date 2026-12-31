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
            pressure_strength: std::env::var_os("DV_SMUDGE_PRESSURE").is_some(),
        },
    ] {
        if std::env::var_os("DV_SMUDGE_ONLY").is_some() && !matches!(mode, BrushMode::Smudge { .. })
        {
            continue;
        }
        let eraser = std::env::var_os("DV_TEST_ERASER").is_some();
        let smudge_only = std::env::var_os("DV_SMUDGE_ONLY").is_some();
        let colored = std::env::var_os("DV_TEST_COLOR_BASE").is_some();
        if eraser && mode != BrushMode::Erase { continue; }
        let white = eraser || std::env::var_os("DV_TEST_WHITE").is_some();
        let pressure_base = std::env::var_os("DV_TEST_PRESSURE_BASE").is_some();
        if pressure_base && !eraser && mode != BrushMode::Paint && !smudge_only { continue; }
        if white && !eraser && mode != BrushMode::Paint {
            continue;
        }
        if std::env::var_os("DV_TEST_WET").is_some() && mode == BrushMode::Erase {
            continue;
        }
        let cold = std::env::var_os("DV_TEST_COLD").is_some();
        let executor = Arc::new(paint_gpu::Accelerated::new(if cold { "cpu" } else { "auto" }));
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
                        color: if eraser || colored { Pixel::from_straight([0.2,0.6,0.8,1.]).unwrap() } else { Pixel::WHITE },
                        ..Default::default()
                    },
                    InputPoint::new(4444., 3333., 1.),
                )
                .unwrap();
                doc.end_stroke().unwrap();
                if smudge_only && std::env::var_os("DV_TEST_RGBA_SMUDGE").is_some() {
                    doc.begin_stroke(Brush {
                        radius,
                        color: Pixel::from_straight([0.9,0.25,0.3,0.85]).unwrap(),
                        ..Default::default()
                    }, InputPoint::new(5060., 3530., 1.)).unwrap();
                    doc.end_stroke().unwrap();
                }
            }
            let startup = Instant::now();
            let gpu = if cold && !reference {
                let fresh = Arc::new(paint_gpu::Accelerated::new("auto"));
                eprintln!("fresh device={:?}", startup.elapsed());
                fresh
            } else {
                executor.clone()
            };
            if !reference {
                doc.set_compute_executor(gpu.clone()).unwrap();
            }
            let mut brush = BrushDefinition {
                airbrush: Airbrush::new(std::env::var_os("DV_TEST_AIRBRUSH").is_some(), 50.).unwrap(),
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
                    hardness: std::env::var("DV_TEST_HARDNESS").ok()
                        .and_then(|v| v.parse().ok()).unwrap_or(0.),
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
                brush.dynamics.pressure_opacity = std::env::var_os("DV_FLOW_ONLY").is_none();
                brush.tip.pressure_flow = std::env::var_os("DV_OPACITY_ONLY").is_none();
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
            let hardness = brush.tip.hardness;
            let diagonal = std::env::var_os("DV_TEST_DIAGONAL").is_some();
            let point = |i: i32, pressure| {
                if diagonal {
                    InputPoint::new(1014. + step_px * i as f64, 1030. + 94. * i as f64, pressure)
                } else {
                    InputPoint::new(4444. + step_px * i as f64, 3333., pressure)
                }
            };
            if !reference { eprintln!("device={} diameter={} colored={colored} hardness={hardness} diagonal={diagonal} pressure={pressure_base}",gpu.status(),radius*2.); }
            if let Ok(repeat) = std::env::var("DV_REPEAT_STROKE") {
                if reference { continue; }
                for i in 0..repeat.parse::<usize>().unwrap() {
                    if std::env::var_os("DV_ALTERNATE").is_some() {
                        brush.brush.mode = if i % 2 == 0 { BrushMode::Paint } else { BrushMode::Erase };
                        brush.airbrush = Airbrush::new(i % 2 == 1, 50.).unwrap();
                    }
                    let stats = gpu.readback_stats();
                    let t = Instant::now();
                    doc.begin_brush_stroke(brush.clone(), point(0, 1.)).unwrap();
                    let down = t.elapsed();
                    for step in 1..=12 {
                        doc.begin_stroke_input(point(step, [0.3,0.8,0.55,0.95][step as usize%4])).unwrap();
                        while doc.stroke_input_pending() {
                            doc.continue_stroke_page(InputScheduleBudget::default()).unwrap();
                        }
                    }
                    let moved = t.elapsed();
                    doc.end_stroke().unwrap();
                    let after = gpu.readback_stats();
                    eprintln!("pass {i} down={down:?} move={:?} end={:?} waits={} MiB={}",
                        (moved-down)/12, t.elapsed()-moved, after.0-stats.0,(after.1-stats.1)>>20);
                }
                return;
            }
            let first = point(0, 1.);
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
            if cold && !reference { eprintln!("device through first dab={:?}", startup.elapsed()); }
            advance(&mut doc, point(1, 1.));
            let elapsed = start.elapsed();
            let initial_uploads = gpu.material_uploads();
            let warm_batches = gpu.brush_stats().0;
            let before = gpu.readback_stats();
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
                    point(if diagonal { step+1 } else { 1+pos },
                        if pressure_base || smudge_only { [0.3,0.8,0.55,0.95][(step-1) as usize%4] } else { 1. }),
                );
                if !reference && t.elapsed().as_millis()>20 {eprintln!("slow step {step} {:?}",t.elapsed());}
                times.push(t.elapsed());
            }
            if !reference {
                let after = gpu.readback_stats();
                eprintln!("movement sync_waits={} bytes={} wait_ms={:.3}", after.0-before.0,
                    after.1-before.1,(after.2-before.2) as f64/1e6);
                if wet && std::env::var_os("DV_REQUIRE_RESIDENT_WET").is_some() {
                    assert!(gpu.brush_stats().0 > warm_batches, "wet GPU path inactive");
                    assert_eq!(after.0, before.0, "synchronous wet movement readback");
                    assert_eq!(after.1, before.1, "wet pages spilled during movement");
                }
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
            let finish_start=gpu.readback_stats();
            let finish=Instant::now();
            if wet && std::env::var_os("DV_TEST_ASYNC_END").is_some() {
                doc.begin_stroke_finish().unwrap();
                let mut pending = false;
                let (notify, ready) = std::sync::mpsc::channel();
                loop {
                    let sender = notify.clone();
                    let wake = Box::new(move || { let _ = sender.send(()); });
                    match doc.continue_stroke_page_with_wake(InputScheduleBudget::default(), Some(wake)).unwrap() {
                        paint_core::StrokePageResult::Pending => {
                            if doc.stroke_commit_pending() {
                                eprintln!("finish yielded after {:?}", finish.elapsed());
                                pending = true;
                                ready.recv_timeout(std::time::Duration::from_secs(10)).unwrap();
                            }
                        }
                        paint_core::StrokePageResult::StrokeComplete { changed, wet_ink } => {
                            assert!(changed && wet_ink.is_some());
                            assert!(reference || pending);
                            break;
                        }
                        _ => panic!("unexpected input completion"),
                    }
                }
            } else if wet {
                assert!(doc.end_wet_brush_stroke().unwrap().0);
            } else {
                assert!(doc.end_stroke().unwrap());
            }
            let finished=finish.elapsed();
            let stats=gpu.readback_stats();
            if !reference && wet && std::env::var_os("DV_REQUIRE_RESIDENT_WET").is_some() {
                assert!(stats.0-finish_start.0 <= 1, "extra wet commit sync");
            }
            eprintln!("finish={finished:?} cpu={reference} bytes={} waits={}",
                stats.1-finish_start.1,stats.0-finish_start.0);
            let read = Instant::now();
            let mut display = Vec::new();
            if wet && std::env::var_os("DV_REQUIRE_RESIDENT_WET").is_some() {
                let snapshot = doc.snapshot();
                let xs:Vec<u32> = (0..8888).step_by(19).collect();
                let ys:Vec<u32>=(2..6666).step_by(19).collect();
                snapshot.plan_sampled_rows(&xs,&ys);
                for y in ys {
                    display.extend(snapshot.read_sampled_row(&xs,y).unwrap());
                }
                if !reference {
                    eprintln!("sampled display rows={:?} bytes={}",read.elapsed(),gpu.readback_stats().1-stats.1);
                }
            }
            let point_start = Instant::now();
            let samples: Vec<_> = (if diagonal {0..6666} else {2000..4800})
                .step_by(64)
                .flat_map(|y| (if diagonal {0..8888} else {2800..6100}).step_by(64).map(move |x| (x, y)))
                .map(|(x, y)| doc.pixel(x, y))
                .collect();
            let read_time = read.elapsed();
            if !reference { eprintln!("point samples={:?}",point_start.elapsed()); }
            let sampled = gpu.readback_stats();
            if !reference {
                eprintln!("CPU sample demand bytes={} waits={}",sampled.1-stats.1,sampled.0-stats.0);
            }
            assert!(doc.undo().unwrap());
            assert!(doc.redo().unwrap());
            let restored: Vec<_> = (if diagonal {0..6666} else {2000..4800})
                .step_by(64)
                .flat_map(|y| (if diagonal {0..8888} else {2800..6100}).step_by(64).map(move |x| (x, y)))
                .map(|(x, y)| doc.pixel(x, y))
                .collect();
            assert_eq!(samples, restored);
            let mut samples = samples;
            samples.extend(display);
            if wet && std::env::var_os("DV_REQUIRE_RESIDENT_WET").is_some() {
                if !reference {
                    assert!(sampled.1-stats.1 < 64*1024*1024, "sparse reads expanded full pages");
                    assert_eq!(gpu.readback_stats().1,sampled.1,"redo refetched sampled pixels");
                }
                // Change zoom, then return to the original viewport without refetching.
                let snapshot = doc.snapshot();
                for step in [23, 29, 31, 37, 41, 19] {
                    let before = gpu.readback_stats();
                    let xs: Vec<u32> = (0..8888).step_by(step).collect();
                    let ys: Vec<u32> = (2..6666).step_by(step).collect();
                    snapshot.plan_sampled_rows(&xs, &ys);
                    for y in ys {
                        samples.extend(snapshot.read_sampled_row(&xs, y).unwrap());
                    }
                    if !reference {
                        let after = gpu.readback_stats();
                        let bytes = after.1 - before.1;
                        eprintln!("zoom step={step} bytes={bytes} waits={}", after.0-before.0);
                        assert!(bytes < 24*1024*1024, "zoom caused full-page promotion");
                        if step == 19 { assert_eq!(bytes, 0, "returning zoom refetched rows"); }
                    }
                }
                // Exercise both cached rows and full-page promotion away from tile origins.
                for i in 1..=48 {
                    let x=1014+140*i;
                    let y=1030+94*i;
                    samples.push(doc.pixel(x,y));
                    samples.push(doc.pixel(x+17,y/64*64+2));
                }
            }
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
                    if ((mode == BrushMode::Paint || eraser) && hardness <= 0.5) && std::env::var_os("DV_SOFT").is_some()
                        && std::env::var_os("DV_TEST_IMAGE_TIP").is_none() && std::env::var_os("DV_CHALK").is_none() && radius == 1000. && std::thread::available_parallelism().is_ok_and(|n| n.get() >= 4)
                    {
                        use paint_ops::Executor;
                        if pressure_base && gpu.scalar_stamp_capacity() >= 1024 {
                            assert!(warm_batches > 0 && batches > warm_batches && reused > 0);
                            assert_eq!(gpu.readback_stats().0 - sampled.0, 0, "undo/redo remapped sampled tiles");
                        } else {
                            assert_eq!(warm_batches, 0);
                            assert_eq!(batches, warm_batches);
                        }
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
