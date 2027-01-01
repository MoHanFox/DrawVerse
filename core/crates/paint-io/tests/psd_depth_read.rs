use paint_io::load;
use paint_task::CancellationToken;

// Independently authored 1x1 samples, no use of the PSD exporter.
fn fixture(bits: u16, mode: u16, planes: &[&[u8]], layers: bool) -> Vec<u8> {
    let mut b = b"8BPS\0\x01".to_vec();
    b.extend([0; 6]);
    b.extend((planes.len() as u16).to_be_bytes());
    b.extend(1u32.to_be_bytes());
    b.extend(1u32.to_be_bytes());
    b.extend(bits.to_be_bytes());
    b.extend(mode.to_be_bytes());
    b.extend([0; 8]);
    if layers {
        let mut records = 1u16.to_be_bytes().to_vec();
        records.extend([0; 8]);
        records.extend(1u32.to_be_bytes());
        records.extend(1u32.to_be_bytes());
        records.extend((planes.len() as u16).to_be_bytes());
        for (i, channel) in planes.iter().enumerate() {
            records.extend((i as u16).to_be_bytes());
            records.extend((2 + channel.len() as u32).to_be_bytes());
        }
        records.extend(b"8BIMnorm");
        records.extend([255, 0, 8, 0]);
        records.extend(12u32.to_be_bytes());
        records.extend([0; 8]);
        records.extend(b"\x03RGB");
        for channel in planes {
            records.extend([0, 0]);
            records.extend_from_slice(channel);
        }
        records.resize(records.len().next_multiple_of(4), 0);
        b.extend((records.len() as u32 + 20).to_be_bytes());
        b.extend([0; 8]);
        b.extend(if bits == 32 { b"8BIMLr32" } else { b"8BIMLr16" });
        b.extend((records.len() as u32).to_be_bytes());
        b.extend(records);
    } else {
        b.extend([0; 4]);
    }
    b.extend([0; 2]);
    for channel in planes {
        b.extend_from_slice(channel);
    }
    b
}
#[test]
fn read_deep_layers_and_flat_composites() {
    let temp = tempfile::tempdir().unwrap();
    let path = temp.path().join("read.psd");
    for (depth, bytes, want) in [
        (32, 0.1234567f32.to_be_bytes().to_vec(), 0.1234567f32),
        (16, 32768u16.to_be_bytes().to_vec(), 0.2140482),
        (8, vec![128], 0.2158605),
    ] {
        for (mode, n, layers) in [(3, 3, false), (1, 1, false), (3, 3, true)] {
            if depth == 8 && layers {
                continue;
            }
            std::fs::write(
                &path,
                fixture(depth, mode, &vec![bytes.as_slice(); n], layers),
            )
            .unwrap();
            let doc = load(&path, &CancellationToken::default()).unwrap();
            if layers {
                assert_eq!(doc.layers()[0].name(), "RGB");
            }
            let p = doc.pixel(0, 0).components();
            assert!((p[0] - want).abs() < 0.000002, "{depth} {mode} {p:?}");
        }
    }
}

#[test]
#[ignore = "large input regression: allocates over 512 MiB"]
fn read_past_old_file_limit() {
    use std::io::{Seek, SeekFrom, Write};
    let temp = tempfile::tempdir().unwrap();
    let path = temp.path().join("large.psd");
    let base = fixture(8, 3, &[&[255], &[0], &[0]], false);
    // One unknown image resource before the merged RGB data.
    let n = 256u32 * 1024 * 1024;
    let mut file = std::fs::File::create(&path).unwrap();
    file.write_all(&base[..30]).unwrap();
    file.write_all(&(n + 12).to_be_bytes()).unwrap();
    file.write_all(b"8BIM\x1f\x44\0\0").unwrap();
    file.write_all(&n.to_be_bytes()).unwrap();
    file.seek(SeekFrom::Current(i64::from(n))).unwrap();
    file.write_all(&base[34..]).unwrap();
    drop(file);
    let doc = load(&path, &CancellationToken::default()).unwrap();
    assert_eq!(doc.pixel(0, 0).components(), [1., 0., 0., 1.]);
}

#[test]
fn predicted_rgb16_matches_raw_across_tile_boundary() {
    use flate2::{write::ZlibEncoder, Compression};
    use std::io::Write;
    let temp = tempfile::tempdir().unwrap();
    let path = temp.path().join("predicted.psd");
    let read = |compressed: bool| {
        let mut channels = Vec::new();
        for seed in [51u16, 141, 60000] {
            let mut bytes = Vec::new();
            for y in 0..2 {
                let mut prev = 0u16;
                for x in 0..67 {
                    let v = seed.wrapping_add((x * 3059 + y * 57) as u16);
                    bytes.extend(v.wrapping_sub(prev).to_be_bytes());
                    if compressed {
                        prev = v;
                    }
                }
            }
            if compressed {
                let mut encoder = ZlibEncoder::new(Vec::new(), Compression::fast());
                encoder.write_all(&bytes).unwrap();
                bytes = encoder.finish().unwrap();
            }
            channels.push(bytes);
        }
        let mut data = fixture(
            16,
            3,
            &channels.iter().map(Vec::as_slice).collect::<Vec<_>>(),
            true,
        );
        // Header and the single layer record share the same bounds.
        for offset in [14, 68] {
            data[offset..offset + 4].copy_from_slice(&2u32.to_be_bytes());
            data[offset + 4..offset + 8].copy_from_slice(&67u32.to_be_bytes());
        }
        if compressed {
            let mut at = data.windows(4).position(|b| b == b"\x03RGB").unwrap() + 4;
            for c in channels {
                data[at + 1] = 3;
                at += 2 + c.len();
            }
        }
        std::fs::write(&path, data).unwrap();
        load(&path, &CancellationToken::default()).unwrap()
    };
    let raw = read(false);
    let predicted = read(true);
    for y in 0..2 {
        for x in 0..67 {
            assert_eq!(
                raw.pixel(x, y).components(),
                predicted.pixel(x, y).components()
            );
        }
    }
}

#[test]
#[ignore = "requires a local PSD via DV_OPEN_PSD"]
fn pick_real() {
    let path = std::path::PathBuf::from(std::env::var_os("DV_OPEN_PSD").unwrap());
    let mut doc = load(&path, &CancellationToken::default()).unwrap();
    for y in (0..doc.dimensions().1).step_by(71) {
        for x in (0..doc.dimensions().0).step_by(79) {
            let _ = doc.pick_layer(x,y,0,0).unwrap();
        }
    }
}
