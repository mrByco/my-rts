//! The map is owned once. Each town borrows it exclusively for its simulation
//! step. Orders, buildings and inventories stay with the town.
use crate::sim::*;
use macroquad::prelude::*;
use std::collections::{HashSet, VecDeque};

pub const LO: i32 = -96;
pub const HI: i32 = 159;
pub const HOMES: [IVec2; 8] = [
    ivec2(5, -15),
    ivec2(30, -14),
    ivec2(-10, 14),
    ivec2(17, 16),
    ivec2(69, -15),
    ivec2(94, -14),
    ivec2(54, 14),
    ivec2(81, 16),
];
pub const NAMES: [&str; 8] = [
    "Borókás",
    "Révfalva",
    "Fenyőliget",
    "Sólyomvár",
    "Hársfalva",
    "Berek",
    "Tölgyes",
    "Kőrév",
];
pub const COLORS: [u32; 8] = [
    0x65c9ff, 0xff8069, 0xf5c858, 0x85e89a, 0xd5a3ff, 0x5ef3d8, 0xff99cf, 0xffac55,
];
pub struct Town {
    pub w: World,
    pub stalled: f32,
    last: u32,
    last_build: u32,
    blocked: f32,
    pub hp: f32,
    pub army: usize,
    pub sent: u32,
}
pub struct League {
    pub map: World,
    pub towns: Vec<Town>,
    pub steps: u64,
    pub war: bool,
    pub losses: u32,
}

impl World {
    pub fn frontier() -> Self {
        let mut w = Self::village();
        w.sites.clear();
        w.workers.clear();
        w.rack = Rack::initial();
        w.measured = true;
        w.food = 8;
        w.bread = 6;
        w.fish = 4;
        w.place(ivec2(-3, 1), 8);
        let tower = &mut w.sites[0];
        tower.delivered = tower.cost().total();
        let mut starts: Vec<_> = w
            .terrain
            .keys()
            .copied()
            .filter(|p| {
                w.terrain[p] == 0 && !w.trees.contains(p) && *p != tower.pos && *p != IVec2::ZERO
            })
            .collect();
        starts.sort_by_key(|p| (hex_dist2(*p, IVec2::ZERO), p.x, p.y));
        w.workers.extend(
            starts
                .into_iter()
                .take(36)
                .map(|p| Worker::new(p.as_vec2())),
        );
        w.start_piles();
        w.change_crew(Kit::Spade, 2);
        w.change_crew(Kit::Hammer, 2);
        w
    }
    pub fn play() -> Self {
        let mut w = Self::frontier();
        w.enable_rival();
        let t = &mut w.rival.as_mut().unwrap().town;
        t.measured = true;
        t.workers.extend((0..26).map(|_| Worker::new(Vec2::ZERO)));
        t.change_crew(Kit::Spade, 2);
        t.change_crew(Kit::Hammer, 2);
        w
    }
    fn exchange_map(&mut self, other: &mut Self) {
        use std::mem::swap;
        swap(&mut self.terrain, &mut other.terrain);
        swap(&mut self.trees, &mut other.trees);
        swap(&mut self.saplings, &mut other.saplings);
        swap(&mut self.stone_nodes, &mut other.stone_nodes);
        swap(&mut self.deposits, &mut other.deposits);
        swap(&mut self.plots, &mut other.plots);
    }
}
fn bare(w: &mut World) {
    w.enemy.alive = false;
    w.enemy.raids_enabled = false;
    w.enemy.towers.clear();
    w.soldiers.clear();
    w.shared = true;
    w.measured = true;
    w.terrain.clear();
    w.stone_nodes.clear();
    w.trees.clear();
    w.deposits.clear();
}
impl League {
    pub fn new(count: usize) -> Self {
        let mut map = World::new();
        bare(&mut map);
        let mut towns = vec![];
        for &home in &HOMES[..count] {
            let mut w = World::frontier();
            bare(&mut w);
            w.home = home;
            for a in &mut w.workers {
                a.pos += home.as_vec2();
                if let Job::PickKit(_, Some(p)) = &mut a.job {
                    *p += home;
                }
            }
            for s in &mut w.sites {
                s.pos += home;
            }
            for p in &mut w.piles {
                p.pos += home;
            }
            towns.push(Town {
                w,
                stalled: 0.,
                last: 0,
                last_build: 0,
                blocked: 0.,
                hp: 500.,
                army: 0,
                sent: 0,
            });
        }
        let template = World::new();
        for x in LO..=HI {
            for y in LO..=HI {
                let p = ivec2(x, y);
                let q = (p + IVec2::splat(N)).rem_euclid(IVec2::splat(64)) - IVec2::splat(N);
                let mut r = hash(p);
                r = (r ^ (r >> 16)).wrapping_mul(0x7feb352d);
                r = (r ^ (r >> 15)).wrapping_mul(0x846ca68b);
                r ^= r >> 16;
                let yard = towns
                    .iter()
                    .any(|t| hex_dist2(p, t.w.home) <= 20 || t.w.piles.iter().any(|s| s.pos == p));
                let kind = if yard {
                    0
                } else {
                    match template.terrain[&q] {
                        1 => 1,
                        8 => 8,
                        _ if r.is_multiple_of(53) => 7,
                        _ => 0,
                    }
                };
                map.terrain.insert(p, kind);
                if kind == 7 {
                    map.stone_nodes.insert(p, STONE_PER_ROCK);
                }
                if kind == 8 {
                    map.deposits.insert(p, template.deposits[&q]);
                }
                if kind == 0 && !yard && r % 100 < 24 {
                    map.trees.insert(p);
                }
            }
        }
        // A small exposed seam supports the first smelter. The larger
        // mountain ranges are shared and take longer to reach.
        for (i, t) in towns.iter().enumerate() {
            let home = t.w.home;
            let peak = map
                .terrain
                .keys()
                .copied()
                .filter(|&p| {
                    (72..=121).contains(&hex_dist2(p, home))
                        && map.terrain[&p] == 0
                        && HEX_DIRS
                            .iter()
                            .all(|d| map.terrain.get(&(p + *d)) == Some(&0))
                })
                .min_by_key(|p| {
                    (
                        hex_dist2(*p, home + ivec2(if i % 2 == 0 { -9 } else { 9 }, 0)),
                        p.x,
                        p.y,
                    )
                })
                .unwrap();
            for (p, ore) in [
                (peak, OreKind::Iron),
                (peak + IVec2::Y, OreKind::Coal),
                (peak + IVec2::X, OreKind::Iron),
            ] {
                map.trees.remove(&p);
                map.terrain.insert(p, 8);
                map.deposits.insert(
                    p,
                    Deposit {
                        ore: Some(ore),
                        amount: ORE_PER_DEPOSIT,
                        prospected: false,
                    },
                );
            }
        }
        let mut seen = HashSet::from([HOMES[0]]);
        let mut queue = VecDeque::from([HOMES[0]]);
        while let Some(p) = queue.pop_front() {
            for d in HEX_DIRS {
                let q = p + d;
                if map.terrain.get(&q) == Some(&0) && seen.insert(q) {
                    queue.push_back(q);
                }
            }
        }
        map.terrain.iter_mut().for_each(|(p, t)| {
            if *t == 0 && !seen.contains(p) {
                *t = 7
            }
        });
        map.trees.retain(|p| seen.contains(p));
        for t in &towns {
            assert!(seen.contains(&t.w.home));
            map.plots.insert(t.w.home);
            for s in &t.w.sites {
                map.plots.insert(s.pos);
            }
            for p in &t.w.piles {
                map.plots.insert(p.pos);
            }
        }
        Self {
            map,
            towns,
            steps: 0,
            war: false,
            losses: 0,
        }
    }
    pub fn time(&self) -> f32 {
        self.steps as f32 * 0.1
    }
    pub fn tick(&mut self) {
        let n = self.towns.len();
        let mut grow = true;
        for offset in 0..n {
            let i = (self.steps as usize + offset) % n;
            let t = &mut self.towns[i];
            if t.hp <= 0. {
                continue;
            }
            let w = &mut t.w;
            w.exchange_map(&mut self.map);
            w.grow_trees = grow;
            grow = false;
            if self.steps.is_multiple_of(50) {
                let activity = w
                    .sites
                    .iter()
                    .map(|s| {
                        s.delivered
                            + s.harvests
                            + s.output
                            + u32::from(s.is_built())
                            + s.work_done as u32
                    })
                    .sum::<u32>()
                    + w.tools_forged
                    + w.fish_caught
                    + w.swords_forged
                    + w.iron_smelted
                    + w.bread_baked
                    + w.logs
                    + w.boards
                    + w.stone;
                t.stalled = if activity == t.last {
                    t.stalled + 5.
                } else {
                    0.
                };
                t.last = activity;
                let build = w
                    .sites
                    .iter()
                    .map(|s| s.delivered + s.work_done as u32 + u32::from(s.is_built()))
                    .sum();
                t.blocked = if t.last_build == build
                    && w.sites.iter().any(|s| !s.paused && !s.is_built())
                {
                    t.blocked + 5.
                } else {
                    0.
                };
                t.last_build = build;
                t.stalled = t.stalled.max(t.blocked);
                plan(w, i, n, t.army);
            }
            w.tick(0.1);
            w.exchange_map(&mut self.map);
            for s in w.soldiers.drain(..) {
                self.map.spawn_soldier(i as u8, s.kind, s.pos);
                t.sent += 1;
                t.army += 1;
            }
        }
        self.steps += 1;
        if self.war {
            self.battle();
        }
    }
    fn battle(&mut self) {
        if self.steps.is_multiple_of(100) {
            for s in &mut self.map.soldiers {
                let i = s.faction as usize;
                if let Some(t) = self
                    .towns
                    .iter()
                    .filter(|t| t.hp > 0. && t.w.home != HOMES[i])
                    .min_by_key(|t| hex_dist2(t.w.home, HOMES[i]))
                {
                    s.order = Some(t.w.home.as_vec2());
                }
            }
        }
        let before = self.map.soldiers.len();
        self.map.step_combat(0.1);
        self.losses += (before - self.map.soldiers.len()) as u32;
        for t in &mut self.towns {
            t.army = 0;
        }
        self.map
            .soldiers
            .retain(|s| self.towns[s.faction as usize].hp > 0.);
        for s in &mut self.map.soldiers {
            let i = s.faction as usize;
            self.towns[i].army += 1;
            if s.atk_cd <= 0.
                && let Some(t) = self.towns.iter_mut().find(|t| {
                    t.hp > 0.
                        && t.w.home != HOMES[i]
                        && hex_world(t.w.home.as_vec2() - s.pos).length() <= s.kind.range()
                })
            {
                t.hp = (t.hp - s.kind.base_damage()).max(0.);
                s.atk_cd = s.kind.cooldown();
            }
        }
    }
}
fn plan(w: &mut World, id: usize, n: usize, army: usize) {
    let porters = w.workers.iter().filter(|a| a.porter()).count();
    for s in &mut w.sites {
        if s.kind == 4 && s.is_built() {
            s.paused = w.boards >= 12 && w.logs < 6;
        }
        if s.is_built() && s.kind == 23 {
            s.paused = army >= 10 || porters <= 5;
        }
    }
    if w.sites.iter().filter(|s| !s.is_built()).count() >= 3 {
        return;
    }
    let mut need = [0; 33];
    let urgent = porters < 9
        && w.incoming() == 0
        && !w.sites.iter().any(|s| s.capacity() > 0 && !s.is_built());
    for k in urgent.then_some(24).into_iter().chain([
        2, 4, 3, 5, 1, 11, 2, 15, 9, 10, 7, 24, 18, 17, 19, 22, 23, 6, 12, 13, 20, 21, 14, 29, 31,
        1, 3, 16,
    ]) {
        need[k] += 1;
        if !(urgent && k == 24) && w.sites.iter().filter(|s| s.kind == k).count() >= need[k] {
            continue;
        }
        let cost = site_cost(k);
        if cost.logs > w.available_logs()
            || cost.boards > w.available_boards()
            || cost.stone > w.available_stone()
        {
            continue;
        }
        let home = w.home;
        let key = |p: &&IVec2| (hex_dist2(**p, home), p.x, p.y);
        let target = match k {
            5 => w.stone_nodes.keys().min_by_key(key),
            15 => w.deposits.keys().min_by_key(key),
            _ => None,
        }
        .copied()
        .unwrap_or(home);
        let places = (-15..=15).flat_map(|x| (-15..=15).map(move |y| home + ivec2(x, y)));
        if let Some(p) = places
            .filter(|p| {
                hex_dist2(*p, home) <= 225
                    && HOMES[..n]
                        .iter()
                        .enumerate()
                        .all(|(j, h)| (hex_dist2(*p, *h), j) >= (hex_dist2(*p, home), id))
                    && w.can_place(*p, k)
            })
            .min_by_key(|p| (hex_dist2(*p, target), p.x, p.y))
        {
            w.place(p, k);
            let site = w.sites.last().unwrap();
            w.plots.insert(site.pos);
            if let Some(field) = site.field {
                w.plots.extend(field);
            }
            break;
        }
    }
}
#[test]
fn shared_growth() {
    let mut l = League::new(4);
    assert_eq!(l.map.terrain.len(), 65536);
    assert!(
        l.towns
            .iter()
            .all(|t| t.w.workers.len() == 36 && t.w.sites.len() == 1 && t.w.sites[0].kind == 8)
    );
    let initial_ore: u32 = l.map.deposits.values().map(|d| d.amount).sum();
    for _ in 0..12000 {
        l.tick();
    }
    for t in &l.towns {
        eprintln!(
            "{} buildings {:?} stock {} {} {} army {} idle {}",
            t.w.home,
            t.w.sites
                .iter()
                .filter(|s| s.is_built())
                .map(|s| s.kind)
                .collect::<Vec<_>>(),
            t.w.logs,
            t.w.boards,
            t.w.stone,
            t.army,
            t.stalled
        );
    }
    assert!(l.towns.iter().all(|t| t.w.iron_smelted > 0
        && t.sent > 0
        && t.w.sites.iter().filter(|s| s.is_built()).count() >= 15));
    assert!(l.map.deposits.values().map(|d| d.amount).sum::<u32>() < initial_ore);
    let mut occupied = HashSet::new();
    for t in &l.towns {
        assert!(t.w.terrain.is_empty());
        for s in &t.w.sites {
            assert!(occupied.insert(s.pos));
        }
        for a in &t.w.workers {
            assert_eq!(l.map.terrain.get(&hex_round(a.pos)), Some(&0));
        }
    }
}

#[test]
#[ignore = "Eight towns, one hour of economic competition and war"]
fn campaign() {
    let mut l = League::new(8);
    let mut active = 0;
    for step in 1..=36000 {
        if step == 18001 {
            l.war = true;
        }
        l.tick();
        if step % 9000 == 0 {
            eprintln!("{} s, casualties {}", l.time(), l.losses);
            for (i, t) in l.towns.iter().enumerate() {
                let w = &t.w;
                eprintln!(
                    "{} hp {} homes {} army {} trained {} wood {} boards {} ore {} iron {} weapons {} idle {} jobs {:?}",
                    NAMES[i],
                    t.hp,
                    w.sites.iter().filter(|s| s.is_built()).count(),
                    t.army,
                    t.sent,
                    w.logs,
                    w.boards,
                    w.iron_ore,
                    w.iron_smelted,
                    w.swords_forged + w.bows_forged,
                    t.stalled,
                    w.sites
                        .iter()
                        .filter(|s| !s.is_built())
                        .map(|s| s.kind)
                        .collect::<Vec<_>>()
                );
                if step == 18000 && t.sent > 0 {
                    active += 1;
                }
            }
        }
    }
    assert_eq!(active, 8);
    assert!(l.losses > 0);
}

#[test]
fn frontier_build_times_and_crew_retention() {
    let mut w = World::play();
    assert_eq!(w.workers.len(), 36);
    assert_eq!(w.total_good(Good::Log), 32);
    assert_eq!(w.total_edible_food(), 18);
    assert_eq!(w.sites[0].kind, 8);
    w.place(ivec2(3, 1), 2);
    w.place(ivec2(-3, -3), 4);
    let mut digging = 0.;
    let mut hammering = 0.;
    for _ in 0..3000 {
        w.tick(0.1);
        for a in &w.workers {
            if a.timer > 0. {
                if a.job == Job::Dig(1) {
                    digging += 0.1;
                }
                if a.job == Job::Hammer(1) {
                    hammering += 0.1;
                }
            }
        }
    }
    assert!(w.sites[1].is_built() && w.sites[2].is_built());
    assert!((digging - w.sites[1].durations[0]).abs() < 0.3);
    assert!((hammering - w.sites[1].durations[1]).abs() < 0.3);
    assert!(w.boards > 0);
    for k in [Kit::Spade, Kit::Hammer] {
        assert_eq!(
            w.workers
                .iter()
                .filter(|a| a.profession == Profession::Crew(k))
                .count(),
            2
        );
    }
}
#[test]
fn frozen_economy_is_flagged_and_war_is_optional() {
    let mut l = League::new(4);
    l.towns[1].w.workers.clear();
    l.map
        .spawn_soldier(0, SoldierKind::Swordsman, HOMES[1].as_vec2());
    for _ in 0..1300 {
        l.tick();
    }
    assert!(l.towns[1].stalled >= 120.);
    assert_eq!(l.towns[1].hp, 500.);
    l.war = true;
    l.tick();
    let hp = l.towns[1].hp;
    assert!(hp < 500.);
    l.war = false;
    for _ in 0..50 {
        l.tick();
    }
    assert_eq!(l.towns[1].hp, hp);
}
