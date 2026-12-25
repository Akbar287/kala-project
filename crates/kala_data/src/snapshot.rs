use crate::UnitClass;
use thiserror::Error;

const MAGIC: [u8; 4] = *b"KALA";
const VERSION: u32 = 1;
const HEADER_BYTES: usize = 7 * 4;
const BYTES_PER_UNIT: usize = 4 * 4;

/// Kepala snapshot. Semua lebar tetap, tanpa `usize` (`TEK-3`).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct SnapshotHeader {
    pub tick: u32,
    pub count: u32,
    /// Tick saat `hash` terakhir dihitung.
    pub hash_tick: u32,
    pub hash: u64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Error)]
pub enum SnapshotError {
    #[error("snapshot terpotong: {got} byte, butuh {need}")]
    Truncated { got: usize, need: usize },
    #[error("bukan snapshot Kala")]
    BadMagic,
    #[error("versi snapshot {0} tidak dikenal")]
    BadVersion(u32),
}

/// Menulis snapshot ke buffer yang dipakai ulang.
///
/// Urutan kolomnya: ID, posisi x, posisi y, rupa. Semua kata 4 byte little-endian.
pub struct SnapshotWriter<'a> {
    out: &'a mut Vec<u8>,
}

impl<'a> SnapshotWriter<'a> {
    pub fn begin(out: &'a mut Vec<u8>, header: SnapshotHeader) -> Self {
        out.clear();
        out.extend_from_slice(&MAGIC);
        let hash = header.hash.to_le_bytes();
        for word in [VERSION, header.tick, header.count, header.hash_tick] {
            out.extend_from_slice(&word.to_le_bytes());
        }
        out.extend_from_slice(&hash);
        Self { out }
    }

    pub fn ids(&mut self, values: impl Iterator<Item = u32>) {
        self.out.extend(values.flat_map(u32::to_le_bytes));
    }

    pub fn positions(&mut self, values: impl Iterator<Item = i32>) {
        self.out.extend(values.flat_map(i32::to_le_bytes));
    }

    pub fn looks(&mut self, values: impl Iterator<Item = (UnitClass, u8, i8, i8)>) {
        self.out
            .extend(values.flat_map(|(class, owner, x, y)| [class as u8, owner, x.cast_unsigned(), y.cast_unsigned()]));
    }
}

/// Snapshot yang sudah dibaca, satu kolom per atribut.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Snapshot {
    pub header: SnapshotHeader,
    pub ids: Vec<u32>,
    pub x: Vec<i32>,
    pub y: Vec<i32>,
    /// Byte 0 kelas, byte 1 pemilik, byte 2 dan 3 arah hadap (x, y) sebagai `i8`.
    pub looks: Vec<[u8; 4]>,
}

impl Snapshot {
    /// Membaca ulang ke buffer yang sama supaya tidak ada alokasi per snapshot.
    pub fn read(&mut self, bytes: &[u8]) -> Result<(), SnapshotError> {
        let truncated = |need| SnapshotError::Truncated { got: bytes.len(), need };
        let (words, _) = bytes.as_chunks::<4>();
        let head: &[[u8; 4]; HEADER_BYTES / 4] = words.first_chunk().ok_or(truncated(HEADER_BYTES))?;
        if head[0] != MAGIC {
            return Err(SnapshotError::BadMagic);
        }
        let word = |index: usize| u32::from_le_bytes(head[index]);
        if word(1) != VERSION {
            return Err(SnapshotError::BadVersion(word(1)));
        }
        let count = word(3) as usize;
        let need = count.saturating_mul(BYTES_PER_UNIT).saturating_add(HEADER_BYTES);
        if bytes.len() < need {
            return Err(truncated(need));
        }
        self.header = SnapshotHeader {
            tick: word(2),
            count: word(3),
            hash_tick: word(4),
            hash: u64::from(word(5)) | (u64::from(word(6)) << 32),
        };
        let column = |index: usize| words[HEADER_BYTES / 4 + index * count..][..count].iter().copied();
        refill(&mut self.ids, column(0).map(u32::from_le_bytes));
        refill(&mut self.x, column(1).map(i32::from_le_bytes));
        refill(&mut self.y, column(2).map(i32::from_le_bytes));
        refill(&mut self.looks, column(3));
        Ok(())
    }
}

fn refill<T>(target: &mut Vec<T>, values: impl Iterator<Item = T>) {
    target.clear();
    target.extend(values);
}
