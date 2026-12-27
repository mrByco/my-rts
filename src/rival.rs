//! Eastern settlement. Coordinates are relative to its own depot. Natural
//! resources belong to exactly one simulation, even at the edge of town.
use crate::sim::*;
use macroquad::prelude::*;
use std::collections::{HashSet, VecDeque};

pub struct Rival {
    pub town: World,
    pub origin: IVec2,
    plan_clock: f32,
    elapsed: f32,
    rocks: usize,
}

impl Rival {
    fn new(map: &mut World) -> Self {
        let origin = map.enemy.base_pos;
        let mut town = World::village();
        town.enemy.raids_enabled = false;
        town.enemy.alive = false;
        town.enemy.towers.clear();
        town.soldiers.clear();
        town.territory_rules = false;
        town.sites.clear();
        town.workers.clear();
        town.terrain = map
            .terrain
            .iter()
            .filter(|(p, _)| hex_dist(**p, origin) <= 19 && p.x * 2 + p.y >= 22)
            .map(|(p, t)| (*p - origin, *t))
            .collect();
        let mut seen = HashSet::from([IVec2::ZERO]);
        let mut queue = VecDeque::from([IVec2::ZERO]);
        while let Some(p) = queue.pop_front() {
            for d in HEX_DIRS {
                let q = p + d;
                if town.terrain.get(&q) == Some(&0) && seen.insert(q) {
                    queue.push_back(q);
                }
            }
        }
        town.terrain.retain(|p, t| *t != 0 || seen.contains(p));
        town.trees.clear();
        map.trees
            .retain(|p| !seen.contains(&(*p - origin)) || !town.trees.insert(*p - origin));
        town.stone_nodes.clear();
        map.stone_nodes.retain(|p, n| {
            if town.terrain.contains_key(&(*p - origin)) {
                town.stone_nodes.insert(*p - origin, *n);
                false
            } else {
                true
            }
        });
        town.deposits.clear();
        map.deposits.retain(|p, d| {
            if town.terrain.contains_key(&(*p - origin)) {
                town.deposits.insert(*p - origin, *d);
                false
            } else {
                true
            }
        });
        for tower in &map.enemy.towers {
            town.plots.insert(tower.pos - origin);
        }
        town.boards = 8;
        town.stone = 8;
        for _ in 0..10 {
            town.workers.push(Worker::new(Vec2::ZERO));
        }
        Self {
            rocks: town.stone_nodes.len(),
            town,
            origin,
            plan_clock: 5.,
            elapsed: 0.,
        }
    }
    fn plan(&mut self, map: &World) {
        let w = &mut self.town;
        let free = w.workers.iter().filter(|a| a.porter()).count();
        let enemies = map.soldiers.iter().filter(|a| a.faction == ENEMY).count();
        for s in &mut w.sites {
            if s.kind == 23 && s.is_built() {
                s.paused = free <= 5 || enemies >= 6 + (map.enemy.raid_wave as usize * 2).min(10);
            }
        }
        if w.sites.iter().filter(|s| !s.is_built()).count() >= 3 {
            return;
        }
        let sequence = [
            2, 24, 3, 4, 5, 24, 11, 1, 24, 15, 22, 23, 24, 9, 10, 7, 17, 18, 19, 16, 6, 24, 12, 13,
            20, 21, 14, 29,
        ];
        let mut order = Vec::new();
        if free < 7
            && w.incoming() == 0
            && !w.sites.iter().any(|s| s.capacity() > 0 && !s.is_built())
        {
            order.push(24);
        }
        let mut counts = [0; 33];
        for k in sequence {
            counts[k] += 1;
            if w.sites.iter().filter(|s| s.kind == k).count() < counts[k] {
                order.push(k);
            }
        }
        for kind in order {
            let cost = site_cost(kind);
            if cost.logs > w.available_logs()
                || cost.boards > w.available_boards()
                || cost.stone > w.available_stone()
            {
                continue;
            }
            let target = match kind {
                5 => w
                    .stone_nodes
                    .keys()
                    .min_by_key(|p| (hex_dist2(**p, IVec2::ZERO), p.x, p.y)),
                15 => w
                    .deposits
                    .keys()
                    .min_by_key(|p| (hex_dist2(**p, IVec2::ZERO), p.x, p.y)),
                _ => None,
            }
            .copied()
            .unwrap_or_default();
            if let Some(p) = w
                .terrain
                .keys()
                .copied()
                .filter(|p| {
                    w.can_place(*p, kind)
                        && map.owner_at(*p + self.origin) == Some(ENEMY)
                        && map
                            .sites
                            .iter()
                            .all(|s| hex_dist2(*p + self.origin, s.pos) > 4)
                        && map
                            .enemy
                            .towers
                            .iter()
                            .all(|t| hex_dist2(*p + self.origin, t.pos) > 4)
                })
                .min_by_key(|p| (hex_dist2(*p, target), p.x, p.y))
            {
                w.place(p, kind);
                break;
            }
        }
    }
}

impl World {
    pub fn enable_rival(&mut self) {
        if self.rival.is_none() {
            self.rival = Some(Box::new(Rival::new(self)));
        }
    }
    pub fn advance_rival(&mut self, dt: f32) {
        let Some(mut rival) = self.rival.take() else {
            return;
        };
        rival.elapsed += dt;
        rival.plan_clock += dt;
        if rival.plan_clock >= 4. {
            rival.plan_clock = 0.;
            rival.plan(self);
        }
        let w = &mut rival.town;
        while rival.elapsed >= 0.1 {
            rival.elapsed -= 0.1;
            w.tick(0.1);
        }
        if w.stone_nodes.len() != rival.rocks {
            for (p, t) in &w.terrain {
                if *t == 0 && self.terrain.get(&(*p + rival.origin)) == Some(&7) {
                    self.terrain.insert(*p + rival.origin, 0);
                }
            }
            rival.rocks = w.stone_nodes.len();
        }
        self.enemy.gold = w.gold;
        for soldier in w.soldiers.drain(..) {
            self.spawn_soldier(ENEMY, soldier.kind, soldier.pos + rival.origin.as_vec2());
        }
        self.rival = Some(rival);
    }
    pub fn rival_at(&self, p: IVec2) -> Option<(&World, IVec2)> {
        let r = self.rival.as_ref()?;
        let q = p - r.origin;
        r.town.terrain.contains_key(&q).then_some((&r.town, q))
    }
}
#[test]
fn eastern_settlement_builds_its_own_supply_chain() {
    let mut w = World::settlement();
    for _ in 0..18000 {
        w.tick(0.1);
    }
    let t = &w.rival.as_ref().unwrap().town;
    eprintln!(
        "built {:?}, logs {} stone {} boards {} iron {} food {} pop {} recruits {} ore {} weapons {}",
        t.sites
            .iter()
            .filter(|s| s.is_built())
            .map(|s| s.kind)
            .collect::<Vec<_>>(),
        t.logs,
        t.stone,
        t.boards,
        t.iron,
        t.total_edible_food(),
        t.population(),
        t.valley.recruits,
        t.iron_smelted,
        t.swords_forged + t.bows_forged
    );
    assert!(t.valley.recruits > 0 && t.iron_smelted > 0 && t.swords_forged + t.bows_forged > 0);
}
