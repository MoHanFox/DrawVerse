use paint_core::{Adjustment, BlendMode, Brush, Document, InputPoint, LayerAppearance};
use paint_io::{ExportOptions, Format, load_with_format, save};
use paint_task::CancellationToken;

#[test]
fn layered_psd_roundtrip() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("test.psd");
    let token = CancellationToken::default();
    let mut doc = Document::new(97, 81).unwrap();
    let id = doc.active_layer();
    doc.begin_stroke(Brush::default(), InputPoint::new(23., 21., 1.))
        .unwrap();
    doc.end_stroke().unwrap();
    let mut a = LayerAppearance {
        blend: BlendMode::Multiply,
        fill: 0.6,
        ..Default::default()
    };
    a.advanced[1] = u32::from_le_bytes([5, 10, 18, 9]);
    doc.set_layer_appearance(id, a).unwrap();
    doc.group_layer(id, "画组").unwrap();
    let lut = (0..=4096)
        .map(|i| {
            let x = i as f32 / 4096.;
            [x, x, x, 1.]
        })
        .collect();
    doc.set_filter_layer(
        0,
        0,
        Adjustment {
            kind: 1,
            parameters: [0.; 4],
            lut,
        },
        r#"{"levels":[0,255,1,0,255]}"#.into(),
        "Levels".into(),
    )
    .unwrap();
    let options = ExportOptions {
        format: Format::Psd,
        quality: 95,
        background: [1.; 3],
    };
    for pass in 0..2 {
        save(&path, &doc.snapshot(), doc.active_layer(), options, &token).unwrap();
        if pass == 1 {
            // Ignore DrawVerse's private adjustment controls. Read the native PSD block.
            let mut data = std::fs::read(&path).unwrap();
            let at = data.windows(8).position(|s| s == b"8BIMdvAd").unwrap();
            data[at + 4..at + 8].copy_from_slice(b"test");
            std::fs::write(&path, data).unwrap();
        }
        let (loaded, format) = load_with_format(&path, &token).unwrap();
        assert_eq!(format, Format::Psd);
        let l = loaded.layers();
        assert_eq!(l.len(), 4);
        assert_eq!(l[0].parent_id(), l[1].id());
        assert_eq!(l[1].name(), "画组");
        assert_eq!(l[0].appearance().advanced, a.advanced);
        assert_eq!(l[0].appearance().blend, a.blend);
        assert!(l[2].is_mask());
        assert_eq!(l[3].adjustment_filter().unwrap().kind, 1);
        assert!(l[0].pixel(23, 21).alpha() > 0.);
        doc = loaded;
    }
}
