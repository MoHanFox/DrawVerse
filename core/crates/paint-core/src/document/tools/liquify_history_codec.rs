//! The existing little-endian field format, streamed in bounded blocks.
use crate::{Error, Result};
use std::{
    io::{self, Read, Write},
    sync::Arc,
};

const VECTORS: usize = 4096;
const BLOCK_VECTORS: usize = 512;

pub(super) fn validate(values: &[[f32; 2]]) -> Result<()> {
    if values.len() != VECTORS
        || values
            .iter()
            .flatten()
            .any(|v| !v.is_finite() || v.abs() > 2_000_000.)
    {
        return Err(Error::HistoryStorage(
            "invalid liquify history displacement".into(),
        ));
    }
    Ok(())
}

pub(super) fn write(writer: &mut dyn Write, values: &[[f32; 2]]) -> io::Result<()> {
    debug_assert_eq!(values.len(), VECTORS);
    let mut bytes = [0; BLOCK_VECTORS * 8];
    for chunk in values.chunks(BLOCK_VECTORS) {
        for (vector, output) in chunk.iter().zip(bytes.chunks_exact_mut(8)) {
            output[..4].copy_from_slice(&vector[0].to_le_bytes());
            output[4..].copy_from_slice(&vector[1].to_le_bytes());
        }
        writer.write_all(&bytes[..chunk.len() * 8])?;
    }
    Ok(())
}

pub(super) fn read(reader: &mut dyn Read, retain: bool) -> Result<Option<Arc<Vec<[f32; 2]>>>> {
    let mut bytes = [0; BLOCK_VECTORS * 8];
    let mut values = retain.then(|| Vec::with_capacity(VECTORS));
    for _ in 0..VECTORS / BLOCK_VECTORS {
        reader
            .read_exact(&mut bytes)
            .map_err(|e| Error::HistoryStorage(e.to_string()))?;
        for vector in bytes.chunks_exact(8) {
            let value = [
                f32::from_le_bytes(vector[..4].try_into().expect("four bytes")),
                f32::from_le_bytes(vector[4..].try_into().expect("four bytes")),
            ];
            if value.iter().any(|v| !v.is_finite() || v.abs() > 2_000_000.) {
                return Err(Error::HistoryStorage(
                    "invalid liquify history displacement".into(),
                ));
            }
            if let Some(values) = &mut values {
                values.push(value);
            }
        }
    }
    Ok(values.map(Arc::new))
}

#[cfg(test)]
#[path = "tests/liquify_history_codec_tests.rs"]
mod tests;
