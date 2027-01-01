#![allow(clippy::unwrap_used, reason = "test")]
//! Aturan khusus bangsa (`BGS-19`) untuk lahan, ilmu, dan pemasukan.

mod common;

use common::{Game, nation_file};
use kala_data::{BuildingKind, Command, Deposit, EntityId, Focus, Pact, Resource, SiteRefusal, Stance, Terrain};

const SIDE: u32 = 96;

fn paint(game: &mut Game, terrain: Terrain, columns: std::ops::Range<u32>, rows: std::ops::Range<u32>) {
    for cell in rows.flat_map(|y| columns.clone().map(move |x| y * SIDE + x)) {
        game.world.set_terrain(cell, terrain);
    }
}

fn output(game: &Game, id: EntityId) -> i32 {
    game.shown(0, id).output.unwrap().value
}

/// Bangunan dengan pekerja sebanyak tempatnya, sudah bekerja.
fn staffed(game: &mut Game, kind: BuildingKind, at: (i32, i32), hands: i32) -> EntityId {
    let site = game.place(0, kind, at.0, at.1);
    let crew = game.workers(0, hands, at.0 - 2, at.1 + 4);
    game.work(0, &crew, site);
    game.run(15);
    site
}

// TerraceFarm

#[test]
fn bgs_19_terrace_farms_grow_on_mountains_at_full_yield() {
    let slopes = |bonuses: &str| {
        let mut game = Game::nation(bonuses);
        game.world.set_age(0, 2);
        paint(&mut game, Terrain::Mountain, 28..40, 16..30);
        game.run(1);
        game
    };
    let refusal = |game: &Game, kind| game.world.site_refusal(0, kind, 28, 20);
    assert_eq!(refusal(&slopes(""), BuildingKind::Farm), Some(SiteRefusal::Ground), "bangsa lain tetap tidak bisa");
    let mut game = slopes("(effect: Rule(TerraceFarm))");
    assert_eq!(refusal(&game, BuildingKind::Farm), None);
    assert_eq!(refusal(&game, BuildingKind::Ranch), Some(SiteRefusal::Ground), "hanya ladang");
    let high = staffed(&mut game, BuildingKind::Farm, (28, 20), 5);
    let low = staffed(&mut game, BuildingKind::Farm, (22, 28), 5);
    assert_eq!(output(&game, high), output(&game, low), "hasilnya sama dengan padang rumput");
}

// FreeFirstTech

fn techs(game: &Game, at: BuildingKind) -> Vec<u8> {
    game.world.researchable(0, at)
}

#[test]
fn bgs_19_the_first_research_of_every_age_is_free() {
    let mut game = Game::nation("(effect: Rule(FreeFirstTech))");
    let mut plain = Game::nation("");
    for game in [&mut game, &mut plain] {
        game.world.set_age(0, 3);
        game.place(0, BuildingKind::University, 26, 20);
        game.run(1);
    }
    let school = game.world.building_ids(0, Some(BuildingKind::University))[0];
    let list = techs(&game, BuildingKind::University);
    let (first, second) = (list[0], list[1]);
    let stocks = |game: &Game| game.world.player(0).stock();
    let before = stocks(&game);
    assert!(plain.world.research_cost(0, first).total() > 0);
    assert_eq!(game.world.research_cost(0, first).total(), 0);
    let wait = |game: &Game| {
        let panel = game.world.panel(0, &[school]);
        panel.buttons.iter().find(|button| button.verb == "action-research").unwrap().seconds
    };
    assert_eq!(wait(&game), wait(&plain), "waktunya tetap");
    game.order(0, Command::Research { building: school, tech: first });
    assert_eq!(stocks(&game), before, "gratis");
    let price = game.world.research_cost(0, second).total();
    assert_eq!(price, plain.world.research_cost(0, second).total(), "yang kedua berbayar");

    // Yang dibatalkan boleh dipakai lagi, dan zaman baru memberi jatah baru.
    game.order(0, Command::Cancel { building: school, index: 0 });
    assert_eq!(game.world.research_cost(0, second).total(), 0);
    game.order(0, Command::Research { building: school, tech: second });
    assert!(game.world.research_cost(0, first).total() > 0);
    game.world.set_age(0, 4);
    assert_eq!(game.world.research_cost(0, first).total(), 0, "zaman berikutnya");
    assert!(game.world.advance_cost(0).unwrap().total() > 0, "naik zaman tidak pernah gratis");
}

// DoubleGood

#[test]
fn bgs_19_heirlooms_of_a_double_nation_work_twice() {
    let income = |bonuses: &str| {
        let mut game = Game::nations(&[("ZZZ", nation_file("ZZZ", bonuses, "Food"))]);
        game.world.set_age(0, 3);
        game.run(3);
        game.income(0, Resource::Food)
    };
    let normal = income("");
    assert!(normal > 0);
    assert_eq!(income("(effect: Rule(DoubleGood))"), normal * 2);
}

// SharedGoods

#[test]
fn bgs_19_half_of_an_allys_heirloom_reaches_a_sharing_nation() {
    let start = |bonuses: &str| {
        let mut game = Game::nations(&[
            ("ZZZ", nation_file("ZZZ", bonuses, "Military")),
            ("YYY", nation_file("YYY", "", "Food")),
            ("XXX", nation_file("XXX", "(effect: Rule(DoubleGood))", "Food")),
        ]);
        (0..3).for_each(|player| game.world.set_age(player, 3));
        game.run(3);
        game
    };
    let food = |game: &Game, player| game.income(player, Resource::Food);
    let mut game = start("(effect: Rule(SharedGoods))");
    assert_eq!(food(&game, 0), 0, "belum bersekutu");
    let whole = food(&game, 1);
    game.world.settle_pact(0, 1, Pact::Alliance);
    game.run(3);
    assert_eq!(food(&game, 0), whole / 2);
    assert_eq!(food(&game, 1), whole, "milik sekutunya tidak berkurang");
    game.world.settle_pact(0, 2, Pact::Alliance);
    game.run(3);
    assert_eq!(food(&game, 0), whole / 2 + food(&game, 2) / 2, "dari dua sekutu");
    game.world.settle_pact(0, 1, Pact::War);
    game.run(3);
    assert_eq!(food(&game, 0), food(&game, 2) / 2, "hilang bersama persekutuannya");
    let mut plain = start("");
    plain.world.settle_pact(0, 1, Pact::Alliance);
    plain.run(3);
    assert_eq!(food(&plain, 0), 0, "bangsa lain tidak mendapatnya");
}

// SovereignFund

#[test]
fn bgs_19_a_sovereign_fund_saves_energy_and_pays_wealth() {
    let wells = |bonuses: &str| {
        let mut game = Game::nation(bonuses);
        game.world.set_age(0, 7);
        game.world.set_deposit(25 * SIDE + 28, Some(Deposit::Oil), 60_000);
        game.run(1);
        staffed(&mut game, BuildingKind::EnergyWell, (29, 26), 6);
        game
    };
    let (mut fund, mut plain) = (wells("(effect: Rule(SovereignFund))"), wells(""));
    let energy = |game: &Game| game.income(0, Resource::Energy);
    assert!((energy(&plain) * 90 / 100).abs_diff(energy(&fund)) <= 1, "sepersepuluh masuk dana");
    fund.run(600);
    plain.run(600);
    let extra = fund.income(0, Resource::Wealth) - plain.income(0, Resource::Wealth);
    let saved = energy(&plain) * 10 / 10;
    assert!(extra.abs_diff(saved * 3 / 100) <= 1, "{extra} per menit dari dana {saved}");
    let town = fund.town(0);
    let note = |game: &Game| game.shown(0, town).notes.into_iter().find(|note| note.key == "note-fund");
    assert!((note(&fund).unwrap().value - saved).abs() <= saved / 20, "{:?}", note(&fund));
    assert!(note(&plain).is_none());
}

// DigitalNation

/// Kota pemain 0 dikosongkan lalu direbut pemain ini.
fn take(game: &mut Game, town: EntityId, by: u8) {
    let guard = game.kind("swordsman");
    let foes = game.world.ids().into_iter().filter(|id| game.world.kind_of(*id) == Some(guard)).collect::<Vec<_>>();
    foes.into_iter().for_each(|id| _ = game.world.despawn(id));
    game.world.hurt_building(town, 100_000);
    let units = (0..3).map(|step| game.unit(guard, by, 20 + step, 25)).collect();
    game.order(by, Command::Stance { units, stance: Stance::HoldFire });
    let fell = (0..30).any(|_| {
        game.run(1);
        game.world.owner(town) == Some(by)
    });
    assert!(fell, "kotanya berpindah tangan");
    game.run(1);
}

#[test]
fn bgs_19_a_fallen_city_of_a_digital_nation_teaches_for_five_minutes_once() {
    let fallen = |bonuses: &str| {
        let mut game = Game::nation(bonuses);
        game.world.set_age(0, 3);
        game.world.place_building(0, BuildingKind::TownCenter, 46, 46, true).unwrap();
        game.run(1);
        staffed(&mut game, BuildingKind::University, (26, 20), 6);
        let before = game.income(0, Resource::Knowledge);
        assert!(before > 0);
        let town = game.town(0);
        take(&mut game, town, 1);
        (game, before, town)
    };
    let (plain, _, _) = fallen("");
    assert_eq!(plain.income(0, Resource::Knowledge), 0);
    let (mut game, before, town) = fallen("(effect: Rule(DigitalNation))");
    assert!(game.income(0, Resource::Knowledge).abs_diff(before) <= 1, "pengetahuannya tetap mengalir");
    game.run(295);
    assert!(game.income(0, Resource::Knowledge).abs_diff(before) <= 1, "belum lima menit");
    game.run(6);
    assert_eq!(game.income(0, Resource::Knowledge), 0, "berhenti setelah lima menit");

    // Kota yang sama tidak memberi dua kali.
    take(&mut game, town, 0);
    game.run(100);
    take(&mut game, town, 1);
    assert_eq!(game.income(0, Resource::Knowledge), 0);
}

// DualSpecialization

#[test]
fn bgs_19_the_first_city_may_hold_two_full_specializations() {
    let mut game = Game::nation("(effect: Rule(DualSpecialization))");
    game.world.set_age(0, 3);
    let second = game.world.place_building(0, BuildingKind::TownCenter, 46, 20, true).unwrap();
    game.run(1);
    let farm = staffed(&mut game, BuildingKind::Farm, (26, 20), 5);
    let school = staffed(&mut game, BuildingKind::University, (14, 20), 6);
    let (plain_food, plain_lore) = (output(&game, farm), output(&game, school));
    let first = game.town(0);
    game.order(0, Command::Specialize { city: first, focus: Focus::Farming });
    game.order(0, Command::Specialize { city: first, focus: Focus::Science });
    game.run(61);
    let bonus = 100 + game.world.data().rules.focus.percent;
    assert!((plain_food * bonus / 100).abs_diff(output(&game, farm)) <= 1, "pertanian penuh");
    assert!((plain_lore * bonus / 100).abs_diff(output(&game, school)) <= 1, "ilmu penuh");
    let active = |game: &Game, city: EntityId| {
        let panel = game.world.panel(0, &[city]);
        let on = panel.buttons.into_iter().filter(|button| button.verb == "action-focus" && button.active);
        on.map(|button| button.key).collect::<Vec<_>>()
    };
    assert_eq!(active(&game, first), ["focus-farming", "focus-science"]);

    // Pilihan ketiga menggantikan yang paling lama.
    game.order(0, Command::Specialize { city: first, focus: Focus::Trade });
    assert_eq!(active(&game, first), ["focus-trade", "focus-science"]);

    // Kota lain hanya punya satu.
    game.order(0, Command::Specialize { city: second, focus: Focus::Farming });
    game.order(0, Command::Specialize { city: second, focus: Focus::Science });
    assert_eq!(active(&game, second), ["focus-science"]);
}

// LocalBonus

#[test]
fn bgs_19_every_city_picks_one_local_bonus() {
    let mut game = Game::nation("(effect: Rule(LocalBonus))");
    game.world.set_age(0, 3);
    let town = game.town(0);
    let farm = staffed(&mut game, BuildingKind::Farm, (26, 20), 5);
    let plain = output(&game, farm);
    let choices = |game: &Game| {
        let panel = game.world.panel(0, &[town]);
        panel.buttons.into_iter().filter(|button| button.verb == "action-choose").collect::<Vec<_>>()
    };
    let list = choices(&game);
    assert_eq!(list.len(), 3, "satu dari tiga");
    game.order(0, Command::from_hex(list[0].command.as_ref().unwrap()).unwrap());
    game.run(1);
    let percent = 100 + game.world.data().rules.special.local.percent;
    assert!((plain * percent / 100).abs_diff(output(&game, farm)) <= 1, "{plain} jadi {}", output(&game, farm));
    assert!(choices(&game).is_empty(), "sekali pilih");
    game.order(0, Command::Choose { site: town, choice: 1 });
    assert!((plain * percent / 100).abs_diff(output(&game, farm)) <= 1, "pilihannya tidak bisa diganti");
    assert!(game.shown(0, town).notes.iter().any(|note| note.key == list[0].key), "pilihannya tertulis di kotanya");

    let mut plain = Game::nation("");
    let town = plain.town(0);
    plain.order(0, Command::Choose { site: town, choice: 0 });
    assert!(plain.shown(0, town).notes.is_empty(), "bangsa lain tidak bisa memilih");
}
