use super::*;
#[test]
fn scalar_format_and_float_bits_are_preserved() {
    let field: Vec<_> = (0..VECTORS)
        .map(|i| match i % 4 {
            0 => [-0., f32::from_bits(1)],
            1 => [-2_000_000., 2_000_000.],
            _ => [i as f32 / 7., -(i as f32) / 9.],
        })
        .collect();
    let expected: Vec<_> = field
        .iter()
        .flatten()
        .flat_map(|v| v.to_le_bytes())
        .collect();
    let mut bytes = Vec::new();
    write(&mut bytes, &field).unwrap();
    assert_eq!(bytes, expected);
    let restored = read(&mut bytes.as_slice(), true).unwrap().unwrap();
    for (a, b) in restored.iter().zip(field) {
        assert_eq!(a.map(f32::to_bits), b.map(f32::to_bits));
    }
    assert!(read(&mut bytes.as_slice(), false).unwrap().is_none());
}
#[test]
fn inactive_side_still_rejects_invalid_displacements_and_truncation() {
    let bytes = vec![0; VECTORS * 8];
    for retain in [false, true] {
        for value in [
            f32::NAN,
            f32::INFINITY,
            -f32::INFINITY,
            2_000_001.,
            -2_000_001.,
        ] {
            let mut invalid = bytes.clone();
            invalid[bytes.len() - 4..].copy_from_slice(&value.to_le_bytes());
            assert!(read(&mut invalid.as_slice(), retain).is_err());
        }
        for end in [0, 1, 4095, 4096, bytes.len() - 1] {
            assert!(read(&mut &bytes[..end], retain).is_err());
        }
    }
}
