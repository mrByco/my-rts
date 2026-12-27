use crate::sim::*;
use macroquad::prelude::*;

pub const SMALL: usize = 24;
pub const MEDIUM: usize = 25;
pub const LARGE: usize = 26;

impl Site {
    pub fn capacity(&self) -> u32 {
        match self.kind {
            SMALL => 5,
            MEDIUM => 10,
            LARGE => 20,
            _ => 0,
        }
    }
}
impl World {
    pub fn village() -> Self {
        let mut w = Self::new();
        w.workers.clear();
        w.depot_kits = [6, 6];
        for p in [ivec2(-3, 1), ivec2(1, -3)] {
            w.place(p, 1);
            let farm = w.sites.last_mut().unwrap();
            farm.delivered = farm.cost().total();
            farm.equipped = true;
            w.rack[Tool::Scythe] -= 1;
            let mut farmer = Worker::new(p.as_vec2());
            farmer.profession = Profession::Specialist {
                site: w.sites.len() - 1,
                kind: 1,
            };
            w.workers.push(farmer);
        }
        for r in 1..=2 {
            for q in -2..2 {
                w.workers.push(Worker::new(vec2(q as f32, r as f32)));
            }
        }
        w.logs = 8 * COST;
        w.food = 12;
        w.iron = 4;
        w.coal = 4;
        w.territory_rules = true;
        w.enemy.raids_enabled = true;
        let eb = w.enemy.base_pos.as_vec2();
        let et = w.enemy.towers[0].pos.as_vec2();
        w.spawn_soldier(ENEMY, SoldierKind::Swordsman, eb + vec2(-1., 0.));
        w.spawn_soldier(ENEMY, SoldierKind::Swordsman, et + vec2(-1., 0.));
        w.spawn_soldier(ENEMY, SoldierKind::Archer, eb + vec2(0., 1.));
        w
    }
    pub fn incoming(&self) -> u32 {
        self.sites
            .iter()
            .filter(|s| s.is_built())
            .map(|s| s.capacity() - s.arrived)
            .sum()
    }
    pub(super) fn arrivals(&mut self, dt: f32) {
        let mut newcomers = vec![];
        for s in &mut self.sites {
            if s.paused || !s.is_built() {
                continue;
            }
            s.clock += dt;
            while s.arrived < s.capacity() && s.clock >= 1. {
                s.clock -= 1.;
                newcomers.push((s.pos, s.arrived as usize));
                s.arrived += 1;
            }
        }
        for (door, n) in newcomers {
            let id = self.workers.len();
            self.workers.push(Worker::new(door.as_vec2()));
            // Walk out onto a nearby passable tile before joining the carrier pool.
            let exits = HEX_DIRS.iter().cycle().skip(n % 6).take(6);
            if let Some(p) = exits.map(|&d| door + d * (1 + (n / 6) as i32)).find(|p| {
                self.terrain.get(p) == Some(&0)
                    && !self.trees.contains(p)
                    && !self.sites.iter().any(|s| s.pos == *p)
            }) {
                self.command(id, p);
            }
        }
    }
}

#[test]
fn one_wave_per_completed_residence() {
    for (kind, n) in [(SMALL, 5), (MEDIUM, 10), (LARGE, 20)] {
        let mut w = World::new();
        let start = w.population();
        w.place(ivec2(3, 0), kind);
        for _ in 0..50 {
            w.tick(0.05);
        }
        assert_eq!(w.population(), start);
        let s = &mut w.sites[0];
        s.delivered = s.cost().total();
        s.construction = Some(Construction::Hammering);
        for _ in 0..40 {
            w.tick(0.05);
        }
        assert_eq!(w.population(), start);
        w.sites[0].construction = None;
        assert_eq!(w.incoming(), n);
        for _ in 0..1200 {
            w.tick(0.05);
            assert_eq!(w.population() + w.incoming() as usize, start + n as usize);
        }
        assert_eq!(w.incoming(), 0);
        assert!(w.workers.iter().all(|w| w.job == Job::Idle));
        w.workers.pop();
        for _ in 0..60 {
            w.tick(0.05);
        }
        assert_eq!(w.population(), start + n as usize - 1);
    }
}

#[test]
fn village_builds_all_residences_with_real_deliveries() {
    let mut w = World::village();
    w.logs = 60;
    w.boards = 24;
    w.stone = 20;
    for kind in [SMALL, MEDIUM, LARGE] {
        let p = w
            .terrain
            .keys()
            .copied()
            .filter(|p| w.can_place(*p, kind))
            .min_by_key(|p| (hex_dist2(*p, IVec2::ZERO), p.x, p.y))
            .unwrap();
        w.place(p, kind);
    }
    for _ in 0..6000 {
        w.tick(0.05);
    }
    assert_eq!(w.population(), 45);
    assert_eq!(w.incoming(), 0);
    assert!(
        w.sites
            .iter()
            .all(|s| s.is_built() && s.arrived == s.capacity())
    );
}
