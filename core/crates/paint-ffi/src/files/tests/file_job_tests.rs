use super::*;
fn request(path: PathBuf, kind: u32, format: u32) -> Request {
    Request {
        replay: None,
        path,
        kind,
        format,
        generation: 1,
        options: paint_io::ExportOptions {
            format: if format == PAINT_FILE_OPENRASTER {
                paint_io::Format::OpenRaster
            } else {
                paint_io::Format::Png
            },
            quality: 95,
            background: [1.; 3],
        },
    }
}
fn poll(
    service: &mut FileService,
    generation: u64,
    revision: u64,
) -> Option<(Option<Document>, bool)> {
    let deadline = std::time::Instant::now() + std::time::Duration::from_secs(5);
    loop {
        let result = service.poll(generation, revision, false, None);
        if service.state.lock().unwrap().info.state >= PAINT_FILE_SUCCEEDED {
            return result;
        }
        assert!(std::time::Instant::now() < deadline);
        std::thread::sleep(std::time::Duration::from_millis(1));
    }
}
#[test]
fn queued_cancellation_busy_and_expiration_are_explicit() {
    let state = Arc::new(Mutex::new(FileState::default()));
    let pool = Arc::new(TaskPool::new(1, 1).unwrap());
    let mut service = FileService::new(state.clone(), pool);
    let r = request(
        PathBuf::from("not-created.png"),
        PAINT_FILE_SAVE,
        PAINT_FILE_PNG,
    );
    let first = state.lock().unwrap().reserve(&r).unwrap();
    assert_eq!(
        state.lock().unwrap().reserve(&r).unwrap_err().status,
        PAINT_BUSY
    );
    state.lock().unwrap().cancel.cancel();
    service.start(r.clone(), &Document::new(16, 16).unwrap(), 1);
    assert_eq!(state.lock().unwrap().info.state, PAINT_FILE_CANCELLED);
    assert_eq!(state.lock().unwrap().reserve(&r).unwrap(), first + 1);
}
#[test]
fn stale_open_and_save_never_replace_or_clean_newer_document() {
    let temp = tempfile::tempdir().unwrap();
    let path = temp.path().join("a.ora");
    let doc = Document::new(16, 16).unwrap();
    paint_io::save(
        &path,
        &doc.snapshot(),
        doc.active_layer(),
        paint_io::ExportOptions {
            format: paint_io::Format::OpenRaster,
            quality: 95,
            background: [1.; 3],
        },
        &CancellationToken::default(),
    )
    .unwrap();
    let state = Arc::new(Mutex::new(FileState::default()));
    let pool = Arc::new(TaskPool::new(1, 1).unwrap());
    let mut service = FileService::new(state.clone(), pool);
    let r = request(path.clone(), PAINT_FILE_OPEN, PAINT_FILE_AUTO);
    state.lock().unwrap().reserve(&r).unwrap();
    service.start(r, &doc, 1);
    assert!(poll(&mut service, 2, 0).is_none());
    assert_eq!(state.lock().unwrap().info.status, PAINT_BUSY);
    let r = request(path, PAINT_FILE_SAVE, PAINT_FILE_OPENRASTER);
    state.lock().unwrap().reserve(&r).unwrap();
    service.start(r, &doc, 1);
    let (new, clear) = poll(&mut service, 1, 99).unwrap();
    assert!(new.is_none());
    assert!(!clear);
    assert_eq!(state.lock().unwrap().info.state, PAINT_FILE_SUCCEEDED);
}
