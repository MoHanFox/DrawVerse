use super::*;
#[test]
fn bounded_freeze_rejects_tail_and_second_export() {
    let recorder = Recorder {
        origin: Instant::now(),
        path: PathBuf::new(),
        buffer: Mutex::new(Buffer {
            events: Vec::new(),
            dropped: 0,
            closed: false,
        }),
    };
    for _ in 0..CAPACITY + 1 {
        recorder.record("accepted", Context::default(), 1);
    }
    let (events, dropped) = recorder.freeze().unwrap();
    assert_eq!(events.len(), CAPACITY);
    assert_eq!(dropped, 1);
    let barrier = std::sync::Barrier::new(2);
    std::thread::scope(|scope| {
        scope.spawn(|| {
            barrier.wait();
            recorder.record("rejected_after_freeze", Context::default(), 2);
        });
        barrier.wait();
    });
    assert!(recorder.freeze().is_none());
    assert!(recorder.buffer.lock().unwrap().events.is_empty());
}
