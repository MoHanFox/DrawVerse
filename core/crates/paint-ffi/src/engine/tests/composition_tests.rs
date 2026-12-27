use super::*;
use paint_core::{Brush, Document, InputPoint};
static TEST: Mutex<()> = Mutex::new(());
fn request(id: u64, epoch: u64, doc: &Document) -> Request {
    Request {
        key: PaintCompositionKey {
            struct_size: size_of::<PaintCompositionKey>() as u32,
            request_id: id,
            device_epoch: epoch,
            document_generation: 1,
            revision: doc.revision(),
            ..Default::default()
        },
        render: RenderRequest {
            region: Region {
                x: 0.,
                y: 0.,
                width: 64.,
                height: 64.,
            },
            width: 64,
            height: 64,
            format: PixelFormat::LinearRgba32F,
        },
        latest_snapshot: false,
        limits: Limits::default(),
        cancel: CancellationToken::default(),
    }
}
fn document() -> Document {
    let mut doc = Document::new(64, 64).unwrap();
    doc.begin_stroke(Brush::default(), InputPoint::new(24., 24., 1.))
        .unwrap();
    doc.end_stroke().unwrap();
    doc
}
#[test]
fn latest_snapshot_adopts_capture_identity_without_weakening_exact_requests() {
    let _guard = TEST.lock().unwrap();
    let mut doc = document();
    let service = Service::default();
    let mut latest = request(1, 1, &doc);
    let exact = latest.clone();
    latest.latest_snapshot = true;
    let floor = doc.revision();
    doc.begin_stroke(Brush::default(), InputPoint::new(12., 12., 1.))
        .unwrap();
    doc.end_stroke().unwrap();
    assert!(doc.revision() > floor);
    assert!(!exact.accepts_revision(doc.revision()));
    assert!(latest.accepts_revision(doc.revision()));
    assert!(!latest.accepts_revision(floor - 1));
    assert_eq!(
        service
            .reserve(exact, 1, doc.revision())
            .err()
            .unwrap()
            .status,
        PAINT_BUSY
    );
    let mut captured = service.reserve(latest, 1, doc.revision()).unwrap();
    captured.key.revision = doc.revision();
    let plan =
        Service::compile(&captured, doc.dimensions(), doc.revision(), doc.layers()).unwrap();
    service.complete(&captured, 99, Ok(plan));
    let info = service.info(captured.key.lease_id).unwrap();
    assert_eq!(info.key.revision, doc.revision());
    assert_eq!(info.key.publication, 99);
    assert_eq!(
        info.required_features & PAINT_COMPOSITION_LATEST_SNAPSHOT,
        0
    );
    service.release(captured.key.lease_id).unwrap();
}
#[test]
fn lease_close_rejects_inflight_publication_and_retains_charge_until_last_owner() {
    let _guard = TEST.lock().unwrap();
    let doc = document();
    let service = Service::default();
    let base = usage().plan_bytes;
    let request = service
        .reserve(request(1, 1, &doc), 1, doc.revision())
        .unwrap();
    let plan =
        Service::compile(&request, doc.dimensions(), doc.revision(), doc.layers()).unwrap();
    let bytes = plan._charge.bytes as u64;
    service.complete(&request, 7, Ok(plan));
    let key = service.info(request.key.lease_id).unwrap().key;
    let (reading, cancel) = service.get(key).unwrap();
    service.close();
    assert!(cancel.is_cancelled());
    assert_eq!(usage().plan_bytes, base + bytes);
    let wrote = std::sync::atomic::AtomicBool::new(false);
    assert_eq!(
        service
            .publish_read(key, || {
                wrote.store(true, Ordering::Relaxed);
                Ok(())
            })
            .unwrap_err()
            .status,
        PAINT_CANCELLED
    );
    assert!(!wrote.load(Ordering::Relaxed));
    drop(reading);
    assert_eq!(usage().plan_bytes, base);
}
#[test]
fn pending_coalesces_outside_input_fifo_and_old_device_requests_cannot_revive() {
    let _guard = TEST.lock().unwrap();
    let doc = document();
    let service = Service::default();
    let first = service
        .reserve(request(1, 1, &doc), 1, doc.revision())
        .unwrap();
    let next = service
        .reserve(request(2, 1, &doc), 1, doc.revision())
        .unwrap();
    assert!(first.cancel.is_cancelled());
    assert_eq!(service.take_pending().len(), 1);
    assert!(service.take_pending().is_empty());
    service.complete(&next, 1, Err(ApiError::new(PAINT_UNSUPPORTED, "fixture")));
    let new_device = service
        .reserve(request(3, 2, &doc), 1, doc.revision())
        .unwrap();
    assert!(next.cancel.is_cancelled());
    assert_eq!(
        service.info(next.key.lease_id).unwrap_err().status,
        PAINT_CANCELLED
    );
    assert_eq!(
        service
            .reserve(request(4, 1, &doc), 1, doc.revision())
            .err()
            .unwrap()
            .status,
        PAINT_BUSY
    );
    service.generation(2);
    assert!(new_device.cancel.is_cancelled());
    // A late reader carrying an older atomic generation cannot roll back.
    service.generation(1);
    assert_eq!(
        service
            .reserve(request(5, 2, &doc), 1, doc.revision())
            .err()
            .unwrap()
            .status,
        PAINT_BUSY
    );
}
#[test]
fn conservative_budget_reservations_are_atomic_bounded_and_release_on_errors() {
    let _guard = TEST.lock().unwrap();
    static COUNTER: AtomicUsize = AtomicUsize::new(0);
    let peak = AtomicUsize::new(0);
    let a = Charge::take(&COUNTER, &peak, 40, 64).unwrap();
    assert!(Charge::take(&COUNTER, &peak, 25, 64).is_err());
    let b = Charge::take(&COUNTER, &peak, 24, 64).unwrap();
    assert_eq!(COUNTER.load(Ordering::Acquire), 64);
    assert_eq!(peak.load(Ordering::Relaxed), 64);
    drop(a);
    drop(b);
    assert_eq!(COUNTER.load(Ordering::Acquire), 0);
    assert!(Charge::take(&COUNTER, &peak, usize::MAX, 64).is_err());
}
