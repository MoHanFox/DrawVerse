use super::*;
#[test]
fn native_dual_color_preparation_capture_and_package_entry() {
    for enabled in [false, true] {
        let color = paint_core::DualColor::new(
            enabled,
            true,
            true,
            paint_core::DualColorOrder::SecondBehind,
            paint_core::BlendMode::Normal,
            paint_core::BlendMode::Normal,
        )
        .unwrap();
        let mut catalog = BrushCatalog::default();
        let mut settings = catalog.selected().settings().clone();
        settings.dual = paint_core::DualBrush::new(
            true,
            paint_core::DualMode::Multiply,
            paint_core::SecondaryTip::default(),
        )
        .with_color(color);
        catalog.edit("round-pressure", settings).unwrap();
        let library = PreparedCatalog::new(BrushCatalog::default());
        let sequence = library
            .submit(
                String::from_utf8(paint_io::brush_state::encode(&catalog).unwrap()).unwrap(),
            )
            .unwrap();
        let captured = library.ticket(sequence).unwrap().wait().unwrap();
        assert_eq!(captured.selected().settings().dual.color(), color);
        library
            .mutate(|c| {
                let mut s = c.selected().settings().clone();
                s.dual = Default::default();
                c.edit("round-pressure", s)?;
                Ok(())
            })
            .unwrap();
        assert_eq!(captured.selected().settings().dual.color(), color);
        assert!(library
            .current()
            .unwrap()
            .selected()
            .settings()
            .dual
            .is_default());
        let base = texture_bundle(false, false);
        let mut package = base.package.clone();
        package.brushes[0].dual_brush = Some(
            paint_io::brush_dual::DualParameters::from_core(
                &catalog.selected().settings().dual,
            )
            .unwrap(),
        );
        package.brushes[0].behavior_version = 13;
        package.brushes[0]
            .required_capabilities
            .extend(["dual-cover".into(), "dual-color-stroke".into()]);
        let bundle = paint_io::vbr_image::ImageBundle::new(
            package,
            base.assets()
                .iter()
                .map(|(id, a)| (id.clone(), a.bytes().to_vec()))
                .collect(),
            &paint_task::CancellationToken::default(),
        )
        .unwrap();
        let resources = tempfile::tempdir().unwrap();
        library.bind_resources(resources.path().into()).unwrap();
        library.import_bundle(&bundle).unwrap();
        let temp = tempfile::tempdir().unwrap();
        let path = temp.path().join("dual-color.vbr");
        std::fs::write(&path, b"keep").unwrap();
        let path_bytes = path.to_str().unwrap().as_bytes();
        let json = bundle.package.to_json().unwrap();
        let mut handle = std::ptr::null_mut();
        unsafe {
            assert_eq!(crate::paint_brush_library_create(0, &mut handle), PAINT_OK);
            let directory = resources.path().to_str().unwrap().as_bytes();
            assert_eq!(
                crate::paint_brush_library_bind_resources(
                    handle,
                    directory.as_ptr(),
                    directory.len() as u64
                ),
                PAINT_OK
            );
            assert_eq!(
                crate::paint_brush_library_package_write(
                    handle,
                    path_bytes.as_ptr(),
                    path_bytes.len() as u64,
                    json.as_ptr(),
                    json.len() as u64
                ),
                PAINT_OK
            );
            let reopened =
                paint_io::vbr_image::load(&path, &paint_task::CancellationToken::default())
                    .unwrap();
            assert_eq!(reopened.definition(0).unwrap().dual.color(), color);
            assert_eq!(crate::paint_brush_library_destroy(&mut handle), PAINT_OK);
        }
    }
}
#[test]
fn native_relative_sizing_preparation_capture_and_package_entry() {
    for enabled in [false, true] {
        for sizing in [
            paint_core::DualSizing::new(
                paint_core::DualSizeMode::Relative,
                8.,
                paint_core::DualWidthRule::FixedWidth,
            )
            .unwrap(),
            paint_core::DualSizing::new_ratio(
                paint_core::DualSizeMode::Relative,
                0.375,
                paint_core::DualWidthRule::FixedWidth,
            )
            .unwrap(),
        ] {
            let mut catalog = BrushCatalog::default();
            let mut settings = catalog.selected().settings().clone();
            settings.dual = paint_core::DualBrush::new(
                enabled,
                paint_core::DualMode::Multiply,
                paint_core::SecondaryTip::default(),
            )
            .with_sizing(sizing);
            catalog.edit("round-pressure", settings).unwrap();
            let directory = tempfile::tempdir().unwrap();
            let library = PreparedCatalog::new(BrushCatalog::default());
            library.bind_resources(directory.path().into()).unwrap();
            let sequence = library
                .submit(
                    String::from_utf8(paint_io::brush_state::encode(&catalog).unwrap())
                        .unwrap(),
                )
                .unwrap();
            let captured = library.ticket(sequence).unwrap().wait().unwrap();
            assert_eq!(captured.selected().settings().dual.sizing(), sizing);
            assert_eq!(
                library
                    .current()
                    .unwrap()
                    .selected()
                    .settings()
                    .dual
                    .sizing(),
                sizing
            );
            library
                .mutate(|c| {
                    let mut s = c.selected().settings().clone();
                    s.dual = Default::default();
                    c.edit("round-pressure", s)?;
                    Ok(())
                })
                .unwrap();
            assert_eq!(captured.selected().settings().dual.sizing(), sizing);
            assert!(library
                .current()
                .unwrap()
                .selected()
                .settings()
                .dual
                .is_default());
            let base = texture_bundle(false, false);
            let mut package = base.package.clone();
            package.brushes[0].dual_brush = Some(
                paint_io::brush_dual::DualParameters::from_core(
                    &catalog.selected().settings().dual,
                )
                .unwrap(),
            );
            package.brushes[0].behavior_version = if sizing.diameter_ratio().is_some() {
                30
            } else {
                12
            };
            if sizing.diameter_ratio().is_some() {
                package.brushes[0]
                    .required_capabilities
                    .push("dual-size-ratio".into());
            }
            package.brushes[0]
                .required_capabilities
                .extend(["dual-cover".into(), "dual-relative-size".into()]);
            let bundle = paint_io::vbr_image::ImageBundle::new(
                package,
                base.assets()
                    .iter()
                    .map(|(id, a)| (id.clone(), a.bytes().to_vec()))
                    .collect(),
                &paint_task::CancellationToken::default(),
            )
            .unwrap();
            library.import_bundle(&bundle).unwrap();
            let temp = tempfile::tempdir().unwrap();
            let path = temp.path().join("sizing.vbr");
            std::fs::write(&path, b"keep").unwrap();
            let path_bytes = path.to_str().unwrap().as_bytes();
            let json = bundle.package.to_json().unwrap();
            let mut handle = std::ptr::null_mut();
            unsafe {
                assert_eq!(crate::paint_brush_library_create(0, &mut handle), PAINT_OK);
                let resource_path = directory.path().to_str().unwrap().as_bytes();
                assert_eq!(
                    crate::paint_brush_library_bind_resources(
                        handle,
                        resource_path.as_ptr(),
                        resource_path.len() as u64
                    ),
                    PAINT_OK
                );
                assert_eq!(
                    crate::paint_brush_library_package_write(
                        handle,
                        path_bytes.as_ptr(),
                        path_bytes.len() as u64,
                        json.as_ptr(),
                        json.len() as u64
                    ),
                    PAINT_OK
                );
                let reopened =
                    paint_io::vbr_image::load(&path, &paint_task::CancellationToken::default())
                        .unwrap();
                assert_eq!(reopened.definition(0).unwrap().dual.sizing(), sizing);
                assert_eq!(crate::paint_brush_library_destroy(&mut handle), PAINT_OK);
            }
        }
    }
}
#[test]
fn wet_native_resource_opt_in_keeps_shared_image_and_full_state() {
    let mut bundle = texture_bundle(true, true);
    let wet =
        paint_core::WetSettings::new(true, false, false, false, paint_core::WetMix::default());
    bundle.package.brushes[0].wet_mix =
        Some(paint_io::brush_wet::WetParameters::from_core(wet));
    bundle.package.brushes[0].behavior_version = 14;
    bundle.package.brushes[0]
        .required_capabilities
        .push("wet-mix".into());
    let definition = bundle.definition(0).unwrap();
    let token = paint_task::CancellationToken::default();
    let temp = tempfile::tempdir().unwrap();
    let path = temp.path().join("wet-image.vbr");
    paint_io::vbr_image::save(&path, &bundle, &token).unwrap();
    let root = temp.path().join("resources");
    let root_bytes = root.to_str().unwrap().as_bytes();
    let path_bytes = path.to_str().unwrap().as_bytes();
    let mut handle = std::ptr::null_mut();
    unsafe {
        assert_eq!(crate::paint_brush_library_create(0, &mut handle), PAINT_OK);
        assert_eq!(
            crate::paint_brush_library_bind_resources(
                handle,
                root_bytes.as_ptr(),
                root_bytes.len() as u64
            ),
            PAINT_OK
        );
        let mut needed = 0;
        assert_eq!(
            crate::paint_brush_library_package_read_wet(
                handle,
                path_bytes.as_ptr(),
                path_bytes.len() as u64,
                std::ptr::null_mut(),
                0,
                &mut needed
            ),
            PAINT_BUFFER_TOO_SMALL
        );
        let mut json = vec![0; needed as usize];
        assert_eq!(
            crate::paint_brush_library_package_read_wet(
                handle,
                path_bytes.as_ptr(),
                path_bytes.len() as u64,
                json.as_mut_ptr(),
                json.len() as u64,
                &mut needed
            ),
            PAINT_OK
        );
        let library = crate::runtime::registry()
            .unwrap()
            .brush_library(handle)
            .unwrap();
        let mut settings = library.current().unwrap().selected().settings().clone();
        settings.wet = wet;
        settings.mask = definition.mask.clone();
        settings.texture = definition.texture.clone();
        let mut catalog = BrushCatalog::default();
        catalog.edit("round-pressure", settings).unwrap();
        let state = paint_io::brush_state::encode(&catalog).unwrap();
        let mut sequence = 0;
        assert_eq!(
            crate::paint_brush_library_prepare_state_wet(
                handle,
                state.as_ptr(),
                state.len() as u64,
                &mut sequence
            ),
            PAINT_OK
        );
        let captured = library.ticket(sequence).unwrap().wait().unwrap();
        let preset = captured.selected();
        assert_eq!(preset.settings().wet, wet);
        assert_eq!(
            preset.settings().mask.as_ref().unwrap().resource_id(),
            definition.mask.as_ref().unwrap().resource_id()
        );
        assert!(Arc::ptr_eq(
            preset.settings().mask.as_ref().unwrap(),
            preset.settings().texture.resource().unwrap().source()
        ));
        assert_eq!(paint_io::brush_state::encode(&captured).unwrap(), state);
        assert_eq!(crate::paint_brush_library_destroy(&mut handle), PAINT_OK);
        assert!(paint_core::BrushProgram::compile(preset.settings().definition()).is_ok());
    }
}
#[test]
fn old_native_entries_reject_wet_without_publishing_or_writing() {
    for enabled in [false, true] {
        let wet = paint_core::WetSettings::new(
            enabled,
            true,
            false,
            false,
            paint_core::WetMix::default(),
        );
        let mut catalog = BrushCatalog::default();
        let mut settings = catalog.selected().settings().clone();
        settings.wet = wet;
        catalog.edit("round-pressure", settings).unwrap();
        let library = PreparedCatalog::new(BrushCatalog::default());
        let before = paint_io::brush_state::encode(&library.current().unwrap()).unwrap();
        let sequence = library
            .submit(
                String::from_utf8(paint_io::brush_state::encode(&catalog).unwrap()).unwrap(),
            )
            .unwrap();
        assert_eq!(
            library.ticket(sequence).unwrap().wait().unwrap_err().status,
            PAINT_UNSUPPORTED
        );
        assert_eq!(
            paint_io::brush_state::encode(&library.current().unwrap()).unwrap(),
            before
        );
        let mut package = texture_bundle(false, false).package;
        package.brushes[0].texture = None;
        package.brushes[0]
            .required_capabilities
            .retain(|c| c != "texture-cover");
        package.brushes[0].wet_mix = Some(paint_io::brush_wet::WetParameters::from_core(wet));
        package.brushes[0]
            .required_capabilities
            .push("wet-mix".into());
        package.brushes[0].behavior_version = 14;
        let token = paint_task::CancellationToken::default();
        let bundle = paint_io::vbr_image::ImageBundle::new(
            package,
            std::collections::BTreeMap::new(),
            &token,
        )
        .unwrap();
        let temp = tempfile::tempdir().unwrap();
        let path = temp.path().join("wet.vbr");
        paint_io::vbr_image::save(&path, &bundle, &token).unwrap();
        let file_before = std::fs::read(&path).unwrap();
        let path_bytes = path.to_str().unwrap().as_bytes();
        let json = bundle.package.to_json().unwrap();
        let mut handle = std::ptr::null_mut();
        unsafe {
            assert_eq!(crate::paint_brush_library_create(0, &mut handle), PAINT_OK);
            let mut required = 99;
            assert_eq!(
                crate::paint_brush_library_package_read(
                    handle,
                    path_bytes.as_ptr(),
                    path_bytes.len() as u64,
                    std::ptr::null_mut(),
                    0,
                    &mut required
                ),
                PAINT_UNSUPPORTED
            );
            assert_eq!(required, 0);
            assert_eq!(
                crate::paint_brush_library_package_write(
                    handle,
                    path_bytes.as_ptr(),
                    path_bytes.len() as u64,
                    json.as_ptr(),
                    json.len() as u64
                ),
                PAINT_UNSUPPORTED
            );
            assert_eq!(
                crate::paint_brush_package_write(
                    path_bytes.as_ptr(),
                    path_bytes.len() as u64,
                    json.as_ptr(),
                    json.len() as u64
                ),
                PAINT_UNSUPPORTED
            );
            assert_eq!(std::fs::read(&path).unwrap(), file_before);
            assert_eq!(crate::paint_brush_library_destroy(&mut handle), PAINT_OK);
        }
    }
}
#[test]
fn old_native_entries_reject_taper_without_publishing_or_writing() {
    use paint_core::{PressureControl, StrokeTaper, TaperEnd};
    for enabled in [false, true] {
        let taper = StrokeTaper::new(
            enabled,
            TaperEnd::new(9., PressureControl::default(), PressureControl::default()).unwrap(),
            TaperEnd::default(),
        );
        let mut catalog = BrushCatalog::default();
        let mut settings = catalog.selected().settings().clone();
        settings.taper = taper.clone();
        catalog.edit("round-pressure", settings).unwrap();
        let library = PreparedCatalog::new(BrushCatalog::default());
        let before = paint_io::brush_state::encode(&library.current().unwrap()).unwrap();
        let json = String::from_utf8(paint_io::brush_state::encode(&catalog).unwrap()).unwrap();
        for wet in [false, true] {
            let sequence = if wet {
                library.submit_wet(json.clone())
            } else {
                library.submit(json.clone())
            }
            .unwrap();
            assert_eq!(
                library.ticket(sequence).unwrap().wait().unwrap_err().status,
                PAINT_UNSUPPORTED
            );
            assert_eq!(
                paint_io::brush_state::encode(&library.current().unwrap()).unwrap(),
                before
            );
        }
        let mut package = texture_bundle(false, false).package;
        package.brushes[0].texture = None;
        package.brushes[0]
            .required_capabilities
            .retain(|c| c != "texture-cover");
        package.brushes[0].stroke_taper =
            Some(paint_io::brush_taper::TaperParameters::from_core(&taper));
        package.brushes[0]
            .required_capabilities
            .push("stroke-taper".into());
        package.brushes[0].behavior_version = 15;
        let token = paint_task::CancellationToken::default();
        let bundle = paint_io::vbr_image::ImageBundle::new(
            package,
            std::collections::BTreeMap::new(),
            &token,
        )
        .unwrap();
        let tmp = tempfile::tempdir().unwrap();
        let path = tmp.path().join("taper.vbr");
        paint_io::vbr_image::save(&path, &bundle, &token).unwrap();
        let file_before = std::fs::read(&path).unwrap();
        let path = path.to_str().unwrap().as_bytes();
        let json = bundle.package.to_json().unwrap();
        let mut handle = std::ptr::null_mut();
        unsafe {
            assert_eq!(crate::paint_brush_library_create(0, &mut handle), PAINT_OK);
            let mut required = 99;
            assert_eq!(
                crate::paint_brush_library_package_read(
                    handle,
                    path.as_ptr(),
                    path.len() as u64,
                    std::ptr::null_mut(),
                    0,
                    &mut required
                ),
                PAINT_UNSUPPORTED
            );
            assert_eq!(required, 0);
            assert_eq!(
                crate::paint_brush_library_package_read_wet(
                    handle,
                    path.as_ptr(),
                    path.len() as u64,
                    std::ptr::null_mut(),
                    0,
                    &mut required
                ),
                PAINT_UNSUPPORTED
            );
            assert_eq!(required, 0);
            assert_eq!(
                crate::paint_brush_library_package_write(
                    handle,
                    path.as_ptr(),
                    path.len() as u64,
                    json.as_ptr(),
                    json.len() as u64
                ),
                PAINT_UNSUPPORTED
            );
            assert_eq!(
                crate::paint_brush_library_package_write_wet(
                    handle,
                    path.as_ptr(),
                    path.len() as u64,
                    json.as_ptr(),
                    json.len() as u64
                ),
                PAINT_UNSUPPORTED
            );
            assert_eq!(
                crate::paint_brush_package_write(
                    path.as_ptr(),
                    path.len() as u64,
                    json.as_ptr(),
                    json.len() as u64
                ),
                PAINT_UNSUPPORTED
            );
            assert_eq!(
                std::fs::read(std::str::from_utf8(path).unwrap()).unwrap(),
                file_before
            );
            assert_eq!(crate::paint_brush_library_destroy(&mut handle), PAINT_OK);
        }
    }
}
#[test]
fn native_smoothing_preparation_capture_and_package_entry() {
    for enabled in [false, true] {
        let smoothing = paint_core::BrushSmoothing::new(enabled, 24., 12., 0.7, 3.).unwrap();
        let mut catalog = BrushCatalog::default();
        let mut settings = catalog.selected().settings().clone();
        settings.smoothing = smoothing;
        catalog.edit("round-pressure", settings).unwrap();
        let library = PreparedCatalog::new(BrushCatalog::default());
        let sequence = library
            .submit(
                String::from_utf8(paint_io::brush_state::encode(&catalog).unwrap()).unwrap(),
            )
            .unwrap();
        let captured = library.ticket(sequence).unwrap().wait().unwrap();
        assert_eq!(captured.selected().settings().smoothing, smoothing);
        assert_eq!(
            library.current().unwrap().selected().settings().smoothing,
            smoothing
        );
        library
            .mutate(|c| {
                let mut s = c.selected().settings().clone();
                s.smoothing = Default::default();
                c.edit("round-pressure", s)?;
                Ok(())
            })
            .unwrap();
        assert_eq!(captured.selected().settings().smoothing, smoothing);
        assert!(library
            .current()
            .unwrap()
            .selected()
            .settings()
            .smoothing
            .is_default());
        let mut package = texture_bundle(false, false).package;
        package.brushes[0].texture = None;
        package.brushes[0]
            .required_capabilities
            .retain(|c| c != "texture-cover");
        package.brushes[0].smoothing = Some(
            paint_io::brush_smoothing::SmoothingParameters::from_core(smoothing),
        );
        package.brushes[0].behavior_version = 11;
        package.brushes[0]
            .required_capabilities
            .push("path-smoothing".into());
        let bundle = paint_io::vbr_image::ImageBundle::new(
            package,
            std::collections::BTreeMap::new(),
            &paint_task::CancellationToken::default(),
        )
        .unwrap();
        library.import_bundle(&bundle).unwrap();
        let temp = tempfile::tempdir().unwrap();
        let path = temp.path().join("smoothing.vbr");
        let path_bytes = path.to_str().unwrap().as_bytes();
        let json = bundle.package.to_json().unwrap();
        let mut handle = std::ptr::null_mut();
        unsafe {
            assert_eq!(crate::paint_brush_library_create(0, &mut handle), PAINT_OK);
            assert_eq!(
                crate::paint_brush_library_package_write(
                    handle,
                    path_bytes.as_ptr(),
                    path_bytes.len() as u64,
                    json.as_ptr(),
                    json.len() as u64
                ),
                PAINT_OK
            );
            let before = std::fs::read(&path).unwrap();
            assert_eq!(
                crate::paint_brush_package_write(
                    path_bytes.as_ptr(),
                    path_bytes.len() as u64,
                    json.as_ptr(),
                    json.len() as u64
                ),
                PAINT_UNSUPPORTED
            );
            assert_eq!(std::fs::read(&path).unwrap(), before);
            assert_eq!(crate::paint_brush_library_destroy(&mut handle), PAINT_OK);
        }
        let reopened =
            paint_io::vbr_image::load(&path, &paint_task::CancellationToken::default())
                .unwrap();
        assert_eq!(reopened.definition(0).unwrap().smoothing, smoothing);
    }
}
pub(super) fn texture_bundle(
    enabled: bool,
    shared_tip: bool,
) -> paint_io::vbr_image::ImageBundle {
    let png = paint_io::brush_resource::encode_mask(
        &paint_core::BrushMask::new(4, 1, vec![0, 255, 0, 255]).unwrap(),
    )
    .unwrap();
    let id = paint_io::brush_resource::hash(&png);
    let mask = paint_core::BrushMask::new(4, 1, vec![0, 255, 0, 255])
        .unwrap()
        .with_resource_id(id.clone())
        .unwrap();
    let texture = paint_core::BrushTexture::new(
        enabled,
        Default::default(),
        Some(Arc::new(paint_core::TextureResource::new(Arc::new(mask)))),
    )
    .unwrap();
    let package = paint_io::vbr::Package {
        package_id: "12345678-1234-4234-8234-123456789abd".into(),
        brushes: vec![paint_io::vbr::Preset {
            stroke_taper: None,
            stroke_outline: None,
            wet_mix: None,
            id: "12345678-1234-4234-8234-123456789abc".into(),
            name: "texture".into(),
            engine_profile: "drawverse.brush".into(),
            behavior_version: 8,
            required_capabilities: vec![
                if shared_tip {
                    "image-tip"
                } else {
                    "procedural-tip"
                }
                .into(),
                "texture-cover".into(),
            ],
            parameters: paint_io::vbr::Parameters {
                transfer_jitter: None,
                source_matrix: None,
                fade_dynamics: None,
                diameter: 16.,
                spacing: 0.02,
                dab_opacity: 0.4,
                hardness: 1.,
                roundness: 1.,
                angle: 0.,
                flow: 1.,
                pressure_size: false,
                pressure_flow: false,
                pressure_dynamics: None,
                tip_dynamics: None,
                scatter_dynamics: None,
                shape_jitter: None,
                color_dynamics: None,
                airbrush: None,
                speed_dynamics: None,
                tangent_dynamics: None,
                distance_dynamics: None,
                tilt_dynamics: None,
                rotation_dynamics: None,
                direction_dynamics: None,
            },
            smoothing: None,
            dual_brush: None,
            texture: Some(
                paint_io::brush_texture::TextureParameters::from_core(&texture).unwrap(),
            ),
            tip_resource: shared_tip.then(|| id.clone()),
            source_resource: None,
        }],
    };
    paint_io::vbr_image::ImageBundle::new(
        package,
        std::collections::BTreeMap::from([(id, png)]),
        &paint_task::CancellationToken::default(),
    )
    .unwrap()
}
fn texture_pixels(definition: paint_core::BrushDefinition) -> Vec<paint_core::Pixel> {
    let mut doc = paint_core::Document::new(40, 32).unwrap();
    doc.begin_brush_stroke(definition, paint_core::InputPoint::new(12.5, 16.5, 1.))
        .unwrap();
    doc.stroke_to(paint_core::InputPoint::new(24.5, 16.5, 1.))
        .unwrap();
    doc.end_stroke().unwrap();
    let pixels = (0..32)
        .flat_map(|y| (0..40).map(move |x| (x, y)))
        .map(|(x, y)| doc.pixel(x, y))
        .collect::<Vec<_>>();
    doc.undo().unwrap();
    assert_eq!(doc.pixel(16, 16).alpha(), 0.);
    doc.redo().unwrap();
    assert_eq!(doc.pixel(16, 16), pixels[16 * 40 + 16]);
    pixels
}
fn dual_bundle(enabled: bool, path: bool, roles: u32) -> paint_io::vbr_image::ImageBundle {
    let mut bundle = texture_bundle(false, roles & 1 != 0);
    let definition = bundle.definition(0).unwrap();
    let mask = definition.texture.resource().unwrap().source().clone();
    let mut secondary =
        paint_core::SecondaryTip::new(4., definition.tip, Some(mask), Default::default())
            .unwrap();
    if path {
        secondary = secondary.with_spacing(0.25).unwrap();
    }
    let dual = paint_core::DualBrush::new(enabled, paint_core::DualMode::Multiply, secondary);
    let preset = &mut bundle.package.brushes[0];
    preset.dual_brush = Some(paint_io::brush_dual::DualParameters::from_core(&dual).unwrap());
    preset.behavior_version = 9;
    preset.required_capabilities.push("dual-cover".into());
    if roles & 2 == 0 {
        preset.texture = None;
        preset
            .required_capabilities
            .retain(|cap| cap != "texture-cover");
    }
    bundle.validate().unwrap();
    bundle
}
#[test]
fn secondary_handoff_covers_both_models_disabled_and_shared_roles_and_mutation() {
    for enabled in [false, true] {
        for path in [false, true] {
            for roles in 0..4 {
                let directory = tempfile::tempdir().unwrap();
                let library = PreparedCatalog::new(BrushCatalog::default());
                library.bind_resources(directory.path().into()).unwrap();
                let bundle = dual_bundle(enabled, path, roles);
                library.import_bundle(&bundle).unwrap();
                assert_eq!(library.imported.lock().unwrap().as_ref().unwrap().len(), 1);
                library.adopt_imports(&BrushCatalog::default()).unwrap();
                assert!(library.imported.lock().unwrap().is_some());
                let definition = bundle.definition(0).unwrap();
                let mut settings = bundle.package.brushes[0].parameters.settings();
                settings.mask = definition.mask;
                settings.texture = definition.texture;
                settings.dual = definition.dual;
                let mut catalog = BrushCatalog::default();
                catalog.edit("round-pressure", settings).unwrap();
                let json = String::from_utf8(paint_io::brush_state::encode(&catalog).unwrap())
                    .unwrap();
                let sequence = library.submit(json.clone()).unwrap();
                let prepared = library.ticket(sequence).unwrap().wait().unwrap();
                if roles & 1 == 0 {
                    library.mutate(|_| Ok(())).unwrap();
                } else {
                    drop(library.current().unwrap());
                }
                assert!(library.imported.lock().unwrap().is_none());
                let selected = prepared.selected();
                assert_eq!(selected.settings().dual.enabled(), enabled);
                assert_eq!(
                    selected.settings().dual.secondary().spacing().is_some(),
                    path
                );
                let secondary = selected.settings().dual.secondary().mask().unwrap();
                if roles & 1 != 0 {
                    assert!(Arc::ptr_eq(
                        secondary,
                        selected.settings().mask.as_ref().unwrap()
                    ));
                }
                if roles & 2 != 0 {
                    assert!(Arc::ptr_eq(
                        secondary,
                        selected.settings().texture.resource().unwrap().source()
                    ));
                }
                assert_eq!(
                    paint_io::brush_state::encode(&library.current().unwrap()).unwrap(),
                    json.as_bytes()
                );
            }
        }
    }
}
#[test]
fn secondary_only_revisions_release_idle_masks_preserve_capture_and_rebuild_pixels() {
    for enabled in [false, true] {
        for path in [false, true] {
            let directory = tempfile::tempdir().unwrap();
            let library = PreparedCatalog::new(BrushCatalog::default());
            library.bind_resources(directory.path().into()).unwrap();
            let bundle = dual_bundle(enabled, path, 0);
            library.import_bundle(&bundle).unwrap();
            let definition = bundle.definition(0).unwrap();
            let mut settings = bundle.package.brushes[0].parameters.settings();
            settings.dual = definition.dual.clone();
            let expected = texture_pixels(definition.clone());
            assert!(expected.iter().any(|p| p.alpha() > 0.));
            let mut catalog = BrushCatalog::default();
            catalog.edit("round-pressure", settings).unwrap();
            let json =
                String::from_utf8(paint_io::brush_state::encode(&catalog).unwrap()).unwrap();
            let first = library.submit(json.clone()).unwrap();
            let captured = library.ticket(first).unwrap().wait().unwrap();
            drop(library.current().unwrap());
            let weak = Arc::downgrade(
                captured
                    .selected()
                    .settings()
                    .dual
                    .secondary()
                    .mask()
                    .unwrap(),
            );
            let identity = captured
                .selected()
                .settings()
                .dual
                .secondary()
                .mask()
                .unwrap()
                .resource_id()
                .unwrap()
                .to_owned();
            drop(catalog);
            drop(definition);
            drop(bundle);
            let bad = library
                .submit(json.replace(&identity, &"0".repeat(64)))
                .unwrap();
            assert!(library.ticket(bad).unwrap().wait().is_err());
            assert_eq!(
                paint_io::brush_state::encode(&library.current().unwrap()).unwrap(),
                json.as_bytes()
            );
            let plain = String::from_utf8(
                paint_io::brush_state::encode(&BrushCatalog::default()).unwrap(),
            )
            .unwrap();
            let next = library.submit(plain).unwrap();
            library.ticket(next).unwrap().wait().unwrap();
            drop(library.current().unwrap());
            library.retire_unused_images().unwrap();
            assert!(weak.upgrade().is_some());
            assert_eq!(
                texture_pixels(captured.selected().settings().definition()),
                expected
            );
            drop(captured);
            library.retire_unused_images().unwrap();
            assert!(weak.upgrade().is_none());
            let rebuilt = library.ticket(first).unwrap().wait().unwrap();
            assert_eq!(
                paint_io::brush_state::encode(&rebuilt).unwrap(),
                json.as_bytes()
            );
            assert_eq!(
                texture_pixels(rebuilt.selected().settings().definition()),
                expected
            );
        }
    }
}
#[test]
fn texture_import_handoff_adopts_only_referenced_resources_including_disabled() {
    for enabled in [false, true] {
        for shared_tip in [false, true] {
            let directory = tempfile::tempdir().unwrap();
            let library = PreparedCatalog::new(BrushCatalog::default());
            library.bind_resources(directory.path().into()).unwrap();
            let bundle = texture_bundle(enabled, shared_tip);
            library.import_bundle(&bundle).unwrap();
            assert_eq!(library.imported.lock().unwrap().as_ref().unwrap().len(), 1);
            library.adopt_imports(&BrushCatalog::default()).unwrap();
            assert!(library.imported.lock().unwrap().is_some());
            let definition = bundle.definition(0).unwrap();
            let mut catalog = BrushCatalog::default();
            let mut settings = catalog.selected().settings().clone();
            settings.texture = definition.texture;
            settings.mask = definition.mask;
            catalog.edit("round-pressure", settings).unwrap();
            let json =
                String::from_utf8(paint_io::brush_state::encode(&catalog).unwrap()).unwrap();
            let sequence = library.submit(json).unwrap();
            let prepared = library.ticket(sequence).unwrap().wait().unwrap();
            drop(library.current().unwrap());
            assert!(library.imported.lock().unwrap().is_none());
            assert_eq!(prepared.selected().settings().texture.enabled(), enabled);
            if shared_tip {
                assert!(Arc::ptr_eq(
                    prepared.selected().settings().mask.as_ref().unwrap(),
                    prepared
                        .selected()
                        .settings()
                        .texture
                        .resource()
                        .unwrap()
                        .source()
                ));
            }
        }
    }
}
#[test]
fn texture_only_revisions_keep_captured_pixels_release_idle_mips_and_rebuild_exactly() {
    let directory = tempfile::tempdir().unwrap();
    let library = PreparedCatalog::new(BrushCatalog::default());
    library.bind_resources(directory.path().into()).unwrap();
    let bundle = texture_bundle(true, false);
    library.import_bundle(&bundle).unwrap();
    let mut catalog = BrushCatalog::default();
    let definition = bundle.definition(0).unwrap();
    let mut settings = bundle.package.brushes[0].parameters.settings();
    settings.texture = definition.texture.clone();
    catalog.edit("round-pressure", settings).unwrap();
    let expected = texture_pixels(definition.clone());
    assert!(expected.iter().any(|p| p.alpha() > 0.));
    let json = String::from_utf8(paint_io::brush_state::encode(&catalog).unwrap()).unwrap();
    let first = library.submit(json.clone()).unwrap();
    let captured = library.ticket(first).unwrap().wait().unwrap();
    drop(library.current().unwrap());
    let weak_texture =
        Arc::downgrade(captured.selected().settings().texture.resource().unwrap());
    let weak_source = Arc::downgrade(
        captured
            .selected()
            .settings()
            .texture
            .resource()
            .unwrap()
            .source(),
    );
    drop(catalog);
    drop(definition);
    drop(bundle);
    let resource_id = captured
        .selected()
        .settings()
        .texture
        .resource()
        .unwrap()
        .source()
        .resource_id()
        .unwrap()
        .to_owned();
    let bad = library
        .submit(json.replace(&resource_id, &"0".repeat(64)))
        .unwrap();
    assert!(library.ticket(bad).unwrap().wait().is_err());
    assert_eq!(
        paint_io::brush_state::encode(&library.current().unwrap()).unwrap(),
        json.as_bytes()
    );
    let round =
        String::from_utf8(paint_io::brush_state::encode(&BrushCatalog::default()).unwrap())
            .unwrap();
    let second = library.submit(round).unwrap();
    library.ticket(second).unwrap().wait().unwrap();
    drop(library.current().unwrap());
    library.retire_unused_images().unwrap();
    assert!(weak_texture.upgrade().is_some());
    assert_eq!(
        texture_pixels(captured.selected().settings().definition()),
        expected
    );
    drop(captured);
    library.retire_unused_images().unwrap();
    assert!(weak_texture.upgrade().is_none());
    assert!(weak_source.upgrade().is_none());
    let rebuilt = library.ticket(first).unwrap().wait().unwrap();
    assert_eq!(
        paint_io::brush_state::encode(&rebuilt).unwrap(),
        json.as_bytes()
    );
    assert_eq!(
        texture_pixels(rebuilt.selected().settings().definition()),
        expected
    );
}
#[test]
fn pressure_state_preparation_compiles_real_pixels_and_bad_draft_keeps_current() {
    let library = PreparedCatalog::new(BrushCatalog::default());
    let mut catalog = BrushCatalog::default();
    let mut settings = catalog.selected().settings().clone();
    settings.tip.pressure_size = false;
    settings.dynamics.flow = paint_core::PressureControl::new(
        paint_core::PressureCurve::new(vec![(0., 0.3), (1., 0.3)]).unwrap(),
        0.,
    )
    .unwrap();
    catalog.edit("round-pressure", settings).unwrap();
    let json = String::from_utf8(paint_io::brush_state::encode(&catalog).unwrap()).unwrap();
    let seq = library.submit(json.clone()).unwrap();
    let ticket = library.ticket(seq).unwrap();
    let captured = ticket.wait().unwrap();
    let mut document = paint_core::Document::new(32, 32).unwrap();
    document
        .begin_brush_stroke(
            captured.selected().settings().definition(),
            paint_core::InputPoint::new(16.5, 16.5, 0.8),
        )
        .unwrap();
    document.end_stroke().unwrap();
    assert_eq!(document.pixel(16, 16).alpha(), 0.3);
    assert_eq!(
        paint_io::brush_state::encode(&library.current().unwrap()).unwrap(),
        json.as_bytes()
    );
    let bad = library
        .submit(json.replace("\"minimum\":0.0", "\"minimum\":-1.0"))
        .unwrap();
    assert!(library.ticket(bad).unwrap().wait().is_err());
    assert_eq!(
        paint_io::brush_state::encode(&library.current().unwrap()).unwrap(),
        json.as_bytes()
    );
    assert_eq!(
        paint_io::brush_state::encode(&ticket.wait().unwrap()).unwrap(),
        json.as_bytes()
    );
}
#[test]
fn source_only_bundle_does_not_keep_baseline_pixels_alive_after_import() {
    use paint_io::{
        abr_conversion::ConvertedPreset,
        brush_source::{SourceArchive, SourceBatch},
        ps_descriptor::{Class, Descriptor},
        vbr::{Package, Preset},
    };
    let descriptor = Descriptor {
        class: Class {
            name: String::new(),
            id: b"null".to_vec(),
        },
        entries: Vec::new(),
    };
    let original = Arc::new(vec![0, 6, 0, 2, 37]);
    let token = paint_task::CancellationToken::default();
    let mask = Arc::new(paint_core::BrushMask::new(8, 8, vec![255; 64]).unwrap());
    let settings = paint_core::BrushSettings {
        mask: Some(mask.clone()),
        ..Default::default()
    };
    let converted = ConvertedPreset {
        converter_version: 1,
        name: "baseline",
        settings,
        source: &descriptor,
        issues: Vec::new(),
    };
    let archive = SourceArchive::capture(original.clone(), 0, &converted).unwrap();
    let record = archive.record().unwrap();
    let source = paint_io::brush_resource::hash(&record);
    let png = paint_io::brush_resource::encode_mask(&mask).unwrap();
    let tip = paint_io::brush_resource::hash(&png);
    let batch = SourceBatch::from_records(
        original,
        std::collections::BTreeMap::from([(source.clone(), record)]),
        &token,
    )
    .unwrap();
    let package = Package {
        package_id: "12345678-1234-4234-8234-123456789abc".into(),
        brushes: vec![Preset {
            stroke_taper: None,
            stroke_outline: None,
            wet_mix: None,
            id: "12345678-1234-4234-8234-123456789abd".into(),
            name: "current procedural".into(),
            engine_profile: "drawverse.brush".into(),
            behavior_version: 1,
            required_capabilities: vec!["procedural-tip".into()],
            parameters: archive.info.baseline,
            tip_resource: None,
            texture: None,
            smoothing: None,
            dual_brush: None,
            source_resource: Some(source.clone()),
        }],
    };
    let bundle = paint_io::vbr_image::ImageBundle::with_sources(
        package,
        std::collections::BTreeMap::from([(tip.clone(), png)]),
        vec![batch],
        &token,
    )
    .unwrap();
    let temp = tempfile::tempdir().unwrap();
    let library = PreparedCatalog::new(BrushCatalog::default());
    library.bind_resources(temp.path().into()).unwrap();
    library.import_bundle(&bundle).unwrap();
    assert!(library
        .imported
        .lock()
        .unwrap()
        .as_ref()
        .unwrap()
        .is_empty());
    assert_eq!(
        library
            .imported_sources
            .lock()
            .unwrap()
            .as_ref()
            .unwrap()
            .len(),
        1
    );
    let loaded = library
        .resource_store()
        .unwrap()
        .load(&tip, &token)
        .unwrap();
    let weak = Arc::downgrade(&loaded.mask);
    drop(loaded);
    assert!(weak.upgrade().is_none());
    let mut catalog = BrushCatalog::default();
    let preset = &bundle.package.brushes[0];
    catalog
        .save_copy(preset.id.clone(), preset.name.clone())
        .unwrap();
    catalog
        .edit(&preset.id, preset.parameters.settings())
        .unwrap();
    catalog.set_source(&preset.id, Some(source)).unwrap();
    let seq = library
        .submit(String::from_utf8(paint_io::brush_state::encode(&catalog).unwrap()).unwrap())
        .unwrap();
    library.ticket(seq).unwrap().wait().unwrap();
    drop(library.current().unwrap());
    assert!(library.imported.lock().unwrap().is_none());
    assert!(library.imported_sources.lock().unwrap().is_none());
    assert_eq!(library.current_receipts.lock().unwrap().len(), 1);
}
#[test]
fn abr_handoff_is_adopted_by_mutation_and_sources_remain_owned_by_current() {
    let temp = tempfile::tempdir().unwrap();
    let library = PreparedCatalog::new(BrushCatalog::default());
    library.bind_resources(temp.path().into()).unwrap();
    let token = paint_task::CancellationToken::default();
    let batch = paint_io::abr_import::ImportBatch::decode(
        Arc::new(super::abr_fixture::fixture(6, 2, false)),
        paint_core::MAX_CATALOG_MASK_BYTES,
        &token,
    )
    .unwrap();
    let inputs = batch
        .presets()
        .iter()
        .map(|p| {
            (
                p.name().to_owned(),
                p.settings().clone(),
                p.source_id().to_owned(),
            )
        })
        .collect::<Vec<_>>();
    library.import_abr(batch).unwrap();
    assert_eq!(library.imported.lock().unwrap().as_ref().unwrap().len(), 1);
    assert_eq!(
        library
            .imported_sources
            .lock()
            .unwrap()
            .as_ref()
            .unwrap()
            .len(),
        3
    );
    let weak = Arc::downgrade(&library.imported_sources.lock().unwrap().as_ref().unwrap()[0]);
    let store = library.resource_store().unwrap();
    let mut catalog = BrushCatalog::default();
    for (index, (name, mut settings, source)) in inputs.into_iter().enumerate() {
        if let Some(mask) = &settings.mask {
            let id = paint_io::brush_resource::hash(
                &paint_io::brush_resource::encode_mask(mask).unwrap(),
            );
            settings.mask = Some(store.load(&id, &token).unwrap().mask);
        }
        let id = format!("00000000-0000-4000-8000-{index:012x}");
        catalog.save_copy(id.clone(), name).unwrap();
        catalog.edit(&id, settings).unwrap();
        catalog.set_source(&id, Some(source)).unwrap();
    }
    let json = String::from_utf8(paint_io::brush_state::encode(&catalog).unwrap()).unwrap();
    let seq = library.submit(json).unwrap();
    library.ticket(seq).unwrap().wait().unwrap();
    library
        .mutate(|current| {
            assert_eq!(current.ids().len(), 7);
            Ok(())
        })
        .unwrap();
    assert!(library.imported.lock().unwrap().is_none());
    assert!(library.imported_sources.lock().unwrap().is_none());
    assert!(weak.upgrade().is_some());
    assert_eq!(library.current_receipts.lock().unwrap().len(), 3);
    drop(library);
    assert!(weak.upgrade().is_none());
}
#[test]
fn source_receipts_follow_current_and_captured_tickets_then_revalidate_cold() {
    use paint_io::{
        abr_conversion::ConvertedPreset,
        brush_source::SourceArchive,
        ps_descriptor::{Class, Descriptor},
    };
    let directory = tempfile::tempdir().unwrap();
    let library = PreparedCatalog::new(BrushCatalog::default());
    library
        .bind_resources(directory.path().join("assets"))
        .unwrap();
    let store = library.resource_store().unwrap();
    let sources = store.source_store().unwrap();
    assert!(Arc::ptr_eq(&sources, &store.source_store().unwrap()));
    let descriptor = Descriptor {
        class: Class {
            name: String::new(),
            id: b"null".to_vec(),
        },
        entries: Vec::new(),
    };
    let converted = ConvertedPreset {
        converter_version: 1,
        name: "source",
        settings: paint_core::BrushSettings::default(),
        source: &descriptor,
        issues: Vec::new(),
    };
    let archive =
        SourceArchive::capture(Arc::new(vec![0, 6, 0, 2, 37]), 0, &converted).unwrap();
    let token = paint_task::CancellationToken::default();
    let id = sources.save(&archive, &token).unwrap();
    let mut catalog = BrushCatalog::default();
    catalog
        .set_source("round-pressure", Some(id.clone()))
        .unwrap();
    let json = String::from_utf8(paint_io::brush_state::encode(&catalog).unwrap()).unwrap();
    let seq = library.submit(json.clone()).unwrap();
    let captured = library.ticket(seq).unwrap();
    let snapshot = captured.wait().unwrap();
    assert_eq!(snapshot.selected().source_resource(), Some(id.as_str()));
    let receipt = captured.source_receipts().unwrap().pop().unwrap();
    let weak = Arc::downgrade(&receipt);
    drop(receipt);
    drop(snapshot);
    drop(library.current().unwrap());
    let record = directory
        .path()
        .join("assets/sources")
        .join(format!("{id}.json"));
    std::fs::write(&record, b"corrupt").unwrap();
    let second = library.submit(json.clone()).unwrap();
    let second_ticket = library.ticket(second).unwrap();
    second_ticket.wait().unwrap();
    assert!(Arc::ptr_eq(
        &captured.source_receipts().unwrap()[0],
        &second_ticket.source_receipts().unwrap()[0]
    ));
    drop(library.current().unwrap());
    assert!(sources.verified_record(&id, &token).is_err());
    let round =
        String::from_utf8(paint_io::brush_state::encode(&BrushCatalog::default()).unwrap())
            .unwrap();
    let third = library.submit(round).unwrap();
    library.ticket(third).unwrap().wait().unwrap();
    drop(library.current().unwrap());
    drop(second_ticket);
    library.retire_unused_images().unwrap();
    assert!(weak.upgrade().is_some()); // captured ticket independently owns proof
    drop(library);
    assert!(weak.upgrade().is_some());
    drop(captured);
    assert!(weak.upgrade().is_none());
    let cold = PreparedCatalog::new(BrushCatalog::default());
    cold.share_resources(store).unwrap();
    let bad = cold.submit(json).unwrap();
    assert!(cold.ticket(bad).unwrap().wait().is_err());
    assert!(cold
        .current()
        .unwrap()
        .selected()
        .source_resource()
        .is_none());
}
#[test]
fn image_revisions_release_unused_pixels_and_rebuild_exact_resources() {
    use paint_core::{BrushMask, Document, InputPoint};
    let directory = tempfile::tempdir().unwrap();
    let library = PreparedCatalog::new(BrushCatalog::default());
    library
        .bind_resources(directory.path().join("assets"))
        .unwrap();
    let preview = PreparedCatalog::new(BrushCatalog::default());
    preview
        .share_resources(library.resource_store().unwrap())
        .unwrap();
    let mut coverage = vec![255; 256];
    for y in 6..10 {
        for x in 6..10 {
            coverage[y * 16 + x] = 0;
        }
    }
    let source = directory.path().join("source.png");
    std::fs::write(
        &source,
        paint_io::brush_resource::encode_mask(&BrushMask::new(16, 16, coverage).unwrap())
            .unwrap(),
    )
    .unwrap();
    let resource = library
        .import_file(source.clone(), Interpretation::Coverage)
        .unwrap();
    let weak = Arc::downgrade(&resource.mask);
    let mut catalog = BrushCatalog::default();
    let mut settings = catalog.selected().settings().clone();
    settings.mask = Some(resource.mask.clone());
    settings.diameter = 16.;
    catalog.edit("round-pressure", settings).unwrap();
    let json = String::from_utf8(paint_io::brush_state::encode(&catalog).unwrap()).unwrap();
    let first = library.submit(json.clone()).unwrap();
    library.ticket(first).unwrap().wait().unwrap();
    drop(library.current().unwrap());
    drop(resource);
    drop(catalog);
    std::fs::remove_file(source).unwrap();
    let round =
        String::from_utf8(paint_io::brush_state::encode(&BrushCatalog::default()).unwrap())
            .unwrap();
    let second = library.submit(round).unwrap();
    library.ticket(second).unwrap().wait().unwrap();
    drop(library.current().unwrap());
    library.retire_unused_images().unwrap();
    assert!(weak.upgrade().is_none());
    let rebuilt = library.ticket(first).unwrap().wait().unwrap();
    assert_eq!(
        paint_io::brush_state::encode(&rebuilt).unwrap(),
        json.as_bytes()
    );
    let captured = library.ticket(first).unwrap();
    library.retire_unused_images().unwrap();
    assert!(Arc::ptr_eq(&rebuilt, &captured.wait().unwrap()));
    drop(library);
    let seq = preview.submit(json).unwrap();
    let restored = preview.ticket(seq).unwrap().wait().unwrap();
    let mut document = Document::new(40, 40).unwrap();
    document
        .begin_brush_stroke(
            restored.selected().settings().definition(),
            InputPoint::new(20.5, 20.5, 1.),
        )
        .unwrap();
    document.end_stroke().unwrap();
    assert_eq!(document.pixel(20, 20).alpha(), 0.);
    assert!(document.pixel(25, 20).alpha() > 0.9);
}
#[test]
fn prepared_task_panic_resolves_as_error_instead_of_waiting_forever() {
    let task = pool()
        .unwrap()
        .submit(
            Priority::Interactive,
            |_| -> Result<ApiResult<Arc<BrushCatalog>>, TaskError> { panic!("fixture panic") },
        )
        .unwrap();
    let ticket = CatalogTicket {
        state: Mutex::new(TicketState {
            task: Some(task),
            result: None,
            recipe: None,
        }),
    };
    assert_eq!(ticket.wait().unwrap_err().status, PAINT_INTERNAL_ERROR);
}
#[test]
fn retained_ticket_survives_record_eviction_and_failed_draft_preserves_current() {
    let library = PreparedCatalog::new(BrushCatalog::default());
    let json =
        String::from_utf8(paint_io::brush_state::encode(&BrushCatalog::default()).unwrap())
            .unwrap();
    let first = library.submit(json.clone()).unwrap();
    let retained = library.ticket(first).unwrap();
    retained.wait().unwrap();
    for _ in 0..65 {
        let seq = library.submit(json.clone()).unwrap();
        library.ticket(seq).unwrap().wait().unwrap();
    }
    assert_eq!(library.ticket(first).err().unwrap().status, PAINT_NOT_FOUND);
    assert_eq!(retained.wait().unwrap().ids().len(), 4);
    let seq = library.submit("{}".into()).unwrap();
    assert_eq!(
        library.ticket(seq).unwrap().wait().unwrap_err().status,
        PAINT_INVALID_ARGUMENT
    );
    assert_eq!(library.current().unwrap().ids().len(), 4);
}

#[test]
fn selection_reuses_compiled_presets_but_edits_and_invalid_drafts_do_not() {
    let library = PreparedCatalog::new(BrushCatalog::default());
    let mut catalog = BrushCatalog::default();
    let encode = |c: &BrushCatalog| {
        String::from_utf8(paint_io::brush_state::encode(c).unwrap()).unwrap()
    };
    let first = library.submit_groups(encode(&catalog)).unwrap();
    let original = library.ticket(first).unwrap().wait().unwrap();
    catalog.select("round-fine").unwrap();
    let next = library.submit_groups(encode(&catalog)).unwrap();
    let selected = library.ticket(next).unwrap().wait().unwrap();
    assert_eq!(selected.selected().id(), "round-fine");
    assert!(Arc::ptr_eq(
        &original.selected(),
        &selected.preset("round-pressure").unwrap()
    ));
    let mut settings = catalog.selected().settings().clone();
    settings.diameter = 37.;
    catalog.edit("round-fine", settings).unwrap();
    let edited = library.submit_groups(encode(&catalog)).unwrap();
    let edited = library.ticket(edited).unwrap().wait().unwrap();
    assert_eq!(edited.selected().settings().diameter, 37.);
    assert!(!Arc::ptr_eq(&selected.selected(), &edited.selected()));
    let valid = encode(&catalog);
    let invalid = valid.replace("\"selected\":\"round-fine\"", "\"selected\":\"absent\"");
    assert_ne!(invalid, valid);
    let bad = library.submit_groups(invalid).unwrap();
    assert!(library.ticket(bad).unwrap().wait().is_err());
    let duplicate = valid.replacen(
        "\"selected\":",
        "\"selected\":\"round-pressure\",\"selected\":",
        1,
    );
    let bad = library.submit_groups(duplicate).unwrap();
    assert!(library.ticket(bad).unwrap().wait().is_err());
    let good = library.submit_groups(valid).unwrap();
    assert_eq!(
        library
            .ticket(good)
            .unwrap()
            .wait()
            .unwrap()
            .selected()
            .settings()
            .diameter,
        37.
    );
}
