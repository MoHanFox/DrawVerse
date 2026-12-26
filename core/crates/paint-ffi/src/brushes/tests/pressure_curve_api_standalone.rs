#[test]
fn native_samples_match_core_and_reject_invalid_caller_data() {
    let data = b"[[0,0],[0.5,0.25],[1,1]]";
    let mut out = [-1.; 257];
    unsafe {
        assert_eq!(
            paint_pressure_curve_samples(data.as_ptr(), data.len() as u64, 1, out.as_mut_ptr()),
            PAINT_OK
        );
        assert_eq!(out[64], 0.078125);
        assert_eq!(out[128], 0.25);
        for (ptr, len, mode) in [
            (std::ptr::null(), data.len() as u64, 1),
            (data.as_ptr(), 4097, 1),
            (data.as_ptr(), data.len() as u64, 3),
        ] {
            assert_ne!(
                paint_pressure_curve_samples(ptr, len, mode, out.as_mut_ptr()),
                PAINT_OK
            );
            assert_eq!(out, [0.; 257]);
        }
        assert_ne!(
            paint_pressure_curve_samples(data.as_ptr(), data.len() as u64, 1, std::ptr::null_mut()),
            PAINT_OK
        );
        let mut unaligned = [0u8; 1032];
        let address = unaligned.as_mut_ptr();
        let misaligned = address.add(usize::from(address.addr() % 4 == 0));
        assert_ne!(
            paint_pressure_curve_samples(data.as_ptr(), data.len() as u64, 1, misaligned.cast()),
            PAINT_OK
        );
        let invalid = b"[[0,0],[0,1],[1,1]]";
        assert_ne!(
            paint_pressure_curve_samples(
                invalid.as_ptr(),
                invalid.len() as u64,
                1,
                out.as_mut_ptr()
            ),
            PAINT_OK
        );
    }
}
#[test]
fn node_samples_match_execution_and_clear_errors() {
    use paint_core::{PressureControl, PressureCurve};
    let json =
        br#"{"curve":[[0,0],[0.25,0.1],[0.75,0.9],[1,1]],"nodeModes":[true,false,true,true]}"#;
    let curve = PressureCurve::new_smooth(vec![(0., 0.), (0.25, 0.1), (0.75, 0.9), (1., 1.)])
        .unwrap()
        .with_node_modes(vec![true, false, true, true])
        .unwrap();
    let expected = PressureControl::new(curve, 0.)
        .unwrap()
        .samples(257)
        .unwrap();
    let mut out = [-1.; 257];
    unsafe {
        assert_eq!(
            paint_pressure_curve_samples(json.as_ptr(), json.len() as u64, 2, out.as_mut_ptr()),
            PAINT_OK
        );
        assert_eq!(out.as_slice(), expected);
        for bad in [
            br#"{"curve":[[0,0],[1,1]],"nodeModes":null}"#.as_slice(),
            br#"{"curve":[[0,0],[1,1]],"nodeModes":[true,0]}"#,
            br#"{"curve":[[0,0],[1,1]],"nodeModes":[true,true,false]}"#,
            br#"{"curve":[[0,0],[1,1]]}"#,
        ] {
            out.fill(-1.);
            assert_ne!(
                paint_pressure_curve_samples(bad.as_ptr(), bad.len() as u64, 2, out.as_mut_ptr()),
                PAINT_OK
            );
            assert_eq!(out, [0.; 257]);
        }
    }
}
