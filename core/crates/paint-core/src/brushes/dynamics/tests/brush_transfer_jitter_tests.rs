use super::*;

#[test]
fn transfer_jitter_is_bounded_deterministic_and_channel_specific() {
    let jitter = TransferJitter::new(0.75, 0.5, 0.25).unwrap();
    let first = jitter.sample(7, 3, 0);
    assert_eq!(first, jitter.sample(7, 3, 0));
    assert_ne!(first, jitter.sample(7, 4, 0));
    assert_ne!(first.size, first.flow);
    for index in 0..1000 {
        let sample = jitter.sample(9, index, 0);
        assert!((0.25..=1.).contains(&sample.size));
        assert!((0.5..=1.).contains(&sample.flow));
        assert!((0.75..=1.).contains(&sample.opacity));
    }
    assert_eq!(
        TransferJitter::default().sample(1, 1, 1),
        TransferSample::IDENTITY
    );
}
