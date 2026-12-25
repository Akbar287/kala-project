use kala_data::{EntityId, UnitClass};
use xxhash_rust::xxh3::Xxh3;

/// Unit tanpa tujuan.
pub(crate) const NO_GOAL: u32 = u32::MAX;

/// Tabel unit, satu `Vec` per atribut (`TEK-6`). Nomor baris adalah nomor slot di `EntityId`.
#[derive(Debug, Clone, Default)]
pub(crate) struct Units {
    pub generation: Vec<u16>,
    pub alive: Vec<bool>,
    pub class: Vec<UnitClass>,
    pub owner: Vec<u8>,
    pub x: Vec<i32>,
    pub y: Vec<i32>,
    pub face_x: Vec<i8>,
    pub face_y: Vec<i8>,
    /// Petak tujuan bersama satu kelompok, atau `NO_GOAL`.
    pub goal: Vec<u32>,
    /// Tempat berdiri unit ini sendiri di sekitar tujuan.
    pub slot_x: Vec<i32>,
    pub slot_y: Vec<i32>,
    /// Dalam jarak ini dari tujuan, unit langsung menuju tempat berdirinya.
    pub near: Vec<i32>,
    /// Jarak terdekat ke tempat berdiri yang pernah dicapai, dan berapa tick tanpa kemajuan.
    pub best: Vec<i32>,
    pub stall: Vec<u16>,
    free: Vec<u32>,
}

impl Units {
    pub fn len(&self) -> usize {
        self.alive.len()
    }

    pub fn spawn(&mut self, class: UnitClass, owner: u8, x: i32, y: i32) -> Option<EntityId> {
        if let Some(slot) = self.free.pop() {
            let row = slot as usize;
            self.alive[row] = true;
            self.class[row] = class;
            self.owner[row] = owner;
            (self.x[row], self.y[row]) = (x, y);
            (self.face_x[row], self.face_y[row]) = (0, 127);
            self.stop(row);
            return Some(self.id(row));
        }
        if self.len() as u32 >= EntityId::MAX_SLOTS {
            return None;
        }
        self.generation.push(0);
        self.alive.push(true);
        self.class.push(class);
        self.owner.push(owner);
        self.x.push(x);
        self.y.push(y);
        self.face_x.push(0);
        self.face_y.push(127);
        self.goal.push(NO_GOAL);
        self.slot_x.push(0);
        self.slot_y.push(0);
        self.near.push(0);
        self.best.push(0);
        self.stall.push(0);
        Some(self.id(self.len() - 1))
    }

    pub fn despawn(&mut self, id: EntityId) -> bool {
        let Some(row) = self.row(id) else { return false };
        self.alive[row] = false;
        self.generation[row] = (self.generation[row] + 1) & EntityId::GENERATION_MASK;
        self.stop(row);
        self.free.push(id.slot());
        true
    }

    /// Baris untuk ID ini, atau `None` kalau unitnya sudah gugur atau tidak pernah ada.
    pub fn row(&self, id: EntityId) -> Option<usize> {
        let row = id.slot() as usize;
        (row < self.len() && self.alive[row] && self.generation[row] == id.generation()).then_some(row)
    }

    pub fn id(&self, row: usize) -> EntityId {
        EntityId::new(row as u32, self.generation[row])
    }

    pub fn rows(&self) -> impl Iterator<Item = usize> + '_ {
        (0..self.len()).filter(|row| self.alive[*row])
    }

    pub fn stop(&mut self, row: usize) {
        self.goal[row] = NO_GOAL;
        (self.slot_x[row], self.slot_y[row]) = (0, 0);
        (self.near[row], self.best[row], self.stall[row]) = (0, 0, 0);
    }

    pub fn hash_into(&self, hasher: &mut Xxh3) {
        for row in 0..self.len() {
            let words = [
                self.id(row).0,
                u32::from_le_bytes([
                    self.class[row] as u8 | (u8::from(self.alive[row]) << 7),
                    self.owner[row],
                    self.face_x[row].cast_unsigned(),
                    self.face_y[row].cast_unsigned(),
                ]),
                self.x[row].cast_unsigned(),
                self.y[row].cast_unsigned(),
                self.goal[row],
                self.slot_x[row].cast_unsigned(),
                self.slot_y[row].cast_unsigned(),
                self.near[row].cast_unsigned(),
                self.best[row].cast_unsigned(),
                u32::from(self.stall[row]),
            ];
            for word in words {
                hasher.update(&word.to_le_bytes());
            }
        }
        // Urutan slot kosong menentukan ID unit berikutnya, jadi ikut di-hash.
        for slot in &self.free {
            hasher.update(&slot.to_le_bytes());
        }
    }
}
