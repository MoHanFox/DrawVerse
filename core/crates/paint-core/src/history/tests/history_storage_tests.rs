use super::*;
#[test]
fn selection_disk_roundtrip_and_corruption_are_checked() {
    let shape = crate::SelectionShape::geometry(
        crate::SelectionKind::Ellipse,
        1.25,
        2.5,
        50.,
        30.,
        true,
    );
    let before = crate::Selection::default();
    let after = before
        .apply(shape, crate::SelectionOperation::Replace, 100, 100)
        .unwrap()
        .apply(
            crate::SelectionShape::polygon(vec![[2., 3.], [70., 4.], [5., 60.]], true, 5.)
                .unwrap(),
            crate::SelectionOperation::Add,
            100,
            100,
        )
        .unwrap()
        .inverted(100, 100)
        .unwrap();
    let command = Command::Selection {
        before: before.clone(),
        after: after.clone(),
    };
    let mut payload = Payload::encode(&command, 0).unwrap();
    match payload.decode().unwrap() {
        Command::Selection {
            before: b,
            after: a,
        } => {
            assert_eq!(b, before);
            assert_eq!(a, after);
        }
        _ => panic!("selection tag"),
    }
    payload.truncate_for_test();
    assert!(payload.decode().is_err());
}
fn command(noisy: bool) -> Command {
    let pixels = (0..4096)
        .map(|i| {
            Pixel::from_straight(if noisy {
                [i as f32 / 4096., ((i * 17) % 4096) as f32 / 4096., 0.25, 1.]
            } else {
                [0.5, 0.25, 0.125, 0.75]
            })
            .unwrap()
        })
        .collect();
    let tile = Arc::new(Tile::from_pixels(pixels).unwrap());
    Command::Stroke {
        layer: 1,
        changes: vec![TileChange {
            coord: TileCoord { x: 0, y: 0 },
            before: Some(Arc::clone(&tile)),
            after: Some(tile),
        }],
    }
}
#[test]
fn compressed_and_raw_tiles_are_bit_exact_in_memory_and_on_disk() {
    for noisy in [false, true] {
        for budget in [0, 1024 * 1024] {
            let command = command(noisy);
            let payload = Payload::encode(&command, budget).unwrap();
            let restored = payload.decode().unwrap();
            let Command::Stroke {
                changes: expected, ..
            } = command
            else {
                unreachable!()
            };
            let Command::Stroke {
                changes: actual, ..
            } = restored
            else {
                unreachable!()
            };
            for (a, b) in [
                (actual[0].before.as_ref(), expected[0].before.as_ref()),
                (actual[0].after.as_ref(), expected[0].after.as_ref()),
            ] {
                for (a, b) in a.unwrap().pixels().iter().zip(b.unwrap().pixels().iter()) {
                    assert_eq!(bits(*a), bits(*b));
                }
            }
            if budget == 0 {
                assert!(payload.disk_bytes() > 0);
                assert_eq!(payload.memory_bytes(), 0);
            } else {
                assert_eq!(payload.disk_bytes(), 0);
                if !noisy {
                    assert!(payload.memory_bytes() < 128);
                }
            }
        }
    }
}
#[test]
fn mask_link_metadata_survives_disk_history_and_legacy_mask_bytes() {
    for linked in [false, true] {
        let mut owner = Layer::new(1, "owner".into());
        owner.appearance.offset_x = 12;
        let mut mask = Layer::new(2, "mask".into());
        mask.mask = true;
        mask.parent = 1;
        mask.mask_linked = linked;
        mask.appearance.offset_x = 4;
        let command = Command::Structure {
            before: vec![mask.clone(), owner.clone()],
            after: vec![mask, owner],
        };
        for budget in [0, 1024 * 1024] {
            let payload = Payload::encode(&command, budget).unwrap();
            let Command::Structure { before, after } = payload.decode().unwrap() else {
                panic!("structure history");
            };
            for layers in [before, after] {
                assert!(layers[0].mask);
                assert_eq!(layers[0].mask_linked, linked);
                assert_eq!(layers[0].appearance.offset_x, 4);
                assert_eq!(layers[1].appearance.offset_x, 12);
            }
        }
    }
}
#[test]
fn corruption_and_truncation_are_rejected_before_use() {
    let mut payload = Payload::encode(&command(true), 1024 * 1024).unwrap();
    let Backing::Memory(bytes) = &mut payload.backing else {
        unreachable!()
    };
    // Change a raw normalized channel to another valid value: checksum must catch it.
    bytes[26..30].copy_from_slice(&0.125f32.to_bits().to_le_bytes());
    assert!(payload.decode().is_err());
    for budget in [0, 1024 * 1024] {
        let mut payload = Payload::encode(&command(false), budget).unwrap();
        payload.truncate_for_test();
        assert!(payload.decode().is_err());
    }
}
#[test]
fn temporary_history_is_removed_when_payload_is_released() {
    let payload = Payload::encode(&command(false), 0).unwrap();
    let Backing::Disk(file) = &payload.backing else {
        unreachable!()
    };
    let path = file.path().to_owned();
    assert!(path.exists());
    drop(payload);
    assert!(!path.exists());
}
#[test]
fn writer_cap_fails_before_unbounded_disk_growth() {
    let mut writer = SpillWriter {
        storage: ScratchSpace::system(),
        memory: Vec::new(),
        file: None,
        memory_limit: 0,
        length: MAX_DISK_HISTORY_BYTES,
        checksum: HASH_START,
    };
    assert!(writer.write_all(b"more").is_err());
    assert!(writer.file.is_none());
}
