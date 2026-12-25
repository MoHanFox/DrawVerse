use paint_core::*;
use paint_io::{load, save, ExportOptions, Format};
use paint_task::CancellationToken;
use std::io::{Read, Write};
fn options(format: Format) -> ExportOptions {
    ExportOptions {
        format,
        quality: 100,
        background: [1.; 3],
    }
}
fn paint(d: &mut Document, c: [f32; 4], radius: f32) {
    d.begin_stroke(
        Brush {
            radius,
            color: Pixel::from_straight(c).unwrap(),
            ..Default::default()
        },
        InputPoint::new(32., 32., 1.),
    )
    .unwrap();
    d.end_stroke().unwrap();
}
#[test]
fn clipping_ora_roundtrip_retains_editable_chain_and_flat_exports() {
    let temp = tempfile::tempdir().unwrap();
    let token = CancellationToken::default();
    let mut d = Document::new(64, 64).unwrap();
    paint(&mut d, [0., 1., 0., 0.5], 15.);
    let group = d.group_layer(1, "base").unwrap();
    let mask = d.add_mask(group).unwrap();
    paint(&mut d, [0., 0., 0., 1.], 5.);
    d.set_active_layer(group).unwrap();
    d.add_layer("top").unwrap();
    paint(&mut d, [1., 0., 0., 1.], 30.);
    let top = d.active_layer();
    d.set_layer_clipping(top, true).unwrap();
    let path = temp.path().join("clip.ora");
    save(
        &path,
        &d.snapshot(),
        top,
        options(Format::OpenRaster),
        &token,
    )
    .unwrap();
    let mut restored = load(&path, &token).unwrap();
    assert!(restored
        .layer(restored.active_layer())
        .unwrap()
        .is_clipped());
    assert_eq!(restored.layers().iter().filter(|l| l.is_mask()).count(), 1);
    for y in 0..64 {
        for x in 0..64 {
            for (a, b) in d
                .pixel(x, y)
                .components()
                .into_iter()
                .zip(restored.pixel(x, y).components())
            {
                assert!((a - b).abs() < 0.006);
            }
        }
    }
    restored
        .set_layer_clipping(restored.active_layer(), false)
        .unwrap();
    assert!(restored.pixel(5, 32).alpha() > 0.);
    restored.undo().unwrap();
    assert_eq!(restored.pixel(5, 32).alpha(), 0.);
    for format in [Format::Png, Format::WebP, Format::Jpeg] {
        let path = temp.path().join(format!("flat.{format:?}"));
        save(&path, &d.snapshot(), mask, options(format), &token).unwrap();
        let image = load(&path, &token).unwrap();
        assert_eq!(
            image.pixel(32, 32).alpha(),
            if format == Format::Jpeg { 1. } else { 0. }
        );
    }
}
#[test]
fn v2_masks_remain_readable_and_invalid_clipping_metadata_is_rejected() {
    let temp = tempfile::tempdir().unwrap();
    let token = CancellationToken::default();
    let mut d = Document::new(64, 64).unwrap();
    d.initialize_white_background().unwrap();
    d.add_mask(1).unwrap();
    let good = temp.path().join("good.ora");
    save(
        &good,
        &d.snapshot(),
        d.active_layer(),
        options(Format::OpenRaster),
        &token,
    )
    .unwrap();
    let mut zip = zip::ZipArchive::new(std::fs::File::open(&good).unwrap()).unwrap();
    let mut entries = Vec::new();
    for i in 0..zip.len() {
        let mut f = zip.by_index(i).unwrap();
        let mut data = Vec::new();
        f.read_to_end(&mut data).unwrap();
        entries.push((f.name().unwrap().into_owned(), data));
    }
    for case in 0..3 {
        let path = temp.path().join(format!("case{case}.ora"));
        let mut out = zip::ZipWriter::new(std::fs::File::create(&path).unwrap());
        for (name, bytes) in &entries {
            out.start_file(
                name,
                zip::write::SimpleFileOptions::default()
                    .compression_method(zip::CompressionMethod::Stored),
            )
            .unwrap();
            let data = if name == "drawverse/stack.xml" {
                let s = String::from_utf8(bytes.clone()).unwrap();
                match case {
                    0 => s
                        .replace("dv:version=\"4\"", "dv:version=\"2\"")
                        .replace(
                            &format!(" dv:selection=\"{}\"", d.selection().to_text()),
                            "",
                        )
                        .replace(" dv:clipped=\"0\"", ""),
                    1 => s.replace("dv:clipped=\"0\"", "dv:clipped=\"2\""),
                    _ => s
                        .replace("dv:mask=\"1\"", "dv:mask=\"1\" dv:clipped=\"1\"")
                        .replace(" dv:clipped=\"0\"", ""),
                }
                .into_bytes()
            } else {
                bytes.clone()
            };
            out.write_all(&data).unwrap();
        }
        out.finish().unwrap();
        if case == 0 {
            let old = load(&path, &token).unwrap();
            assert_eq!(
                old.layers().iter().filter(|layer| layer.is_mask()).count(),
                1
            );
            assert!(!old.selection().enabled());
        } else {
            assert!(load(&path, &token).is_err());
        }
    }
}

#[test]
fn blend_ranges_undo_group_and_reopen() {
    let mut d=Document::new(64,64).unwrap();
    paint(&mut d,[0.,0.,1.,1.],30.);
    let top=d.add_layer("red").unwrap();
    paint(&mut d,[1.,0.,0.,1.],30.);
    let group=d.group_layer(top,"group").unwrap();
    let before=d.snapshot().pixel(32,32);
    let mut ranges=[0;9];
    ranges[1]=200 | (220<<8);
    d.set_blending(group,BlendMode::Normal,0.75,0.8,ranges).unwrap();
    let after=d.snapshot().pixel(32,32);
    assert_ne!(before,after);
    assert!(d.undo().unwrap());
    assert_eq!(d.snapshot().pixel(32,32),before);
    assert!(d.redo().unwrap());
    assert_eq!(d.snapshot().pixel(32,32),after);
    let temp=tempfile::tempdir().unwrap();
    let path=temp.path().join("ranges.ora");
    let token=CancellationToken::default();
    save(&path,&d.snapshot(),group,options(Format::OpenRaster),&token).unwrap();
    let reopened=load(&path,&token).unwrap();
    assert_eq!(reopened.layer(reopened.active_layer()).unwrap().appearance().advanced,ranges);
    assert_eq!(reopened.snapshot().pixel(32,32),after);
}

#[test]
fn adjustment_layer_mask_chain_and_history_survive_ora() {
    let temp = tempfile::tempdir().unwrap();
    let token = CancellationToken::default();
    let mut d = Document::new(64, 64).unwrap();
    paint(&mut d, [0.,1.,0.,1.], 24.);
    let base=d.active_layer();
    let existing=d.add_layer("clipped").unwrap();
    paint(&mut d,[1.,0.,0.,1.],16.);
    d.set_layer_clipping(existing,true).unwrap();
    let above=d.add_layer("above").unwrap();
    d.set_layer_clipping(above,false).unwrap();
    let settings=Adjustment {
        kind:0,parameters:[0.;4],lut:vec![[0.,0.,1.,1.];4097],
    };
    d.set_filter_layer(0,base,settings.clone(),"{}".into(),"Curves".into()).unwrap();
    let filter=d.active_layer();
    let mask=d.mask_for(filter).unwrap().id();
    assert_eq!(d.layers().iter().map(|l|l.id()).collect::<Vec<_>>(),[base,existing,mask,filter,above]);
    assert_eq!(d.pixel(32,32).components(),[0.,0.,1.,1.]);
    d.undo().unwrap();
    assert_eq!(d.pixel(32,32).components(),[1.,0.,0.,1.]);
    d.redo().unwrap();
    d.set_active_layer(mask).unwrap();
    paint(&mut d,[0.,0.,0.,1.],5.);
    assert_eq!(d.pixel(32,32).components(),[1.,0.,0.,1.]);
    assert_eq!(d.pixel(42,32).components(),[0.,0.,1.,1.]);
    let path=temp.path().join("filter.ora");
    save(&path,&d.snapshot(),filter,options(Format::OpenRaster),&token).unwrap();
    let mut restored=load(&path,&token).unwrap();
    assert_eq!(restored.active_layer(),filter);
    assert_eq!(restored.layer(filter).unwrap().filter_controls(),"{}");
    assert_eq!(restored.pixel(32,32),d.pixel(32,32));
    assert_eq!(restored.pixel(42,32),d.pixel(42,32));
    restored.set_filter_layer(0,0,settings,"{}".into(),"Curves".into()).unwrap();
    assert_eq!(restored.layers().last().unwrap().id(),restored.active_layer());
    assert_eq!(restored.pixel(32,32).components(),[0.,0.,1.,1.]);
}
