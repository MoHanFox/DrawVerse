use super::*;
#[test]
fn unused_field_side_is_validated_before_publishing_history() {
    for redo in [false, true] {
        for spilled in [false, true] {
            let mut doc = seed();
            if redo {
                doc.undo_liquify().unwrap();
            }
            let pixels = image(&doc);
            let field = doc.liquify.as_ref().unwrap().field.clone();
            let revision = doc.revision;
            let dirty = doc.dirty.clone();
            let depth = doc.liquify_history_depth();
            let payload = crate::history_storage::Payload::blob_in(
                if spilled { 0 } else { usize::MAX },
                doc.storage(),
                |writer| {
                    writer.write_all(&1_u32.to_le_bytes())?;
                    writer.write_all(&0_u32.to_le_bytes())?;
                    writer.write_all(&0_u32.to_le_bytes())?;
                    for side in 0..2 {
                        writer.write_all(&[1])?;
                        let mut values = vec![[0.; 2]; 4096];
                        if side != usize::from(redo) {
                            values[4095][1] = f32::NAN;
                        }
                        history_codec::write(writer, &values)?;
                    }
                    Ok(())
                },
            )
            .unwrap();
            let history = Arc::make_mut(&mut doc.liquify.as_mut().unwrap().history);
            let step = if redo {
                history.redo.last_mut()
            } else {
                history.undo.back_mut()
            }
            .unwrap();
            Arc::get_mut(step).unwrap().fields = FieldHistory::encoded_for_test(payload);
            let result = if redo {
                doc.redo_liquify()
            } else {
                doc.undo_liquify()
            };
            assert!(matches!(result, Err(Error::HistoryStorage(_))));
            let target = if redo { 3 } else { 2 };
            assert!(matches!(
                doc.select_liquify_history(target),
                Err(Error::HistoryStorage(_))
            ));
            assert_eq!(image(&doc), pixels);
            assert_eq!(doc.liquify.as_ref().unwrap().field, field);
            assert_eq!(doc.revision, revision);
            assert_eq!(doc.dirty, dirty);
            assert_eq!(doc.liquify_history_depth(), depth);
        }
    }
}
#[test]
#[ignore = "manual Release comparison of liquify session field history"]
fn large_liquify_session_field_history_workload() {
    for spilled in [false, true] {
        let mut commits = Vec::new();
        let mut travels = Vec::new();
        for _ in 0..5 {
            let mut doc = Document::with_options(
                64,
                64,
                DocumentOptions {
                    max_history_bytes: if spilled {
                        2 * TILE_BYTES + 256
                    } else {
                        32 * 1024 * 1024
                    },
                    max_history_commands: 4,
                    ..Default::default()
                },
            )
            .unwrap();
            doc.begin_liquify().unwrap();
            for key in 0..64 {
                doc.liquify.as_mut().unwrap().field.insert(
                    TileCoord::from_signed(key, 0),
                    Arc::new(vec![[0.; 2]; 4096]),
                );
            }
            let mut elapsed = std::time::Duration::ZERO;
            for step in 1..=4 {
                doc.begin_liquify_stroke().unwrap();
                for field in doc.liquify.as_mut().unwrap().field.values_mut() {
                    *field = Arc::new(vec![[step as f32, -(step as f32)]; 4096]);
                }
                let start = std::time::Instant::now();
                assert!(doc.end_liquify_stroke().unwrap());
                elapsed += start.elapsed();
            }
            commits.push(elapsed.as_secs_f64() * 1000. / 4.);
            assert_eq!(
                doc.liquify.as_ref().unwrap().history.undo[0]
                    .fields
                    .disk_bytes()
                    > 0,
                spilled
            );
            let start = std::time::Instant::now();
            for target in [0, 4, 1, 3, 0, 4] {
                assert!(doc.select_liquify_history(target).unwrap());
            }
            travels.push(start.elapsed().as_secs_f64() * 1000.);
            for field in doc.liquify.as_ref().unwrap().field.values() {
                assert!(field.iter().all(|vector| *vector == [4., -4.]));
            }
            assert_eq!(doc.liquify_history_depth(), Some((4, 0)));
        }
        commits.sort_by(f64::total_cmp);
        travels.sort_by(f64::total_cmp);
        eprintln!("liquify session fields disk={spilled}: checkpoint median {:.3}ms, six history selections median {:.3}ms", commits[2], travels[2]);
    }
}
#[test]
#[ignore = "manual Release comparison of sparse history traversal"]
fn sparse_field_history_jump_workload() {
    for spilled in [false, true] {
        let mut timings = Vec::new();
        for _ in 0..5 {
            let mut doc = Document::with_options(
                64,
                64,
                DocumentOptions {
                    max_history_bytes: if spilled {
                        2 * TILE_BYTES + 256
                    } else {
                        64 * 1024 * 1024
                    },
                    max_history_commands: 32,
                    ..Default::default()
                },
            )
            .unwrap();
            doc.begin_liquify().unwrap();
            let shared = Arc::new(vec![[0.; 2]; 4096]);
            for key in 0..2048 {
                doc.liquify
                    .as_mut()
                    .unwrap()
                    .field
                    .insert(TileCoord::from_signed(key, 0), shared.clone());
            }
            let key = TileCoord::from_signed(0, 0);
            for step in 1..=32 {
                doc.begin_liquify_stroke().unwrap();
                doc.liquify
                    .as_mut()
                    .unwrap()
                    .field
                    .insert(key, Arc::new(vec![[step as f32, 0.]; 4096]));
                assert!(doc.end_liquify_stroke().unwrap());
            }
            assert_eq!(
                doc.liquify.as_ref().unwrap().history.undo[0]
                    .fields
                    .disk_bytes()
                    > 0,
                spilled
            );
            let start = std::time::Instant::now();
            for target in [0, 32, 1, 31, 0, 32] {
                assert!(doc.select_liquify_history(target).unwrap());
            }
            timings.push(start.elapsed().as_secs_f64() * 1000.);
            let state = doc.liquify.as_ref().unwrap();
            assert_eq!(state.field.len(), 2048);
            assert!(state.field[&key].iter().all(|v| *v == [32., 0.]));
            for value in state.field.values().skip(1) {
                assert!(Arc::ptr_eq(value, &shared));
            }
            assert_eq!(doc.liquify_history_depth(), Some((32, 0)));
        }
        timings.sort_by(f64::total_cmp);
        eprintln!(
            "2048 sparse fields disk={spilled}: six jumps median {:.3}ms",
            timings[2]
        );
    }
}
fn seed() -> Document {
    seed_with_options(DocumentOptions::default())
}
fn seed_with_options(options: DocumentOptions) -> Document {
    let mut doc = Document::with_options(64, 64, options).unwrap();
    let pixels = (0..4096)
        .map(|i| {
            Pixel::from_straight([(i % 64) as f32 / 63., (i / 64) as f32 / 63., 0.3, 1.])
                .unwrap()
        })
        .collect();
    doc.layers[0].tiles.insert(
        TileCoord::from_signed(0, 0),
        Arc::new(Tile::from_pixels(pixels).unwrap()),
    );
    doc.begin_liquify().unwrap();
    for i in 0..3 {
        doc.begin_liquify_stroke().unwrap();
        doc.liquify_dab(LiquifyDab {
            tool: 0,
            radius: 16.,
            strength: 0.5,
            density: 0.5,
            speed: 0.5,
            pressure_enabled: false,
            from: InputPoint::new(24., 24. + i as f64, 1.),
            to: InputPoint::new(28., 26. + i as f64, 1.),
            elapsed_ms: 16.,
        })
        .unwrap();
        doc.end_liquify_stroke().unwrap();
    }
    assert_eq!(doc.liquify_history_depth(), Some((3, 0)));
    doc
}
fn image(doc: &Document) -> Vec<Pixel> {
    (0..64)
        .flat_map(|y| (0..64).map(move |x| doc.pixel(x, y)))
        .collect()
}
#[test]
fn referenced_and_spilled_session_histories_match_pixels_fields_and_redo_branches() {
    let mut referenced = seed();
    let mut spilled = seed_with_options(DocumentOptions {
        max_history_bytes: 2 * TILE_BYTES + 256,
        ..Default::default()
    });
    assert!(referenced
        .liquify
        .as_ref()
        .unwrap()
        .history
        .undo
        .iter()
        .all(|s| s.fields.disk_bytes() == 0));
    assert!(spilled
        .liquify
        .as_ref()
        .unwrap()
        .history
        .undo
        .iter()
        .all(|s| s.fields.disk_bytes() > 0));
    let saved = referenced.liquify.as_ref().unwrap().field.clone();
    for target in [0, 3, 1, 2, 0, 3] {
        referenced.select_liquify_history(target).unwrap();
        spilled.select_liquify_history(target).unwrap();
        assert_eq!(image(&referenced), image(&spilled));
        assert_eq!(
            referenced.liquify.as_ref().unwrap().field,
            spilled.liquify.as_ref().unwrap().field
        );
        assert_eq!(
            referenced.liquify_history_depth(),
            spilled.liquify_history_depth()
        );
    }
    for (key, value) in &saved {
        assert!(Arc::ptr_eq(
            value,
            &referenced.liquify.as_ref().unwrap().field[key]
        ));
    }
    for doc in [&mut referenced, &mut spilled] {
        doc.select_liquify_history(1).unwrap();
        doc.begin_liquify_stroke().unwrap();
        doc.liquify_dab(LiquifyDab {
            tool: 3,
            radius: 12.,
            strength: 0.6,
            density: 0.5,
            speed: 0.5,
            pressure_enabled: false,
            from: InputPoint::new(25., 25., 1.),
            to: InputPoint::new(30., 27., 1.),
            elapsed_ms: 16.,
        })
        .unwrap();
        assert!(doc.end_liquify_stroke().unwrap());
        assert_eq!(doc.liquify_history_depth(), Some((2, 0)));
        doc.select_liquify_history(0).unwrap();
        doc.select_liquify_history(2).unwrap();
        assert!(doc.commit_liquify().unwrap());
    }
    assert_eq!(image(&referenced), image(&spilled));
    referenced.undo().unwrap();
    spilled.undo().unwrap();
    assert_eq!(image(&referenced), image(&spilled));
    referenced.redo().unwrap();
    spilled.redo().unwrap();
    assert_eq!(image(&referenced), image(&spilled));
}

#[test]
fn direct_liquify_travel_restores_fields_and_pixels_once_with_atomic_read_failure() {
    let mut direct = seed();
    let mut stepped = seed();
    for target in [0, 3, 1, 2, 0, 3] {
        let revision = direct.revision();
        direct.select_liquify_history(target).unwrap();
        assert_eq!(direct.revision(), revision + 1);
        while stepped.liquify_history_depth().unwrap().0 > target {
            stepped.undo_liquify().unwrap();
        }
        while stepped.liquify_history_depth().unwrap().0 < target {
            stepped.redo_liquify().unwrap();
        }
        assert_eq!(image(&direct), image(&stepped));
        assert_eq!(
            direct.liquify.as_ref().unwrap().field,
            stepped.liquify.as_ref().unwrap().field
        );
        assert_eq!(
            direct.liquify_history_depth(),
            stepped.liquify_history_depth()
        );
    }
    let revision = direct.revision();
    let before = image(&direct);
    let field = direct.liquify.as_ref().unwrap().field.clone();
    let dirty = direct.dirty.clone();
    let history = Arc::make_mut(&mut direct.liquify.as_mut().unwrap().history);
    Arc::get_mut(history.undo.front_mut().unwrap())
        .unwrap()
        .fields
        .truncate_for_test();
    assert!(direct.select_liquify_history(0).is_err());
    assert_eq!(image(&direct), before);
    assert_eq!(direct.revision(), revision);
    assert_eq!(direct.dirty, dirty);
    assert_eq!(direct.liquify_history_depth(), Some((3, 0)));
    assert_eq!(direct.liquify.as_ref().unwrap().field, field);
}

#[test]
fn direct_liquify_jump_preserves_retained_state_and_rejects_pending_strokes() {
    let mut doc = seed();
    let retained = doc.liquify.as_ref().unwrap().clone();
    let revision = doc.revision();
    let pixels = image(&doc);
    assert!(!doc.select_liquify_history(3).unwrap());
    assert!(matches!(
        doc.select_liquify_history(4),
        Err(Error::InvalidArgument(_))
    ));
    assert_eq!(doc.revision(), revision);
    assert!(Arc::ptr_eq(
        &retained.history,
        &doc.liquify.as_ref().unwrap().history
    ));
    doc.begin_liquify_stroke().unwrap();
    assert!(matches!(doc.select_liquify_history(0), Err(Error::Busy)));
    assert!(doc.liquify.as_ref().unwrap().checkpoint.is_some());
    assert_eq!(doc.revision(), revision);
    assert_eq!(image(&doc), pixels);
    assert!(!doc.end_liquify_stroke().unwrap());
    doc.select_liquify_history(0).unwrap();
    assert_eq!(retained.history.undo.len(), 3);
    assert!(retained.history.redo.is_empty());
    assert!(!Arc::ptr_eq(
        &retained.history,
        &doc.liquify.as_ref().unwrap().history
    ));
    doc.select_liquify_history(3).unwrap();
    assert_eq!(image(&doc), pixels);
    for (key, value) in &retained.field {
        assert!(Arc::ptr_eq(
            value,
            &doc.liquify.as_ref().unwrap().field[key]
        ));
    }
    assert_eq!(doc.revision(), revision + 2);
}
