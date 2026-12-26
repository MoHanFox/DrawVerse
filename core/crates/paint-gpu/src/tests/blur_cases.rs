#[test]
fn blur_device_passes() {
    let gpu = Gpu::open("auto").unwrap();
    for passes in [1, 3, 0] {
        let segments: &[paint_ops::BlurSegment] = if passes == 0 {
            &[([0., 128.5], [256., 128.5], 1.)]
        } else {
            &[]
        };
        let b = BlurBlock {
            radius: 9,
            side: 256,
            origin: [-9, -9],
            dims: [256, 256],
            passes,
            segments,
            effect: None,
        };
        let src = vec![[0.25, 0., 0., 1.]; 274 * 274];
        let out = gpu.run_blur(&src, &b).unwrap();
        assert!(out.iter().all(|p| *p == src[0]));
        let edge: Vec<Rgba> = (0..274 * 274)
            .map(|i| if i % 274 < 137 { [0.; 4] } else { [1.; 4] })
            .collect();
        let out = gpu.run_blur(&edge, &b).unwrap();
        let row = &out[128 * 256..129 * 256];
        assert_eq!(row[0], [0.; 4]);
        assert_eq!(row[255], [1.; 4]);
        assert!(row[127][3] > 0. && row[128][3] < 1.);
        if passes > 0 {
            assert!((row[127][3] + row[128][3] - 1.).abs() < 1e-5);
        }
        if passes == 1 || passes == 0 {
            assert!((row[127][3] - 9. / 19.).abs() < 1e-6);
        }
    }
}

#[test]
fn effects_device_matches_cpu() {
    use paint_core::{Adjustment, Document};
    let gpu = std::sync::Arc::new(Gpu::open("auto").unwrap());
    let mut cpu = Document::new(533, 83).unwrap();
    cpu.initialize_white_background().unwrap();
    let mut accelerated = Document::new(533, 83).unwrap();
    accelerated.initialize_white_background().unwrap();
    accelerated.set_compute_executor(gpu.clone()).unwrap();
    for (kind, amount, mode, color) in [
        (8, 65, 0, 1),
        (8, 21, 1, 0),
        (8, 40, 2, 1),
        (7, 55, 0, 0),
        (9, 5, 0, 0),
        (9, 19, 0, 0),
        (9, 256, 0, 0),
        (10, 72, 0, 0),
        (3, 179, 0, -1),
    ] {
        let s = Adjustment {
            kind,
            parameters: [amount as f32, mode as f32, color as f32, 0.],
            lut: vec![],
        };
        let before = gpu.submissions();
        for d in [&mut cpu, &mut accelerated] {
            d.begin_adjustment(kind).unwrap();
            d.update_adjustment(&s).unwrap();
        }
        assert!(gpu.submissions() > before, "GPU fallback: {kind}");
        let mut error = 0.0f64;
        for y in 0..83 {
            for x in 0..533 {
                let a = cpu.pixel(x, y).components();
                let b = accelerated.pixel(x, y).components();
                for c in 0..4 {
                    if kind == 3 {
                        // Rounding at a texel boundary can change an individual tap.
                        error += (a[c] - b[c]).abs() as f64;
                        continue;
                    }
                    assert!(
                        (a[c] - b[c]).abs() < 2e-5,
                        "kind {kind} at {x} {y}: {a:?} vs {b:?}"
                    );
                }
            }
        }
        assert!(error / (533. * 83. * 4.) < 0.0001, "frost error {error}");
        for d in [&mut cpu, &mut accelerated] {
            d.finish_adjustment(kind == 8 && mode == 0).unwrap();
        }
    }
}
