use super::*;
use std::sync::mpsc;

#[test]
fn display_service_coalesces_without_spending_command_credit() {
    let (events, received) = mpsc::channel();
    let (resume, paused) = mpsc::channel();
    let mut worker = SerialWorker::spawn(2, Duration::from_secs(60), move |item, _| {
        events.send(item).unwrap();
        if item.is_none() {
            paused.recv_timeout(Duration::from_secs(3)).unwrap();
        }
    })
    .unwrap();
    let sender = worker.sender();
    let next = || received.recv_timeout(Duration::from_secs(3)).unwrap();
    assert_eq!(next(), None);
    for _ in 0..128 {
        sender.request_service();
    }
    assert_eq!(sender.pending(), 0);
    sender.try_send(1).unwrap();
    sender.try_send(2).unwrap();
    resume.send(()).unwrap();
    assert_eq!(next(), Some(1));
    assert_eq!(next(), Some(2));
    assert_eq!(next(), None);
    resume.send(()).unwrap();
    assert!(received.recv_timeout(Duration::from_millis(20)).is_err());
    let pool = crate::TaskPool::new(1, 1).unwrap();
    let ticket = pool
        .submit_waking(crate::Priority::Interactive, Some(sender.clone()), |_| {
            Ok(42)
        })
        .unwrap();
    assert_eq!(next(), None);
    assert_eq!(ticket.try_take(), Some(Ok(42)));
    resume.send(()).unwrap();
    worker.shutdown();
    sender.request_service();
    assert_eq!(sender.state(), WorkerState::Stopped);
}

#[test]
fn parked_actor_blocks_until_explicit_service_or_input() {
    let (tx, rx) = mpsc::channel();
    let mut worker = SerialWorker::spawn_parkable(4, Duration::from_millis(2), move |item, _| {
        tx.send(item).unwrap();
        (SerialProgress::default(), true)
    }).unwrap();
    let receive = || rx.recv_timeout(Duration::from_secs(2)).unwrap();
    assert_eq!(receive(), None);
    assert!(rx.recv_timeout(Duration::from_millis(40)).is_err());
    worker.sender().request_service();
    assert_eq!(receive(), None);
    worker.sender().try_send(7u8).unwrap();
    assert_eq!(receive(), Some(7));
    assert_eq!(receive(), None);
    worker.shutdown();
}
