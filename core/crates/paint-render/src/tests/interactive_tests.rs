use super::*;
#[test]
fn coarse_display_quantization_stays_within_one_output_level() {
    for alpha in [0., 0.01, 0.2, 0.7, 1.] {
        for i in 0..65536 {
            let v = i as f32 / 65535.;
            let value = [v * alpha, (1. - v) * alpha, v * v * alpha, alpha];
            for (actual, reference) in display(value).into_iter().zip(display_pixel(value)) {
                assert!(actual.abs_diff(reference) <= 1);
            }
        }
    }
}
