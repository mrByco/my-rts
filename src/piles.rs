//! Outdoor supplies occupy a hex until the last physical pickup.
//! Material piles are separate from depot stock. Rack counts all tools,
//! including the subset whose pickup location is outdoors.
use crate::sim::*;
use macroquad::prelude::*;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Item {
    Material(Mat),
    Tool(Tool),
    Kit(Kit),
}
impl Item {
    pub fn name(self) -> &'static str {
        match self {
            Self::Material(Mat::Log) => "Rönk",
            Self::Material(Mat::Board) => "Deszka",
            Self::Material(Mat::Stone) => "Kő",
            Self::Tool(t) => t.name(),
            Self::Kit(Kit::Spade) => "Ásó",
            Self::Kit(Kit::Hammer) => "Kalapács",
        }
    }
}
#[derive(Clone, Copy, Debug)]
pub struct Pile {
    pub pos: IVec2,
    pub item: Item,
    pub count: u32,
}
impl World {
    pub fn settlement() -> Self {
        let mut w = Self::village();
        w.start_piles();
        w.enable_rival();
        w
    }
    pub fn start_piles(&mut self) {
        let w = self;
        use Item::Material;
        w.logs -= 16;
        // A supply clearing south of the fields, away from the first building sites.
        w.trees
            .retain(|p| !((4..=10).contains(&p.y) && (p.x * 2 + p.y).abs() <= 11));
        let rocks: Vec<_> = w
            .stone_nodes
            .keys()
            .copied()
            .filter(|p| (4..=8).contains(&p.y) && (p.x * 2 + p.y).abs() <= 10)
            .collect();
        for p in rocks {
            w.stone_nodes.remove(&p);
            w.terrain.insert(p, 0);
        }
        for (x, y, item, count) in [
            (-7, 6, Material(Mat::Log), 8),
            (-6, 7, Material(Mat::Log), 8),
            (-5, 6, Material(Mat::Board), 8),
            (-3, 6, Material(Mat::Stone), 8),
            (-2, 7, Item::Kit(Kit::Spade), 1),
            (-1, 7, Item::Kit(Kit::Hammer), 1),
            (0, 7, Item::Tool(Tool::Axe), 2),
            (-1, 5, Item::Tool(Tool::Saw), 2),
            (0, 5, Item::Tool(Tool::Pick), 4),
            (1, 5, Item::Tool(Tool::Scythe), 2),
        ] {
            let goal = ivec2(x, y);
            let pos = w
                .terrain
                .keys()
                .copied()
                .filter(|&p| {
                    w.terrain[&p] == 0
                        && !w.trees.contains(&p)
                        && w.owner_at(p) == Some(PLAYER)
                        && !w.piles.iter().any(|s| s.pos == p)
                        && w.sites
                            .iter()
                            .all(|s| s.pos != p && !s.field.is_some_and(|f| f.contains(&p)))
                })
                .min_by_key(|&p| (hex_dist2(p, goal), p.x, p.y))
                .expect("open starting hex");
            if let Item::Kit(k) = item {
                w.depot_kits[k as usize] -= count;
            }
            w.piles.push(Pile { pos, item, count });
        }
    }
    pub fn ground_materials(&self) -> MatCost {
        let mut n = MatCost::default();
        for pile in &self.piles {
            match pile.item {
                Item::Material(Mat::Log) => n.logs += pile.count,
                Item::Material(Mat::Board) => n.boards += pile.count,
                Item::Material(Mat::Stone) => n.stone += pile.count,
                _ => (),
            }
        }
        n
    }
}

pub fn pickup(piles: &[Pile], job: Job, sites: &[Site], pos: Vec2) -> Option<(usize, IVec2)> {
    let item = match job {
        Job::Equip(i) => Item::Tool(Tool::for_kind(sites[i].kind)?),
        Job::PickKit(kit, source) => {
            let pos = source?;
            return piles
                .iter()
                .position(|p| p.item == Item::Kit(kit) && p.pos == pos)
                .map(|i| (i, pos));
        }
        Job::Fetch(i) => {
            let rm = sites[i].reserved_mats;
            Item::Material(if rm.logs > 0 {
                Mat::Log
            } else if rm.boards > 0 {
                Mat::Board
            } else {
                Mat::Stone
            })
        }
        _ => return None,
    };
    piles
        .iter()
        .enumerate()
        .filter(|(_, p)| p.item == item)
        .min_by_key(|(_, p)| hex_dist2(hex_round(pos), p.pos))
        .map(|(i, p)| (i, p.pos))
}

#[test]
fn starting_piles_supply_construction_and_change_professions_only_on_pickup() {
    let mut w = World::settlement();
    assert_eq!(w.total_good(Good::Log), 32);
    assert_eq!(w.total_good(Good::Board), 8);
    assert_eq!(w.total_good(Good::Stone), 8);
    assert_eq!(w.workers.iter().filter(|a| a.porter()).count(), 8);
    let at = |item| {
        w.piles
            .iter()
            .find(|p| p.item == item)
            .unwrap()
            .pos
            .as_vec2()
    };
    let axe = at(Item::Tool(Tool::Axe));
    let spade = at(Item::Kit(Kit::Spade));
    let hammer = at(Item::Kit(Kit::Hammer));
    let logs: Vec<_> = w
        .piles
        .iter()
        .filter(|p| p.item == Item::Material(Mat::Log))
        .map(|p| p.pos.as_vec2())
        .collect();
    w.place(ivec2(3, 1), 2);
    let mut changes = 0;
    for _ in 0..2500 {
        let before: Vec<_> = w.workers.iter().map(|a| a.profession).collect();
        let n = w.ground_materials().logs;
        w.tick(0.05);
        if w.ground_materials().logs < n {
            assert!(
                w.workers
                    .iter()
                    .any(|a| a.job == Job::Build(2) && logs.contains(&a.pos) && a.porter())
            );
        }
        for (a, old) in w.workers.iter().zip(before) {
            if a.profession == old {
                continue;
            }
            assert_eq!(old, Profession::Porter);
            let expected = match a.profession {
                Profession::Crew(Kit::Hammer) => hammer,
                Profession::Crew(Kit::Spade) => spade,
                Profession::Specialist { kind: 2, site: 2 } => axe,
                other => panic!("unexpected profession {other:?}"),
            };
            assert_eq!(a.pos, expected);
            changes += 1;
        }
    }
    assert_eq!(changes, 3);
    assert_eq!(w.ground_materials().logs, 12);
    assert_eq!(w.rack[Tool::Axe], 1);
    assert!(!w.piles.iter().any(|p| matches!(p.item, Item::Kit(_))));
}

#[test]
fn outdoor_boards_and_stone_build_a_house_without_depot_stock() {
    let mut w = World::settlement();
    assert_eq!((w.boards, w.stone), (0, 0));
    w.place(ivec2(3, 1), crate::housing::LARGE);
    for _ in 0..5000 {
        w.tick(0.05);
    }
    assert!(w.sites[2].is_built());
    assert_eq!(
        w.ground_materials(),
        MatCost {
            logs: 12,
            boards: 0,
            stone: 2
        }
    );
    assert_eq!(w.population(), 30);
}

#[test]
fn crew_buttons_reserve_drop_and_reuse_real_tools() {
    for k in [Kit::Spade, Kit::Hammer] {
        let mut w = World::settlement();
        w.change_crew(k, 5);
        assert_eq!(w.crew_count(k), 5);
        assert!(
            w.workers
                .iter()
                .all(|a| a.profession != Profession::Crew(k))
        );
        w.change_crew(k, -1);
        for _ in 0..300 {
            w.tick(0.05);
        }
        assert_eq!(
            w.workers
                .iter()
                .filter(|a| a.profession == Profession::Crew(k))
                .count(),
            4
        );
        w.change_crew(k, -5);
        assert_eq!(w.crew_count(k), 0);
        let count = |w: &World| {
            w.piles
                .iter()
                .filter(|p| p.item == Item::Kit(k))
                .map(|p| p.count)
                .sum::<u32>()
        };
        let dropped = count(&w);
        assert!(dropped >= 4);
        w.change_crew(k, 1);
        for _ in 0..300 {
            w.tick(0.05);
        }
        assert_eq!(count(&w), dropped - 1);
        assert_eq!(w.crew_count(k), 1);
    }
}
#[test]
fn joint_work_survives_reducing_crew_to_zero() {
    let mut w = World::village();
    w.change_crew(Kit::Spade, 2);
    w.change_crew(Kit::Hammer, 2);
    for _ in 0..100 {
        w.tick(0.05);
    }
    w.place(ivec2(3, 1), 2);
    let mut stopped = false;
    let mut joined = false;
    for _ in 0..1800 {
        w.tick(0.05);
        if !stopped
            && w.sites[2].work_done > 0.5
            && w.workers.iter().filter(|w| w.job == Job::Dig(2)).count() == 2
        {
            let saved = w.sites[2].work_done;
            w.change_crew(Kit::Spade, -5);
            for _ in 0..120 {
                w.tick(0.05);
            }
            assert_eq!(w.sites[2].work_done, saved);
            assert_eq!(w.crew_count(Kit::Spade), 0);
            w.change_crew(Kit::Spade, 1);
            stopped = true;
        }
        joined |= w
            .workers
            .iter()
            .filter(|w| w.job == Job::Hammer(2) && w.timer > 0.)
            .count()
            == 2;
        if w.sites[2].is_built() {
            break;
        }
    }
    assert!(stopped && joined && w.sites[2].is_built());
}
