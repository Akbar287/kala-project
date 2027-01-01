//! Angka untuk aturan khusus bangsa (§7.7). Yang dibuat lebih dulu punya bagiannya sendiri di `rules.ron`:
//! `nomads`, `lakes`, dan `roads`.

use super::{DataError, Resource, Terrain, in_range, invalid, unique};
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SpecialRules {
    pub terraces: TerraceRules,
    pub gifts: GiftRules,
    pub fund: FundRules,
    pub echo: EchoRules,
    pub local: LocalRules,
}

/// Ladang di lereng (`TerraceFarm`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct TerraceRules {
    pub terrain: Vec<Terrain>,
    /// Hasil dasarnya dibanding padang rumput, persen.
    pub percent: i32,
}

/// Objek khas sendiri dan milik sekutu (`DoubleGood`, `SharedGoods`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct GiftRules {
    /// Efek objek khas milik sendiri, persen dari biasanya.
    pub own_percent: i32,
    /// Bagian efek objek khas sekutu yang ikut terasa, persen.
    pub shared_percent: i32,
}

/// Dana abadi (`SovereignFund`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct FundRules {
    /// Bagian hasil Energi yang disimpan, persen.
    pub share_percent: i32,
    /// Kekayaan per menit dari isinya, persen.
    pub yield_percent: i32,
}

/// Kota yang jatuh tetap bekerja lewat jaringan (`DigitalNation`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct EchoRules {
    pub seconds: i32,
}

/// Bonus yang dipilih tiap kota (`LocalBonus`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct LocalRules {
    pub percent: i32,
    /// Kunci teks tiap pilihan dan sumber daya yang ditambahnya.
    pub choices: Vec<(String, Vec<Resource>)>,
}

impl SpecialRules {
    pub(crate) fn validate(&self) -> Result<(), DataError> {
        let item = "rules.ron special";
        in_range(item, "terraces.percent", self.terraces.percent, 1, 300)?;
        in_range(item, "gifts.own_percent", self.gifts.own_percent, 100, 400)?;
        in_range(item, "gifts.shared_percent", self.gifts.shared_percent, 1, 100)?;
        in_range(item, "fund.share_percent", self.fund.share_percent, 1, 100)?;
        in_range(item, "fund.yield_percent", self.fund.yield_percent, 1, 100)?;
        in_range(item, "echo.seconds", self.echo.seconds, 1, 3_600)?;
        in_range(item, "local.percent", self.local.percent, 1, 100)?;
        unique("pilihan bonus lokal", self.local.choices.iter().map(|(id, _)| id))?;
        if self.local.choices.len() < 2 || self.local.choices.iter().any(|(_, goods)| goods.is_empty()) {
            return invalid(item, "bonus lokal butuh paling sedikit dua pilihan yang ada isinya");
        }
        Ok(())
    }
}
