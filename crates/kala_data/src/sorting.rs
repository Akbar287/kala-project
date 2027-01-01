//! Pengurut yang hemat ukuran Wasm. `sort_by_key` dari pustaka standar disalin compiler untuk tiap
//! pemanggilnya, 5 sampai 40 KB masing-masing. Di sini satu salinan dipakai semua daftar yang jenis isinya
//! sama. Algoritmanya tetap yang standar dan stabil, jadi hasilnya juga sama.

use std::cmp::Ordering;

/// Sama dengan `slice::sort_by_key`.
pub fn sort_by_key<T, K: Ord>(list: &mut [T], mut key: impl FnMut(&T) -> K) {
    sort_by(list, &mut |a, b| key(a).cmp(&key(b)));
}

/// Sama dengan `slice::sort_by`.
pub fn sort_by<T>(list: &mut [T], order: &mut dyn FnMut(&T, &T) -> Ordering) {
    list.sort_by(|a, b| order(a, b));
}

#[cfg(test)]
mod tests {
    use super::sort_by_key;

    #[test]
    fn tek_4_equal_keys_keep_their_order() {
        let mut list: Vec<(u32, u32)> = (0..500).map(|index| (index * 7919 % 13, index)).collect();
        sort_by_key(&mut list, |(key, _)| *key);
        assert!(list.is_sorted(), "yang kuncinya sama tetap berurutan");
    }
}
