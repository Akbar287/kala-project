#![allow(clippy::unwrap_used)]
//! Menyaring nama pemain (`TEK-21`).

use kala_net::{Rules, clean_name};

fn cleaned(name: &str) -> Option<String> {
    let rules: Rules = ron::from_str(include_str!("../../../assets/data/online.ron")).unwrap();
    clean_name(&rules, name)
}

#[test]
fn tek_21_ordinary_names_pass_untouched() {
    for name in
        ["Sari", "Budi Santoso", "Ñusta-2", "O'Neil", "李小龍", "محمد", "Tai Chi 88", "Assyifa", "Dickinson", "Kasur"]
    {
        let banned = name == "Tai Chi 88";
        assert_eq!(cleaned(name), (!banned).then(|| name.to_owned()), "{name}");
    }
    assert_eq!(cleaned("  Sari   Dewi "), Some("Sari Dewi".into()));
}

#[test]
fn tek_21_bad_names_are_replaced() {
    for name in [
        "anjing",
        "4nj1ng",
        "a n j i n g",
        "ANJIIING",
        "xX_fuck_Xx",
        "$h1t",
        "n1gg3rr",
        "tai 88",
        "tai",
        "si asu",
        "a.s.s",
    ] {
        assert_eq!(cleaned(name), None, "{name}");
    }
    for name in ["", "a", "   ", "--", "nama yang terlalu panjang", "Sari\u{202e}", "<b>Sari", "http://x", "a\nb\u{0}"]
    {
        assert_eq!(cleaned(name), None, "{name:?}");
    }
}
