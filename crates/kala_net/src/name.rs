//! Menyaring nama pemain (`TEK-21`). Nama adalah satu-satunya teks bebas yang dilihat pemain lain.

use crate::Rules;

/// Angka dan tanda yang sering dipakai menyamarkan huruf.
const DISGUISES: [(char, char); 10] = [
    ('0', 'o'),
    ('1', 'i'),
    ('3', 'e'),
    ('4', 'a'),
    ('5', 's'),
    ('7', 't'),
    ('8', 'b'),
    ('@', 'a'),
    ('$', 's'),
    ('!', 'i'),
];

/// Nama yang boleh ditampilkan, atau tidak ada kalau harus diganti.
#[must_use]
pub fn clean(rules: &Rules, raw: &str) -> Option<String> {
    let name = raw.split_whitespace().collect::<Vec<_>>().join(" ");
    let (least, most) = rules.name;
    let length = name.chars().count();
    let allowed = |letter: char| letter.is_alphanumeric() || " .-_'".contains(letter);
    if length < least.into()
        || length > most.into()
        || !name.chars().all(allowed)
        || !name.chars().any(char::is_alphanumeric)
    {
        return None;
    }
    let plain = unmask(&name);
    let joined = runs(&plain);
    let banned = rules.blocked_anywhere.iter().any(|word| {
        let word = runs(word);
        joined.windows(word.len()).any(|part| covers(part, &word))
    }) || words(&plain)
        .iter()
        .any(|word| rules.blocked_words.iter().any(|other| covers(&runs(word), &runs(other))));
    (!banned).then_some(name)
}

/// Huruf kecil tanpa samaran.
fn unmask(name: &str) -> String {
    let real = |letter: char| DISGUISES.iter().find(|(mask, _)| *mask == letter).map_or(letter, |(_, real)| *real);
    name.to_lowercase().chars().map(real).collect()
}

/// Kata-kata di nama ini. Huruf yang dieja satu per satu dihitung satu kata.
fn words(name: &str) -> Vec<String> {
    let mut words = Vec::<String>::new();
    let mut spelling = false;
    for word in name.split(|letter: char| !letter.is_alphanumeric()).filter(|word| !word.is_empty()) {
        let single = word.chars().count() == 1;
        match words.last_mut().filter(|_| single && spelling) {
            Some(last) => last.push_str(word),
            None => words.push(word.to_owned()),
        }
        spelling = single;
    }
    words
}

/// Huruf beserta berapa kali ia diulang: "anjiing" menjadi a1 n1 j1 i2 n1 g1.
fn runs(word: &str) -> Vec<(char, u32)> {
    let mut runs = Vec::<(char, u32)>::new();
    for letter in word.chars().filter(|letter| letter.is_alphanumeric()) {
        match runs.last_mut().filter(|(last, _)| *last == letter) {
            Some((_, count)) => *count += 1,
            None => runs.push((letter, 1)),
        }
    }
    runs
}

/// Hurufnya sama, dan tiap huruf diulang paling sedikit sebanyak di kata terlarang. Dengan begitu
/// "anjiiing" tertangkap, sedangkan Niger tidak.
fn covers(part: &[(char, u32)], word: &[(char, u32)]) -> bool {
    part.len() == word.len() && part.iter().zip(word).all(|((a, many), (b, few))| a == b && many >= few)
}
