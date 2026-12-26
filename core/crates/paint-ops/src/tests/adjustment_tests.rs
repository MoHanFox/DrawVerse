use super::*;
#[test]
fn known_hue_gray_and_alpha_results() {
    let mut op = AdjustmentOp {
        pixels: vec![],
        kind: 1,
        parameters: [1. / 3., 0., 0., 0.],
        lut: vec![[0.; 4]; 4097],
    };
    let green = op.pixel([0.5, 0., 0., 0.5]);
    assert!(
        green[0] < 1e-6 && (green[1] - 0.5).abs() < 1e-6 && green[2] < 1e-6 && green[3] == 0.5
    );
    op.parameters = [0., -1., 0., 0.];
    let gray = op.pixel([1., 0., 0., 1.]);
    assert!((gray[0] - decode(0.5)).abs() < 1e-6);
    assert_eq!(gray[0], gray[1]);
    assert_eq!(gray[1], gray[2]);
    op.parameters = [1. / 3., 1., 0., 1.];
    let tinted = op.pixel([0.5, 0., 0., 0.5]);
    assert!(tinted[0] < 1e-6 && (tinted[1] - 0.5).abs() < 1e-6 && tinted[2] < 1e-6);
    op.parameters = [0.7, 0., 0., 1.];
    let gray = op.pixel([0.5, 0., 0., 0.5]);
    assert_eq!(gray[0], gray[1]);
    assert_eq!(gray[1], gray[2]);
    op.parameters = [0., 1., 1., 0.];
    assert_eq!(op.pixel([0., 0., 0., 0.]), [0.; 4]);
    let white = op.pixel([0.1, 0.2, 0.3, 0.5]);
    assert_eq!(white, [0.5; 4]);
}
