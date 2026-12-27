//! Local services of Fenyővölgy. Workshop inputs use the same haul orders
//! as outpost replenishment, so pausing a service never deletes its cargo.
use crate::sim::*;
use macroquad::prelude::*;

pub const SURVEY: usize = 27;
pub const HUNTER: usize = 28;
pub const MARKET: usize = 29;
pub const QUAY: usize = 30;
pub const SHRINE: usize = 31;
pub const HOSPICE: usize = 32;

#[derive(Default)]
pub struct Valley {
    pub history: std::collections::VecDeque<[u32; 3]>,
    pub sample_clock: f32,
    pub grain_route: u64,
    pub pig_share: u64,
    pub markers: Vec<IVec2>,
    pub faith: u32,
    pub blessings: f32,
    pub exports: u32,
    pub voyages: Vec<Voyage>,
    pub food_used: u32,
    pub service_food: u32,
    pub recruits: u32,
    pub hunts: u32,
}
pub struct Voyage {
    pub dock: usize,
    pub route: Vec<IVec2>,
    pub elapsed: f32,
}
impl Valley {
    pub fn favor_pigs(&self, sites: &[Site], water: u32, space: u32) -> bool {
        space >= 2
            && self.grain_route % 4 < self.pig_share
            && sites
                .iter()
                .any(|s| s.kind == 12 && s.equipped && !s.busy() && s.stock.water + water > 0)
    }
}
impl Voyage {
    pub fn location(&self) -> Vec2 {
        let d =
            (12. - (self.elapsed - 12.).abs()).clamp(0., 12.) / 12. * (self.route.len() - 1) as f32;
        let i = d.floor() as usize;
        self.route[i].as_vec2().lerp(
            self.route[(i + 1).min(self.route.len() - 1)].as_vec2(),
            d.fract(),
        )
    }
}
impl Site {
    pub fn service_input(&self) -> Option<(Good, u32)> {
        match self.kind {
            MARKET => Some((Good::Bread, 2)),
            QUAY => Some((Good::Board, 2)),
            SHRINE => Some((Good::Grain, 2)),
            HOSPICE => Some((Good::Fish, 1)),
            _ => None,
        }
    }
}
impl World {
    pub fn bless(&mut self) {
        if self.valley.faith >= 3 && self.valley.blessings <= 0. {
            self.valley.faith -= 3;
            self.valley.blessings = 45.;
        }
    }
    pub fn mark_area(&mut self, i: usize, p: IVec2) {
        let s = &self.sites[i];
        if s.kind == SURVEY
            && (self.owner_at(p) != Some(PLAYER) || self.terrain.get(&p) != Some(&0))
        {
            return;
        }
        if matches!(s.kind, 2 | 3 | 5 | 11 | 15 | SURVEY | HUNTER) {
            self.sites[i].area = (s.area != Some(p)).then_some(p);
        }
    }
    pub fn services(&mut self, dt: f32) {
        self.valley.sample_clock += dt;
        if self.valley.sample_clock >= 5. {
            self.valley.sample_clock -= 5.;
            let totals = [
                self.total_good(Good::Log),
                self.total_good(Good::Board),
                self.total_edible_food(),
            ];
            if self.valley.history.len() >= 60 {
                self.valley.history.pop_front();
            }
            self.valley.history.push_back(totals);
        }
        self.valley.blessings = (self.valley.blessings - dt).max(0.);
        for trip in &mut self.valley.voyages {
            trip.elapsed += dt;
        }
        self.valley.voyages.retain(|v| {
            if v.elapsed >= 24. {
                self.sites[v.dock].stock.iron += 2;
                self.valley.exports += 1;
                false
            } else {
                true
            }
        });
        for i in 0..self.sites.len() {
            let s = &self.sites[i];
            if !s.is_built() || s.paused {
                continue;
            }
            if s.kind == HOSPICE && s.clock >= 5. && s.stock.fish > 0 {
                if let Some(u) = self
                    .soldiers
                    .iter_mut()
                    .filter(|u| {
                        u.faction == PLAYER
                            && u.hp < u.max_hp
                            && hex_world(u.pos - s.pos.as_vec2()).length() <= 5.
                    })
                    .min_by(|a, b| a.hp.total_cmp(&b.hp))
                {
                    u.hp = (u.hp + 30.).min(u.max_hp);
                    self.sites[i].stock.fish -= 1;
                    self.valley.food_used += 1;
                    self.sites[i].clock = 0.;
                }
                continue;
            }
            if s.clock < 18. {
                continue;
            }
            match s.kind {
                MARKET if s.stock.bread >= 2 => {
                    self.sites[i].stock.bread -= 2;
                    self.valley.food_used += 2;
                    self.sites[i].stock.gold += 1;
                    self.valley.exports += 1;
                }
                QUAY if s.stock.boards >= 2 && !self.valley.voyages.iter().any(|v| v.dock == i) => {
                    let Some(bank) = self.river_bank_near(s.pos) else {
                        continue;
                    };
                    let Some(start) = HEX_DIRS
                        .iter()
                        .map(|d| bank + *d)
                        .find(|p| self.terrain.get(p) == Some(&1))
                    else {
                        continue;
                    };
                    let mut route = vec![start];
                    let direction = if start.y.rem_euclid(14) <= 7 { 1 } else { -1 };
                    for _ in 0..10 {
                        let last = *route.last().unwrap();
                        let Some(next) = HEX_DIRS
                            .iter()
                            .map(|d| last + *d)
                            .filter(|p| self.terrain.get(p) == Some(&1) && !route.contains(p))
                            .max_by_key(|p| p.y * direction)
                        else {
                            break;
                        };
                        route.push(next);
                    }
                    if route.len() < 2 {
                        continue;
                    }
                    self.sites[i].stock.boards -= 2;
                    self.valley.voyages.push(Voyage {
                        dock: i,
                        route,
                        elapsed: 0.,
                    });
                }
                SHRINE if s.stock.grain >= 2 && self.valley.faith < 12 => {
                    self.sites[i].stock.grain -= 2;
                    self.valley.food_used += 2;
                    self.valley.faith += 1;
                }
                _ => continue,
            }
            self.sites[i].clock = 0.;
        }
    }

    // Site indices are stable: a removed workplace remains a record for
    // displaced specialists, who can claim another compatible vacancy.
    pub fn dismantle(&mut self, i: usize) -> bool {
        let s = &self.sites[i];
        if !s.paused
            || !s.is_built()
            || matches!(s.kind, 0 | 8)
            || s.staff.is_some()
            || s.pending.is_some()
            || s.porter.is_some()
            || s.output > 0
            || s.stock != LocalStock::default()
            || s.arrived < s.capacity()
        {
            return false;
        }
        let inbound = self.workers.iter().any(|w| {
            matches!(w.job, Job::HaulFetch(_, Some(j), ..) | Job::HaulDeliver(_, Some(j), ..)
                | Job::Garrison(j) if j == i)
        });
        if inbound || self.valley.voyages.iter().any(|v| v.dock == i) {
            return false;
        }
        let cost = s.cost();
        for (mat, count) in [
            (Mat::Log, cost.logs / 2),
            (Mat::Stone, cost.stone / 2),
            (Mat::Board, cost.boards / 2),
        ] {
            if count > 0 {
                self.piles.push(crate::piles::Pile {
                    pos: s.pos,
                    item: crate::piles::Item::Material(mat),
                    count,
                });
            }
        }
        let s = &mut self.sites[i];
        s.kind = 0;
        s.pos = IVec2::ZERO;
        s.field = None;
        s.arrived = 0;
        s.delivered = 0;
        s.equipped = false;
        true
    }
    pub fn reassign(&mut self) {
        for w in &mut self.workers {
            let Profession::Specialist { site, kind } = w.profession else {
                continue;
            };
            if self.sites[site].kind != 0 {
                continue;
            }
            if let Some((j, s)) = self.sites.iter_mut().enumerate().find(|(_, s)| {
                s.is_built()
                    && !s.busy()
                    && !s.equipped
                    && (s.kind == kind
                        || (matches!(kind, 17 | 18 | 20) && matches!(s.kind, 17 | 18 | 20)))
            }) {
                s.equipped = true;
                w.profession = Profession::Specialist {
                    site: j,
                    kind: s.kind,
                };
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn build(w: &mut World, kind: usize) -> usize {
        let p = w
            .terrain
            .keys()
            .copied()
            .filter(|p| w.can_place(*p, kind))
            .min_by_key(|p| (hex_dist2(*p, IVec2::ZERO), p.x, p.y))
            .unwrap();
        w.place(p, kind);
        let s = w.sites.last_mut().unwrap();
        s.delivered = s.cost().total();
        w.sites.len() - 1
    }
    fn run(w: &mut World, n: usize) {
        for _ in 0..n {
            w.tick(0.05);
        }
    }
    #[test]
    fn market_quay_shrine_and_hospice_receive_real_cargo() {
        let mut w = World::new();
        w.workers.extend((0..4).map(|_| Worker::new(Vec2::ZERO)));
        w.food = 6;
        w.bread = 2;
        w.fish = 1;
        w.boards = 2;
        let iron = w.iron;
        let gold = w.gold;
        build(&mut w, MARKET);
        build(&mut w, SHRINE);
        build(&mut w, QUAY);
        let h = build(&mut w, HOSPICE);
        w.spawn_soldier(PLAYER, SoldierKind::Archer, w.sites[h].pos.as_vec2());
        w.soldiers[0].hp = 30.;
        let mut sailing = false;
        let mut imports = [false; 2];
        let before = w.food_balance().total();
        for _ in 0..2200 {
            w.tick(0.05);
            for a in &w.workers {
                match a.job {
                    Job::HaulDeliver(Some(_), None, Good::Iron, 2) => imports[0] = true,
                    Job::HaulDeliver(Some(_), None, Good::Gold, 1) => imports[1] = true,
                    _ => (),
                }
            }
            if let Some(v) = w.valley.voyages.first() {
                sailing = true;
                assert!(v.route.iter().all(|p| w.terrain[p] == 1));
                assert_eq!(w.iron, iron);
            }
            assert_eq!(before, w.food_balance().total());
        }
        assert!(sailing && imports == [true, true]);
        assert_eq!((w.iron, w.gold, w.valley.exports), (iron + 2, gold + 1, 2));
        assert_eq!(w.soldiers[0].hp, 60.);
        assert_eq!(w.valley.faith, 3);
        w.bless();
        assert_eq!(w.valley.faith, 0);
        assert!(w.valley.blessings > 0.);
        run(&mut w, 920);
        assert_eq!(w.valley.blessings, 0.);
    }
    #[test]
    fn workers_keep_specialties_after_dismantling() {
        let mut w = World::new();
        let i = build(&mut w, 4);
        w.logs = 0;
        run(&mut w, 200);
        let id = w
            .workers
            .iter()
            .position(|a| a.profession.workplace() == Some(i))
            .unwrap();
        let saws = w.rack[Tool::Saw];
        assert!(!w.dismantle(i));
        w.sites[i].paused = true;
        assert!(w.dismantle(i));
        run(&mut w, 100);
        assert!(!w.workers[id].porter());
        assert_eq!(w.ground_materials().logs, 2);
        let j = build(&mut w, 4);
        run(&mut w, 100);
        assert_eq!(w.workers[id].profession.workplace(), Some(j));
        assert_eq!(w.rack[Tool::Saw], saws);
    }
    #[test]
    fn frontier_marker_and_hunter() {
        let mut w = World::village();
        let i = build(&mut w, SURVEY);
        build(&mut w, HUNTER);
        let border = ivec2(-14, 0);
        let beyond = ivec2(-17, 0);
        assert_ne!(w.owner_at(beyond), Some(PLAYER));
        w.mark_area(i, border);
        run(&mut w, 1400);
        assert!(w.valley.hunts > 0 && w.meat > 0);
        assert_eq!(w.owner_at(beyond), Some(PLAYER));
    }
    #[test]
    fn workshop_books_only_missing_inputs_and_waits_for_pickup() {
        let mut w = World::new();
        let i = build(&mut w, 7);
        w.sites[i].equipped = true;
        w.sites[i].stock.flour = 1;
        w.water = 1;
        w.workers.clear();
        w.workers.push(Worker::new(ivec2(-4, 0).as_vec2()));
        w.tick(0.05);
        assert_eq!(w.workers[0].job, Job::BakeFetch(i));
        assert_eq!((w.water, w.sites[i].stock.flour), (1, 1));
        for _ in 0..300 {
            w.tick(0.05);
            if w.workers[0].job == Job::BakeCarry(i) {
                break;
            }
        }
        assert_eq!(w.workers[0].pos, Vec2::ZERO);
        assert_eq!((w.water, w.sites[i].stock.flour), (0, 1));
        run(&mut w, 150);
        assert_eq!(w.sites[i].stock.flour, 0);
        assert_eq!(w.sites[i].pending.unwrap().job, Job::Bake(i));
    }
    #[test]
    fn direct_timber_run_has_no_depot_stop() {
        let mut w = World::new();
        w.workers.push(Worker::new(Vec2::ZERO));
        build(&mut w, 2);
        build(&mut w, 4);
        w.logs = 0;
        for _ in 0..800 {
            w.tick(0.05);
            if w.direct_runs > 0 {
                break;
            }
        }
        assert!(w.direct_runs > 0);
        assert_eq!(w.logs, 0);
        assert!(
            w.workers
                .iter()
                .any(|a| a.porter() && matches!(a.job, Job::MillCarry(_)) && a.pos != Vec2::ZERO)
        );
        run(&mut w, 900);
        assert!(w.boards >= 2);
    }
    #[test]
    fn no_recruit_without_a_free_civilian() {
        let mut w = World::new();
        w.workers.clear();
        build(&mut w, 23);
        w.swords = 1;
        w.bread = 1;
        run(&mut w, 150);
        assert_eq!(w.player_soldier_count(), 0);
        w.workers.push(Worker::new(Vec2::ZERO));
        run(&mut w, 1);
        assert_eq!(w.player_soldier_count(), 0);
        assert_eq!(w.swords, 1);
        run(&mut w, 300);
        assert!(w.workers.is_empty());
        assert_eq!(w.population(), 1);
        assert!(w.demobilize_soldier(w.soldiers[0].id));
        assert_eq!(w.workers.len(), 1);
        assert_eq!(w.population(), 1);
    }
}
