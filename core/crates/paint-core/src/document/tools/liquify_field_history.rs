//! Budgeted immutable field deltas, with the existing checked blob as fallback.
use super::{history_codec, Field, MAX_FIELD_TILES};
use crate::{history_storage::Payload, Error, Result, TileCoord};
use paint_storage::ScratchSpace;
use std::{io::Write, sync::Arc};

#[derive(Debug)]
struct Change {
    key: TileCoord,
    values: [Option<Arc<Vec<[f32; 2]>>>; 2],
}

#[derive(Debug)]
pub(super) struct FieldHistory(Backing);

#[derive(Debug)]
enum Backing {
    References(Vec<Change>),
    Encoded(Payload),
}

impl FieldHistory {
    pub(super) fn capture(
        keys: &[TileCoord],
        before: &Field,
        after: &Field,
        memory_limit: usize,
        storage: Arc<ScratchSpace>,
    ) -> Result<Self> {
        // Charge every side independently even when records share an allocation.
        // Vec capacity, not length, is the memory kept alive by each Arc.
        let mut bytes = 128usize.saturating_add(keys.len().saturating_mul(size_of::<Change>()));
        for key in keys {
            for values in [before.get(key), after.get(key)].into_iter().flatten() {
                bytes = bytes.saturating_add(
                    64usize.saturating_add(values.capacity().saturating_mul(size_of::<[f32; 2]>())),
                );
            }
        }
        if bytes <= memory_limit {
            let mut changes = Vec::new();
            changes
                .try_reserve_exact(keys.len())
                .map_err(|_| Error::ResourceLimit("liquify field history references"))?;
            for key in keys {
                let values = [before.get(key).cloned(), after.get(key).cloned()];
                for value in values.iter().flatten() {
                    history_codec::validate(value)?;
                }
                changes.push(Change { key: *key, values });
            }
            return Ok(Self(Backing::References(changes)));
        }
        Ok(Self(Backing::Encoded(Payload::blob_in(
            memory_limit,
            storage,
            |writer| {
                writer.write_all(&(keys.len() as u32).to_le_bytes())?;
                for key in keys {
                    write_change(writer, *key, [before.get(key), after.get(key)])?;
                }
                Ok(())
            },
        )?)))
    }

    pub(super) fn restore(&self, field: &mut Field, redo: bool) -> Result<()> {
        match &self.0 {
            Backing::References(changes) => {
                // Both sides were validated before capture. A retained Arc is
                // immutable; subsequent edits allocate a new field tile.
                for change in changes {
                    set(field, change.key, change.values[usize::from(redo)].clone());
                }
                Ok(())
            }
            Backing::Encoded(payload) => payload.read_blob(|reader| {
                let mut bytes = [0; 4];
                let read_u32 = |reader: &mut dyn std::io::Read, bytes: &mut [u8; 4]| {
                    reader
                        .read_exact(bytes)
                        .map_err(|e| Error::HistoryStorage(e.to_string()))?;
                    Ok::<_, Error>(u32::from_le_bytes(*bytes))
                };
                let count = read_u32(reader, &mut bytes)? as usize;
                if count > MAX_FIELD_TILES * 2 {
                    return Err(Error::HistoryStorage(
                        "invalid liquify history count".into(),
                    ));
                }
                for _ in 0..count {
                    let key = TileCoord {
                        x: read_u32(reader, &mut bytes)?,
                        y: read_u32(reader, &mut bytes)?,
                    };
                    for side in 0..2 {
                        let mut present = [0];
                        reader
                            .read_exact(&mut present)
                            .map_err(|e| Error::HistoryStorage(e.to_string()))?;
                        let value = match present[0] {
                            0 => None,
                            1 => history_codec::read(reader, side == usize::from(redo))?,
                            _ => {
                                return Err(Error::HistoryStorage(
                                    "invalid liquify history flag".into(),
                                ))
                            }
                        };
                        if side == usize::from(redo) {
                            set(field, key, value);
                        }
                    }
                }
                Ok(())
            }),
        }
    }

    pub(super) fn disk_bytes(&self) -> u64 {
        match &self.0 {
            Backing::References(_) => 0,
            Backing::Encoded(payload) => payload.disk_bytes(),
        }
    }

    #[cfg(test)]
    pub(super) fn encoded_for_test(payload: Payload) -> Self {
        Self(Backing::Encoded(payload))
    }

    #[cfg(test)]
    pub(super) fn truncate_for_test(&mut self) {
        if let Backing::References(changes) = &self.0 {
            let payload = Payload::blob_in(usize::MAX, ScratchSpace::system(), |writer| {
                writer.write_all(&(changes.len() as u32).to_le_bytes())?;
                for change in changes {
                    write_change(
                        writer,
                        change.key,
                        change.values.each_ref().map(Option::as_ref),
                    )?;
                }
                Ok(())
            })
            .unwrap();
            self.0 = Backing::Encoded(payload);
        }
        let Backing::Encoded(payload) = &mut self.0 else {
            unreachable!()
        };
        payload.truncate_for_test();
    }
}

fn set(field: &mut Field, key: TileCoord, value: Option<Arc<Vec<[f32; 2]>>>) {
    if let Some(value) = value {
        field.insert(key, value);
    } else {
        field.remove(&key);
    }
}

fn write_change(
    writer: &mut dyn Write,
    key: TileCoord,
    values: [Option<&Arc<Vec<[f32; 2]>>>; 2],
) -> std::io::Result<()> {
    writer.write_all(&key.x.to_le_bytes())?;
    writer.write_all(&key.y.to_le_bytes())?;
    for values in values {
        writer.write_all(&[u8::from(values.is_some())])?;
        if let Some(values) = values {
            history_codec::write(writer, values)?;
        }
    }
    Ok(())
}

#[cfg(test)]
#[path = "tests/liquify_field_history_tests.rs"]
mod tests;
