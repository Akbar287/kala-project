//! Hash keadaan. Semua nilai dijadikan kata 32 bit dulu, jadi hasilnya tidak bergantung pada mesin.

use kala_data::{Formation, Stance};
use xxhash_rust::xxh3::Xxh3;

/// Nilai yang bisa ikut di-hash. Sengaja tidak ada untuk `usize` (`TEK-3`).
pub(crate) trait Word: Copy {
    fn word(self) -> u32;
}

macro_rules! words {
    ($($type:ty => |$value:ident| $body:expr;)*) => {
        $(impl Word for $type {
            fn word(self) -> u32 {
                let $value = self;
                $body
            }
        })*
    };
}

words! {
    u8 => |v| u32::from(v);
    u16 => |v| u32::from(v);
    u32 => |v| v;
    i8 => |v| i32::from(v).cast_unsigned();
    i16 => |v| i32::from(v).cast_unsigned();
    i32 => |v| v.cast_unsigned();
    bool => |v| u32::from(v);
    Stance => |v| v as u32;
    Formation => |v| v as u32;
}

/// Pengumpul kata dengan buffer, supaya XXH3 tidak dipanggil per kata.
pub(crate) struct Hasher {
    inner: Xxh3,
    buffer: Vec<u8>,
}

impl Hasher {
    pub fn new() -> Self {
        Self { inner: Xxh3::new(), buffer: Vec::with_capacity(4096) }
    }

    pub fn word(&mut self, value: u32) {
        self.buffer.extend_from_slice(&value.to_le_bytes());
        if self.buffer.len() >= 4096 {
            self.inner.update(&self.buffer);
            self.buffer.clear();
        }
    }

    pub fn wide(&mut self, value: u64) {
        self.word(value as u32);
        self.word((value >> 32) as u32);
    }

    pub fn bytes(&mut self, bytes: &[u8]) {
        self.inner.update(&self.buffer);
        self.buffer.clear();
        self.inner.update(bytes);
    }

    pub fn finish(mut self) -> u64 {
        self.inner.update(&self.buffer);
        self.inner.digest()
    }
}
