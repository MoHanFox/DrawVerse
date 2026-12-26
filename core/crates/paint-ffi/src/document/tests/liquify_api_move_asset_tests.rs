use super::*;

#[test]
fn actual_transform_asset_entry_diagnostic() {
    let Some(path) = std::env::var_os("DRAWVERSE_TRANSFORM_QUALITY_IMAGE") else {
        return;
    };
    let cancel = paint_task::CancellationToken::default();
    let mut doc = paint_io::load(std::path::Path::new(&path), &cancel).unwrap();
    let start = std::time::Instant::now();
    doc.begin_transform_layers_deferred(&[doc.active_layer()])
        .unwrap();
    let begun = start.elapsed();
    let source = doc.resident_preview().unwrap().source;
    let image = &source.image;
    let request = RenderRequest {
        region: Region {
            x: 0.,
            y: 0.,
            width: f64::from(image.width),
            height: f64::from(image.height),
        },
        width: image.width,
        height: image.height,
        format: PixelFormat::SrgbRgba8Premultiplied,
    };
    let frame = paint_render::render_native_preview(image, request, &cancel).unwrap();
    eprintln!(
        "BEGIN {begun:?} native {:?} layers {} qualified {}",
        start.elapsed() - begun,
        image.layers().len(),
        frame.is_some()
    );
    for layer in image.layers() {
        eprintln!("layer {:?} {:?}", layer.properties(), layer.appearance());
    }
    let start = std::time::Instant::now();
    let packet = transform_preview_assets(&source, 16384, 512 * 1024 * 1024).unwrap();
    eprintln!("packet {:?} bytes {}", start.elapsed(), packet.len());
    assert!(frame.is_some());
    doc.cancel_transform().unwrap();
}

#[test]
fn transform_texture_plan_uses_device_and_memory_instead_of_resolution_cutoffs() {
    let dimensions = [(12000, 8000), (1, 1), (1, 1)];
    assert_eq!(
        transform_texture_sizes(dimensions, 16384, 400 * 1024 * 1024).unwrap(),
        dimensions
    );
    let by_device = transform_texture_sizes(dimensions, 6000, 400 * 1024 * 1024).unwrap();
    assert_eq!(by_device[0], (6000, 4000)); // More than the renderer's per-chunk 16M.
    let by_memory = transform_texture_sizes(dimensions, 16384, 32 * 1024 * 1024).unwrap();
    assert!(by_memory[0].0 < 6000);
    let total = 24
        + by_memory
            .iter()
            .map(|&(w, h)| u64::from(w) * u64::from(h) * 4)
            .sum::<u64>();
    assert!(total <= 32 * 1024 * 1024);
    assert!(transform_texture_sizes(dimensions, 16384, 35).is_err());
}

#[test]
fn transform_texture_chunks_preserve_a_source_wider_than_renderer_limit() {
    use paint_core::*;
    let mut doc = Document::new(9000, 2).unwrap();
    doc.initialize_white_background().unwrap();
    doc.begin_transform_layers_deferred(&[doc.active_layer()])
        .unwrap();
    let source = doc.resident_preview().unwrap().source;
    let packet = transform_preview_assets(&source, 16384, 8 * 1024 * 1024).unwrap();
    let w = u32::from_le_bytes(packet[0..4].try_into().unwrap());
    let h = u32::from_le_bytes(packet[4..8].try_into().unwrap());
    assert_eq!((w, h), (source.image.width, source.image.height));
    assert!(w > 8192);
    for y in 0..h {
        for x in 0..w {
            let offset = 24 + ((y * w + x) * 4) as usize;
            assert_eq!(
                &packet[offset..offset + 4],
                &paint_render::display_pixel(source.image.pixel(x, y).components())
            );
        }
    }
    doc.cancel_transform().unwrap();
}

#[test]
fn transform_assets_keep_original_texels_and_legacy_packet_bound() {
    use paint_core::*;
    let mut doc = Document::new(4096, 32).unwrap();
    doc.initialize_white_background().unwrap();
    doc.begin_stroke(
        Brush {
            radius: 0.7,
            color: Pixel::from_straight([0.1, 0.3, 0.8, 1.]).unwrap(),
            ..Default::default()
        },
        InputPoint::new(1000.5, 8.5, 1.),
    )
    .unwrap();
    doc.end_stroke().unwrap();
    doc.begin_transform_layers_deferred(&[doc.active_layer()])
        .unwrap();
    let source = doc.resident_preview().unwrap().source;
    let bytes = transform_preview_assets(&source, 16384, 128 * 1024 * 1024).unwrap();
    let width = u32::from_le_bytes(bytes[0..4].try_into().unwrap());
    let height = u32::from_le_bytes(bytes[4..8].try_into().unwrap());
    assert_eq!((width, height), (source.image.width, source.image.height));
    assert!(width > 4096); // Includes original transparent guard texels.
    for y in 0..height {
        for x in 0..width {
            let at = 24 + ((y * width + x) * 4) as usize;
            let expected = paint_render::display_pixel(source.image.pixel(x, y).components());
            for (actual, expected) in bytes[at..at + 4].iter().zip(expected) {
                assert!(actual.abs_diff(expected) <= 1, "texel {x},{y}");
            }
        }
    }
    // Empty split remains transparent, and opt-in does not change kind1.
    assert_eq!(
        &bytes[8..24],
        &[1, 0, 0, 0, 1, 0, 0, 0, 1, 0, 0, 0, 1, 0, 0, 0]
    );
    let legacy = preview_assets(&source).unwrap();
    assert_eq!(u32::from_le_bytes(legacy[0..4].try_into().unwrap()), 2048);
    doc.cancel_transform().unwrap();
}

#[test]
fn move_assets_keep_viewport_density_and_match_proxy_centres() {
    use paint_core::*;
    let mut doc = Document::new(720, 480).unwrap();
    doc.initialize_white_background().unwrap();
    let id = doc.add_layer("moving").unwrap();
    doc.begin_stroke(
        Brush {
            radius: 80.,
            color: Pixel::from_straight([0.8, 0.2, 0.4, 0.6]).unwrap(),
            ..Default::default()
        },
        InputPoint::new(25., 30., 1.),
    )
    .unwrap();
    doc.end_stroke().unwrap();
    doc.add_mask(id).unwrap();
    doc.begin_stroke(
        Brush {
            radius: 20.,
            color: Pixel::from_straight([0., 0., 0., 0.7]).unwrap(),
            ..Default::default()
        },
        InputPoint::new(30., 35., 1.),
    )
    .unwrap();
    doc.end_stroke().unwrap();
    doc.group_layer(id, "group").unwrap();
    let depth = doc.history_depth();
    doc.begin_layer_move(id, true).unwrap();
    let source = doc.resident_preview().unwrap().source;
    assert!(source.bounds[0] < 0 && source.bounds[1] < 0);
    for scale in [1., 0.25] {
        let bytes = move_preview_assets(&source, scale).unwrap();
        let mut offset = 24;
        for (i, image) in [&source.image, &source.below, &source.above]
            .into_iter()
            .enumerate()
        {
            let effective_scale = scale.min(
                f64::from(paint_render::MOVE_PREVIEW_MAX_EDGE)
                    / f64::from(image.width.max(image.height)),
            );
            let width = u32::from_le_bytes(bytes[i * 8..i * 8 + 4].try_into().unwrap());
            let height = u32::from_le_bytes(bytes[i * 8 + 4..i * 8 + 8].try_into().unwrap());
            if image.visible_pixel_layers().is_empty() {
                assert_eq!((width, height), (1, 1));
                assert_eq!(&bytes[offset..offset + 4], &[0; 4]);
            } else {
                assert_eq!(
                    (width, height),
                    (
                        (f64::from(image.width) * effective_scale).ceil() as u32,
                        (f64::from(image.height) * effective_scale).ceil() as u32
                    )
                );
                for y in (0..height).step_by(7) {
                    for x in (0..width).step_by(11) {
                        let at = offset + ((y * width + x) * 4) as usize;
                        for (actual, expected) in
                            bytes[at..at + 4].iter().zip(paint_render::display_pixel(
                                image
                                    .pixel(
                                        ((f64::from(x) + 0.5) * f64::from(image.width)
                                            / f64::from(width))
                                            as u32,
                                        ((f64::from(y) + 0.5) * f64::from(image.height)
                                            / f64::from(height))
                                            as u32,
                                    )
                                    .components(),
                            ))
                        {
                            assert!(actual.abs_diff(expected) <= 1);
                        }
                    }
                }
            }
            offset += (width * height * 4) as usize;
        }
        assert_eq!(offset, bytes.len());
    }
    // Other tools retain full ordinary LOD proxy encoding, including empty splits.
    let ordinary = preview_assets(&source).unwrap();
    assert_eq!(
        u32::from_le_bytes(ordinary[16..20].try_into().unwrap()),
        720
    );
    doc.cancel_layer_move().unwrap();
    assert_eq!(doc.history_depth(), depth);
}

#[test]
#[ignore = "manual first move asset workload; excludes document creation and Qt"]
fn first_move_asset_workload() {
    use paint_core::*;
    let mut doc = Document::new(3840, 2160).unwrap();
    doc.initialize_white_background().unwrap();
    let id = doc.add_layer("moving").unwrap();
    doc.bucket_fill(BucketFill {
        x: 0,
        y: 0,
        color: Pixel::from_straight([0.8, 0.2, 0.4, 0.7]).unwrap(),
        opacity: 1.,
        tolerance: 0,
        antialias: false,
        contiguous: true,
        all_layers: false,
    })
    .unwrap();
    doc.add_mask(id).unwrap();
    doc.begin_stroke(
        Brush {
            radius: 300.,
            color: Pixel::from_straight([0., 0., 0., 1.]).unwrap(),
            ..Default::default()
        },
        InputPoint::new(1500., 1000., 1.),
    )
    .unwrap();
    doc.end_stroke().unwrap();
    doc.group_layer(id, "group").unwrap();
    for _ in 0..3 {
        doc.begin_layer_move(id, true).unwrap();
        let preview = doc.resident_preview().unwrap();
        let start = std::time::Instant::now();
        let bytes = move_preview_assets(&preview.source, 1024. / 3840.).unwrap();
        println!(
            "4K move first static assets {:.3}ms bytes={}",
            start.elapsed().as_secs_f64() * 1000.,
            bytes.len()
        );
        std::hint::black_box(bytes);
        doc.cancel_layer_move().unwrap();
    }
}
