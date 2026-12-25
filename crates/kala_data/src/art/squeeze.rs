//! Pemadat sederhana untuk paket seni: potongan yang berulang diganti rujukan ke belakang.
//!
//! Tiap langkah berisi satu byte panjang (4 bit huruf baru, 4 bit salinan), huruf barunya, lalu jarak
//! salinan dua byte. Membukanya hanya menyalin, jadi cepat di browser.

use crate::DataError;

/// Salinan yang lebih pendek dari ini tidak menghemat apa pun.
const SHORTEST: usize = 4;
const FARTHEST: usize = 0xffff;
/// Batas isi yang dibuka, supaya berkas rusak tidak menghabiskan memori.
const LARGEST: usize = 64 << 20;

/// Memadatkan. Hanya dipakai saat membangun paket, jadi boleh lambat.
#[must_use]
pub fn squeeze(input: &[u8]) -> Vec<u8> {
    let mut out = (input.len() as u32).to_le_bytes().to_vec();
    // Letak terakhir tiap pola empat byte, dan letak sebelumnya dengan pola yang sama.
    let mut latest = vec![usize::MAX; 1 << 16];
    let mut earlier = vec![usize::MAX; input.len()];
    let slot = |at: usize| {
        let word = u32::from_le_bytes([input[at], input[at + 1], input[at + 2], input[at + 3]]);
        (word.wrapping_mul(0x9e37_79b1) >> 16) as usize
    };
    let (mut at, mut fresh) = (0, 0);
    while at + SHORTEST <= input.len() {
        let mut best = (0, 0);
        let mut candidate = latest[slot(at)];
        for _ in 0..48 {
            if candidate == usize::MAX || at - candidate > FARTHEST {
                break;
            }
            let same = input[at..].iter().zip(&input[candidate..]).take_while(|(a, b)| a == b).count();
            if same > best.0 {
                best = (same, at - candidate);
            }
            candidate = earlier[candidate];
        }
        let step = if best.0 >= SHORTEST { best.0 } else { 1 };
        let end = (at + step).min(input.len() + 1 - SHORTEST);
        for (index, earlier) in earlier.iter_mut().enumerate().take(end).skip(at) {
            *earlier = std::mem::replace(&mut latest[slot(index)], index);
        }
        if best.0 >= SHORTEST {
            emit(&mut out, &input[fresh..at], best);
            fresh = at + step;
        }
        at += step;
    }
    if fresh < input.len() {
        emit(&mut out, &input[fresh..], (0, 0));
    }
    out
}

fn emit(out: &mut Vec<u8>, letters: &[u8], (same, distance): (usize, usize)) {
    let copied = same.saturating_sub(SHORTEST - 1);
    out.push(((letters.len().min(15) << 4) | copied.min(15)) as u8);
    extend(out, letters.len());
    out.extend(letters);
    if copied > 0 {
        extend(out, copied);
        out.extend((distance as u16).to_le_bytes());
    }
}

/// Sisa panjang yang tidak muat di 4 bit.
fn extend(out: &mut Vec<u8>, length: usize) {
    if length < 15 {
        return;
    }
    let mut left = length - 15;
    while left >= 255 {
        out.push(255);
        left -= 255;
    }
    out.push(left as u8);
}

/// Membuka hasil `squeeze`. Berkas yang rusak ditolak, tidak membuat panic.
pub fn unsqueeze(input: &[u8]) -> Result<Vec<u8>, DataError> {
    open(input).ok_or(DataError::Packed)
}

fn open(input: &[u8]) -> Option<Vec<u8>> {
    let (head, mut rest) = input.split_at_checked(4)?;
    let size = u32::from_le_bytes(head.try_into().ok()?) as usize;
    if size > LARGEST {
        return None;
    }
    let mut out = Vec::with_capacity(size);
    while let Some((&token, tail)) = rest.split_first() {
        rest = tail;
        let letters = length(usize::from(token >> 4), &mut rest)?;
        let (fresh, tail) = rest.split_at_checked(letters)?;
        out.extend_from_slice(fresh);
        rest = tail;
        let copied = length(usize::from(token & 15), &mut rest)?;
        if copied > 0 {
            let (distance, tail) = rest.split_at_checked(2)?;
            rest = tail;
            let distance = usize::from(u16::from_le_bytes([distance[0], distance[1]]));
            let from = out.len().checked_sub(distance).filter(|_| distance > 0)?;
            for index in from..from + copied + SHORTEST - 1 {
                out.push(out[index]);
            }
        }
        if out.len() > size {
            return None;
        }
    }
    (out.len() == size).then_some(out)
}

fn length(short: usize, rest: &mut &[u8]) -> Option<usize> {
    let mut total = short;
    let mut more = if short == 15 { 255 } else { 0 };
    while more == 255 {
        let (&next, tail) = rest.split_first()?;
        *rest = tail;
        total += usize::from(next);
        more = next;
    }
    (total <= LARGEST).then_some(total)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn seni_9_squeeze_returns_the_same_bytes() {
        let mut noise = 7_u32;
        let mut samples = vec![Vec::new(), vec![1], vec![9; 5_000], (0..=255).collect::<Vec<u8>>()];
        samples.push((0..90_000_u32).map(|at| (at % 300 / 2) as u8).collect());
        samples.push(
            std::iter::repeat_with(|| {
                noise = noise.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
                (noise >> 24) as u8 & 31
            })
            .take(20_000)
            .collect(),
        );
        for sample in samples {
            assert_eq!(unsqueeze(&squeeze(&sample)).expect("terbaca"), sample);
        }
    }

    #[test]
    fn seni_9_broken_packs_are_rejected() {
        let packed = squeeze(&[5; 400]);
        for cut in 0..packed.len() {
            assert!(unsqueeze(&packed[..cut]).is_err());
        }
        assert!(unsqueeze(&[4, 0, 0, 0, 1, 9, 9]).is_err(), "rujukan ke luar isi");
        assert!(unsqueeze(&[255, 255, 255, 255, 0]).is_err(), "ukuran tidak masuk akal");
    }
}
