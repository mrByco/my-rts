use crate::civic::*;
pub use crate::combat::*;
pub use crate::equipment::{Rack, Tool};
pub use crate::food::*;
use macroquad::prelude::*;
use std::cmp::Reverse;
use std::collections::{BinaryHeap, HashMap, HashSet, VecDeque};
pub const N: i32 = 32;
pub const WALK: f32 = 1.8;
pub const MILL_CAP: u32 = 8;
pub const LOAD: u32 = 2;

pub const UPGRADE_COST: u32 = 16;
pub const COST: u32 = 4;
pub const STONE_PER_ROCK: u32 = 6;
pub const ORE_PER_DEPOSIT: u32 = 30;

/// Round in three cube coordinates, correcting the largest rounding error.
pub fn hex_round(p: Vec2) -> IVec2 {
    let cube = vec3(p.x, p.y, -p.x - p.y);
    let mut rounded = cube.round();
    let delta = (rounded - cube).abs();
    if delta.x > delta.y && delta.x > delta.z {
        rounded.x = -rounded.y - rounded.z;
    } else if delta.y > delta.z {
        rounded.y = -rounded.x - rounded.z;
    }
    rounded.truncate().as_ivec2()
}

/// 6 equidistant axial hex neighbors: E, W, SE, NW, NE, SW.
pub const HEX_DIRS: [IVec2; 6] = [
    IVec2::X,
    IVec2::NEG_X,
    IVec2::Y,
    IVec2::NEG_Y,
    ivec2(1, -1),
    ivec2(-1, 1),
];

/// Exact squared Euclidean distance on the equilateral axial hex grid (1 for all 6 neighbors).
#[inline]
pub const fn hex_dist2(a: IVec2, b: IVec2) -> i32 {
    let dx = a.x - b.x;
    let dy = a.y - b.y;
    dx * dx + dx * dy + dy * dy
}

/// Exact minimum hex-step distance between two axial hex cells.
#[inline]
pub const fn hex_dist(a: IVec2, b: IVec2) -> i32 {
    let dx = a.x - b.x;
    let dy = a.y - b.y;
    (dx.abs() + dy.abs() + (dx + dy).abs()) / 2
}

/// 2D equilateral hex world coordinates (every neighbor step has Euclidean length 1.0).
#[inline]
pub fn hex_world(p: Vec2) -> Vec2 {
    vec2(p.x + 0.5 * p.y, p.y * 0.866_025_4)
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum OreKind {
    Coal,
    Iron,
    Gold,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Deposit {
    pub ore: Option<OreKind>,
    pub amount: u32,
    pub prospected: bool,
}

#[derive(Clone, Copy, Default, PartialEq, Eq, Debug)]
pub struct MatCost {
    pub logs: u32,
    pub boards: u32,
    pub stone: u32,
}
impl MatCost {
    pub const fn total(self) -> u32 {
        self.logs + self.boards + self.stone
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Mat {
    Log,
    Board,
    Stone,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Good {
    Log,
    Board,
    Stone,
    Grain,
    Water,
    Flour,
    Bread,
    Fish,
    Pig,
    Meat,
    Coal,
    IronOre,
    Iron,
    GoldOre,
    Gold,
    Sword,
    Bow,
}

impl Good {
    pub const ALL: [Good; 17] = [
        Self::Log,
        Self::Board,
        Self::Stone,
        Self::Grain,
        Self::Water,
        Self::Flour,
        Self::Bread,
        Self::Fish,
        Self::Pig,
        Self::Meat,
        Self::Coal,
        Self::IronOre,
        Self::Iron,
        Self::GoldOre,
        Self::Gold,
        Self::Sword,
        Self::Bow,
    ];
    pub const fn is_edible(self) -> bool {
        matches!(self, Self::Grain | Self::Bread | Self::Fish | Self::Meat)
    }
}

#[derive(Clone, Copy, Default, PartialEq, Eq, Debug)]
pub struct LocalStock {
    pub logs: u32,
    pub boards: u32,
    pub stone: u32,
    pub grain: u32,
    pub water: u32,
    pub flour: u32,
    pub bread: u32,
    pub fish: u32,
    pub pigs: u32,
    pub meat: u32,
    pub coal: u32,
    pub iron_ore: u32,
    pub iron: u32,
    pub gold_ore: u32,
    pub gold: u32,
    pub swords: u32,
    pub bows: u32,
}

impl LocalStock {
    pub const fn get(&self, g: Good) -> u32 {
        match g {
            Good::Log => self.logs,
            Good::Board => self.boards,
            Good::Stone => self.stone,
            Good::Grain => self.grain,
            Good::Water => self.water,
            Good::Flour => self.flour,
            Good::Bread => self.bread,
            Good::Fish => self.fish,
            Good::Pig => self.pigs,
            Good::Meat => self.meat,
            Good::Coal => self.coal,
            Good::IronOre => self.iron_ore,
            Good::Iron => self.iron,
            Good::GoldOre => self.gold_ore,
            Good::Gold => self.gold,
            Good::Sword => self.swords,
            Good::Bow => self.bows,
        }
    }
    pub fn get_mut(&mut self, g: Good) -> &mut u32 {
        match g {
            Good::Log => &mut self.logs,
            Good::Board => &mut self.boards,
            Good::Stone => &mut self.stone,
            Good::Grain => &mut self.grain,
            Good::Water => &mut self.water,
            Good::Flour => &mut self.flour,
            Good::Bread => &mut self.bread,
            Good::Fish => &mut self.fish,
            Good::Pig => &mut self.pigs,
            Good::Meat => &mut self.meat,
            Good::Coal => &mut self.coal,
            Good::IronOre => &mut self.iron_ore,
            Good::Iron => &mut self.iron,
            Good::GoldOre => &mut self.gold_ore,
            Good::Gold => &mut self.gold,
            Good::Sword => &mut self.swords,
            Good::Bow => &mut self.bows,
        }
    }
    pub const fn prepared_food(&self) -> u32 {
        self.bread + self.fish + self.meat
    }
    pub const fn edible_food(&self) -> u32 {
        self.grain + self.prepared_food()
    }
}

pub const fn site_cost(kind: usize) -> MatCost {
    match kind {
        1..=5 | 9 | 11 | 15 | 16 | 24 => MatCost {
            logs: 4,
            boards: 0,
            stone: 0,
        },
        10 | 12 | 17 | 18 => MatCost {
            logs: 2,
            boards: 2,
            stone: 0,
        },
        6 | 7 | 13 | 14 | 19 | 20 | 22 | 27..=32 => MatCost {
            logs: 2,
            boards: 2,
            stone: 2,
        },
        8 | 21 => MatCost {
            logs: 0,
            boards: 2,
            stone: 4,
        },
        26 => MatCost {
            logs: 4,
            boards: 8,
            stone: 6,
        },
        23 | 25 => MatCost {
            logs: 2,
            boards: 4,
            stone: 4,
        },
        _ => MatCost {
            logs: 0,
            boards: 0,
            stone: 0,
        },
    }
}
pub fn hash(p: IVec2) -> u32 {
    let v = ((p.x + 50) * 157 + (p.y + 50) * 313) as u32;
    v.wrapping_mul(2654435761)
        .rotate_left(13)
        .wrapping_mul(1580030173)
}
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Kit {
    Spade,
    Hammer,
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Construction {
    NeedsDigging,
    Digging,
    Level,
    Hammering,
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Job {
    PickKit(Kit, Option<IVec2>),
    Dig(usize),
    Hammer(usize),
    Idle,
    Farm(IVec2),
    Harvest(usize),
    GrainDelivery(usize),
    Equip(usize),
    Lodge(usize, Tool),
    MillFetch(usize),
    MillCarry(usize),
    Saw(usize),
    Collect(usize),
    Deliver(usize),
    Nursery(usize, IVec2),
    Plant(usize, IVec2),
    Cut(IVec2),
    Return,
    Fetch(usize),
    Build(usize),
    Quarry(usize, IVec2, IVec2),
    StoneReturn,
    SmithFetch(usize),
    SmithCarry(usize),
    Forge(usize),
    ToolDeliver(usize, [Tool; 2]),
    BakeFetch(usize),
    BakeCarry(usize),
    Bake(usize),
    BreadDeliver(usize),
    WaterDraw(usize, IVec2),
    WaterDeliver(usize, Option<usize>),
    GrainMillFetch(usize),
    GrainMillCarry(usize),
    Grind(usize),
    FlourDeliver(usize),
    Fish(usize, IVec2),
    FishDeliver(usize, Option<usize>),
    PigFetch(usize),
    PigCarry(usize),
    RaisePig(usize),
    PigDeliver(usize),
    ButcherFetch(usize),
    ButcherCarry(usize),
    Butcher(usize),
    MeatDeliver(usize),
    HaulFetch(Option<usize>, Option<usize>, Good, u32),
    HaulDeliver(Option<usize>, Option<usize>, Good, u32),
    Prospect(usize, IVec2, IVec2),
    Explore(usize, IVec2),
    Hunt(usize, IVec2),
    CharcoalFetch(usize),
    CharcoalCarry(usize),
    BurnCharcoal(usize),
    CoalDeliver(usize),
    MineWork(usize, OreKind, bool),
    MineDeliver(usize, OreKind, Option<usize>),
    SmeltFetch(usize, OreKind),
    SmeltCarry(usize, OreKind),
    Smelt(usize, OreKind),
    BarDeliver(usize, OreKind),
    WeaponFetch(usize, SoldierKind),
    WeaponCarry(usize, SoldierKind),
    ForgeWeapon(usize, SoldierKind),
    WeaponDeliver(usize, SoldierKind),
    Enlist(usize),
    Garrison(usize),
    Patrol(usize, IVec2),
}
impl Job {
    #[cfg(test)]
    pub fn kit(self) -> Option<Kit> {
        match self {
            Self::PickKit(k, _) => Some(k),
            Self::Dig(_) => Some(Kit::Spade),
            Self::Hammer(_) => Some(Kit::Hammer),
            _ => None,
        }
    }

    #[cfg(test)]
    pub fn mill(self) -> bool {
        matches!(self, Self::MillCarry(_) | Self::Saw(_))
    }
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Profession {
    Porter,
    Crew(Kit),
    Specialist { site: usize, kind: usize },
}
impl Profession {
    pub fn workplace(self) -> Option<usize> {
        match self {
            Self::Specialist { site, .. } => Some(site),
            _ => None,
        }
    }

    pub fn name(self) -> &'static str {
        match self {
            Self::Porter => "Hordár",
            Self::Crew(Kit::Hammer) => "Kalapácsos",
            Self::Crew(Kit::Spade) => "Ásós",
            Self::Specialist { kind, .. } => match kind {
                SURVEY => "Határjáró",
                HUNTER => "Vadász",
                1 => "Földműves",
                2 => "Favágó",
                3 => "Erdész",
                4 => "Fűrészmester",
                5 => "Kőfejtő",
                6 => "Szerszámkovács",
                7 => "Pék",
                8 => "Őr",
                9 => "Vízhordó",
                10 => "Molnár",
                11 => "Halász",
                12 => "Sertéstenyésztő",
                13 => "Mészáros",
                15 => "Geológus",
                16 => "Szénégető",
                17 | 18 | 20 => "Bányász",
                19 | 21 => "Kohász",
                22 => "Fegyverkovács",
                _ => unreachable!("invalid workplace"),
            },
        }
    }
}
pub struct Worker {
    pub profession: Profession,
    pub pickup: Option<IVec2>,
    pub freight_site: Option<usize>,
    pub carry_mat: Option<Mat>,
    booked: Vec<Good>,
    local_input: Vec<Good>,
    pub pos: Vec2,
    pub job: Job,
    pub timer: f32,
    pub station: usize,
    pub stride: f32,
    pub facing: Vec2,
    pub moving: bool,
    path: Vec<IVec2>,
    pub order: Option<IVec2>,
}
impl Worker {
    // Mixed batches leave locally delivered ingredients in the workshop
    // until the remaining ingredients arrive from the depot.
    fn book_inputs(&mut self, site: &mut Site, booked: &mut LocalStock, recipe: &[Good]) -> bool {
        let local = recipe.iter().all(|&g| site.stock.get(g) > 0);
        for &g in recipe {
            if local {
                *site.stock.get_mut(g) -= 1;
            } else if site.stock.get(g) > 0 {
                self.local_input.push(g);
            } else {
                self.booked.push(g);
                *booked.get_mut(g) += 1;
            }
        }
        local
    }
    pub fn farmer(&self) -> bool {
        matches!(self.profession, Profession::Specialist { kind: 1, .. })
    }
    pub fn porter(&self) -> bool {
        self.profession == Profession::Porter
    }
    pub fn new(pos: Vec2) -> Self {
        Self {
            pos,
            profession: Profession::Porter,
            carry_mat: None,
            booked: vec![],
            local_input: vec![],
            pickup: None,
            freight_site: None,
            job: Job::Idle,
            timer: 0.,
            station: 0,
            stride: 0.,
            facing: Vec2::X,
            moving: false,
            path: vec![],
            order: None,
        }
    }
}
pub const GROW: f32 = 24.;
pub struct Site {
    pub shifts: u8,
    pub store_only: Option<Good>,
    pub paused: bool,
    pub priority: bool,
    pub area: Option<IVec2>,
    pub batches: VecDeque<crate::logistics::Handoff>,
    pub pending: Option<crate::logistics::Handoff>,
    pub output: u32,
    pub porter: Option<usize>,

    pub field: Option<[IVec2; 4]>,
    pub staff: Option<usize>,
    pub arrived: u32,
    pub harvests: u32,
    pub pos: IVec2,
    pub kind: usize,
    pub delivered: u32,
    pub reserved_mats: MatCost,
    pub builder: Option<usize>, // material carrier
    pub construction: Option<Construction>,
    pub work_done: f32,
    pub durations: [f32; 2],
    pub equipped: bool,
    pub garrison: u32,
    pub clock: f32,
    pub stock: LocalStock,
}
pub fn work_times(p: IVec2, kind: usize) -> [f32; 2] {
    let mass = site_cost(kind).total().saturating_sub(4) as f32;
    let rise = HEX_DIRS
        .iter()
        .map(|d| {
            (crate::ground::elev_at((p + *d).as_vec2()) - crate::ground::elev_at(p.as_vec2())).abs()
        })
        .sum::<f32>();
    [
        (20. + mass * 2. + rise * 4.).min(60.),
        (30. + mass * 6.5).min(120.),
    ]
}
impl Site {
    pub fn phase_progress(&self) -> f32 {
        match self.construction {
            Some(Construction::Digging) => self.work_done / self.durations[0],
            Some(Construction::Hammering) => self.work_done / self.durations[1],
            Some(Construction::Level) => self.delivered as f32 / self.cost().total().max(1) as f32,
            _ => 0.,
        }
        .clamp(0., 1.)
    }
    pub fn cost(&self) -> MatCost {
        site_cost(self.kind)
    }
    pub fn is_built(&self) -> bool {
        self.construction.is_none() && self.delivered >= self.cost().total()
    }
}
pub struct World {
    pub home: IVec2,
    pub measured: bool,
    pub shared: bool,
    pub grow_trees: bool,
    pub rival: Option<Box<crate::rival::Rival>>,
    pub valley: Valley,
    manual_crew: [bool; 2],
    pub depot_kits: [u32; 2],
    pub rush: Option<Good>,
    pub direct_runs: u32,
    pickup_streak: u8,
    pub piles: Vec<crate::piles::Pile>,
    pub hauling: bool,
    pub rack: Rack,
    pub priority: Option<Tool>,
    pub upgrades: u32,
    pub terrain: HashMap<IVec2, usize>,
    pub stone_nodes: HashMap<IVec2, u32>,
    pub deposits: HashMap<IVec2, Deposit>,
    pub saplings: HashMap<IVec2, f32>,
    pub plots: HashSet<IVec2>,
    pub trees: HashSet<IVec2>,
    pub sites: Vec<Site>,
    pub workers: Vec<Worker>,
    pub food: u32,
    pub water: u32,
    pub flour: u32,
    pub bread: u32,
    pub fish: u32,
    pub pigs: u32,
    pub meat: u32,
    pub coal: u32,
    pub iron_ore: u32,
    pub iron: u32,
    pub gold_ore: u32,
    pub gold: u32,
    pub swords: u32,
    pub bows: u32,
    pub logs: u32,
    pub boards: u32,
    pub stone: u32,

    pub baked_gain: u32,
    pub bread_baked: u32,
    pub fish_caught: u32,
    pub meat_produced: u32,
    pub grain_used: u32,
    pub mine_food: u32,
    pub coal_mined: u32,
    pub iron_smelted: u32,
    pub gold_smelted: u32,
    pub swords_forged: u32,
    pub bows_forged: u32,
    pub tools_forged: u32,
    pub logs_burned: u32,
    pub territory_rules: bool,
    pub recruit_mode: RecruitMode,
    pub soldiers: Vec<Soldier>,
    pub next_unit_id: UnitId,
    pub arrows: Vec<Arrow>,
    pub enemy: EnemyFaction,
    pub tower_cd: Vec<f32>,
}
const SIDE_LEN: usize = (2 * N + 1) as usize;
const GRID_LEN: usize = SIDE_LEN * SIDE_LEN;
const NONE_IDX: u16 = u16::MAX;

#[inline]
fn grid_idx(p: IVec2) -> Option<usize> {
    if p.x.abs() <= N && p.y.abs() <= N {
        Some((p.y + N) as usize * SIDE_LEN + (p.x + N) as usize)
    } else {
        None
    }
}

#[inline]
fn idx_pos(i: usize) -> IVec2 {
    ivec2((i % SIDE_LEN) as i32 - N, (i / SIDE_LEN) as i32 - N)
}

fn river_bank_near_map(terrain: &HashMap<IVec2, usize>, p: IVec2) -> Option<IVec2> {
    let mut best: Option<(IVec2, i32)> = None;
    for dx in -4..=4 {
        for dy in -4..=4 {
            let v = p + ivec2(dx, dy);
            let dist = hex_dist2(v, p);
            if dist > 16 || terrain.get(&v) != Some(&0) {
                continue;
            }
            let touches_water = HEX_DIRS
                .into_iter()
                .any(|d| terrain.get(&(v + d)) == Some(&1));
            if touches_water && best.is_none_or(|(_, bd)| dist < bd) {
                best = Some((v, dist));
            }
        }
    }
    best.map(|(v, _)| v)
}

fn deposit_near(deposits: &HashMap<IVec2, Deposit>, p: IVec2, ore: OreKind) -> Option<IVec2> {
    deposits
        .iter()
        .filter(|&(&m, dep)| {
            dep.prospected && dep.ore == Some(ore) && dep.amount > 0 && hex_dist2(m, p) <= 7
        })
        .min_by_key(|&(&m, _)| (hex_dist2(m, p), m.x, m.y))
        .map(|(&m, _)| m)
}

fn route(map: &HashMap<IVec2, usize>, start: IVec2, goal: IVec2) -> Option<Vec<IVec2>> {
    if start == goal {
        return Some(vec![]);
    }
    if map.len() > GRID_LEN {
        let mut open = BinaryHeap::from([Reverse((hex_dist(start, goal), 0, start.x, start.y))]);
        let mut visited = HashMap::from([(start, (0, start))]);
        while let Some(Reverse((_, cost, x, y))) = open.pop() {
            let mut p = ivec2(x, y);
            if p == goal {
                let mut path = vec![];
                while p != start {
                    path.push(p);
                    p = visited[&p].1;
                }
                return Some(path);
            }
            if visited[&p].0 < cost {
                continue;
            }
            for d in HEX_DIRS {
                let q = p + d;
                if map.get(&q) == Some(&0) && visited.get(&q).is_none_or(|(g, _)| *g > cost + 1) {
                    visited.insert(q, (cost + 1, p));
                    open.push(Reverse((cost + 1 + hex_dist(q, goal), cost + 1, q.x, q.y)));
                }
            }
        }
        return None;
    }
    let s_idx = grid_idx(start)?;
    let g_idx = grid_idx(goal)?;
    let mut prev = [NONE_IDX; GRID_LEN];
    let mut dist = [u16::MAX; GRID_LEN];
    prev[s_idx] = s_idx as u16;
    dist[s_idx] = 0;
    let h = |p: IVec2| hex_dist(p, goal) as u16;
    let mut open = BinaryHeap::new();
    open.push(Reverse((h(start), 0u16, s_idx as u16)));
    while let Some(Reverse((_, g, cur_u16))) = open.pop() {
        let cur = cur_u16 as usize;
        if cur == g_idx {
            let mut path = vec![];
            let mut v = cur;
            while v != s_idx {
                path.push(idx_pos(v));
                v = prev[v] as usize;
            }
            return Some(path);
        }
        if g > dist[cur] {
            continue;
        }
        let p = idx_pos(cur);
        for d in HEX_DIRS {
            let v = p + d;
            let Some(vi) = grid_idx(v) else { continue };
            let ng = g + 1;
            if ng < dist[vi] && map.get(&v) == Some(&0) {
                dist[vi] = ng;
                prev[vi] = cur_u16;
                open.push(Reverse((ng + h(v), ng, vi as u16)));
            }
        }
    }
    None
}
fn path_to(map: &HashMap<IVec2, usize>, pos: Vec2, goal: IVec2) -> Vec<IVec2> {
    let start = crate::sim::hex_round(pos);
    let mut path = route(map, start, goal).unwrap();
    if pos != start.as_vec2() {
        path.push(start);
    }
    path
}
impl Kit {
    fn needed(self, s: &Site) -> bool {
        !s.paused
            && match self {
                Self::Spade => matches!(
                    s.construction,
                    Some(Construction::NeedsDigging | Construction::Digging)
                ),
                Self::Hammer => {
                    matches!(
                        s.construction,
                        Some(Construction::Level | Construction::Hammering)
                    ) && s.delivered == s.cost().total()
                }
            }
    }
}

impl World {
    pub fn crew_count(&self, k: Kit) -> usize {
        self.workers
            .iter()
            .filter(|w| {
                w.profession == Profession::Crew(k) || matches!(w.job, Job::PickKit(t,_) if t==k)
            })
            .count()
    }
    pub fn free_kits(&self, k: Kit) -> usize {
        let ground = self
            .piles
            .iter()
            .filter(|p| p.item == crate::piles::Item::Kit(k))
            .map(|p| p.count)
            .sum::<u32>();
        let reserved = self
            .workers
            .iter()
            .filter(|a| matches!(a.job,Job::PickKit(t,_) if t==k))
            .count();
        (self.depot_kits[k as usize] + ground) as usize - reserved
    }
    fn recruit_crew(&mut self, k: Kit, amount: usize) {
        for _ in 0..amount.min(self.free_kits(k)) {
            let Some(id) = self.workers.iter().position(|w| {
                w.porter() && w.job == Job::Idle && w.order.is_none() && w.path.is_empty()
            }) else {
                break;
            };
            let pos = hex_round(self.workers[id].pos);
            let source = self
                .piles
                .iter()
                .filter(|p| {
                    p.item == crate::piles::Item::Kit(k)
                        && self
                            .workers
                            .iter()
                            .filter(|w| w.job == Job::PickKit(k, Some(p.pos)))
                            .count()
                            < p.count as usize
                })
                .min_by_key(|p| hex_dist2(p.pos, pos))
                .map(|p| p.pos);
            let w = &mut self.workers[id];
            w.timer = 0.;
            w.job = Job::PickKit(k, source);
        }
    }
    pub fn change_crew(&mut self, k: Kit, delta: i32) {
        self.manual_crew[k as usize] = true;
        if delta > 0 {
            self.recruit_crew(k, delta as usize);
            return;
        }
        for _ in delta..0 {
            let Some(w) = self
                .workers
                .iter_mut()
                .filter(|w| {
                    w.profession == Profession::Crew(k)
                        || matches!(w.job, Job::PickKit(t,_) if t==k)
                })
                .min_by_key(|w| match w.job {
                    Job::PickKit(..) => 0,
                    Job::Idle => 1,
                    _ => 2,
                })
            else {
                break;
            };
            if w.profession == Profession::Crew(k) {
                let pos = hex_round(w.pos);
                let item = crate::piles::Item::Kit(k);
                if let Some(p) = self
                    .piles
                    .iter_mut()
                    .find(|p| p.pos == pos && p.item == item)
                {
                    p.count += 1;
                } else {
                    self.piles.push(crate::piles::Pile {
                        pos,
                        item,
                        count: 1,
                    });
                }
            }
            w.profession = Profession::Porter;
            w.job = Job::Idle;
            w.path.clear();
            w.order = None;
            w.timer = 0.;
            w.moving = false;
        }
    }
}
impl World {
    pub fn new() -> Self {
        let mut terrain = HashMap::new();
        let mut trees = HashSet::new();
        for x in -N..=N {
            for y in -N..=N {
                let p = ivec2(x, y);
                let r = hash(p);
                let wx = x as f32 + 0.5 * y as f32;
                let bank = (wx - 11. - (y as f32 * 0.28).sin() * 2.5).abs();
                let d0 = hex_dist2(p, IVec2::ZERO);
                let nw_mtn = hex_dist2(p, ivec2(-9, -8)) <= 14;
                let east_mtn = hex_dist2(p, ivec2(18, 6)) <= 16;
                let t = if bank < 1.55 && y % 14 != 0 {
                    1
                } else if (nw_mtn || east_mtn) && d0 > 36 {
                    8
                } else if d0 > 29 && r.is_multiple_of(53) {
                    7
                } else {
                    0
                };
                terrain.insert(p, t);
                if t == 0 && d0 > 20 && r % 100 < 27 {
                    trees.insert(p);
                }
            }
        }
        let mut reachable = HashSet::from([IVec2::ZERO]);
        let mut q = VecDeque::from([IVec2::ZERO]);
        while let Some(p) = q.pop_front() {
            for d in HEX_DIRS {
                let v = p + d;
                if terrain.get(&v) == Some(&0) && reachable.insert(v) {
                    q.push_back(v)
                }
            }
        }
        terrain.iter_mut().for_each(|(p, t)| {
            if *t == 0 && !reachable.contains(p) {
                *t = 7
            }
        });
        trees.retain(|p| reachable.contains(p));
        let stone_nodes = terrain
            .iter()
            .filter_map(|(&p, &t)| (t == 7).then_some((p, STONE_PER_ROCK)))
            .collect();
        let deposits = terrain
            .iter()
            .filter_map(|(&p, &t)| {
                if t != 8 {
                    return None;
                }
                let ore = match (p.x.abs() + p.y.abs()) % 3 {
                    0 => Some(OreKind::Coal),
                    1 => Some(OreKind::Iron),
                    _ => Some(OreKind::Gold),
                };
                Some((
                    p,
                    Deposit {
                        ore,
                        amount: ORE_PER_DEPOSIT,
                        prospected: false,
                    },
                ))
            })
            .collect();
        let enemy_base = terrain
            .iter()
            .filter(|&(&p, &t)| {
                t == 0 && (p.x as f32 + 0.5 * p.y as f32) >= 18. && !trees.contains(&p)
            })
            .min_by_key(|&(&p, _)| (hex_dist2(p, ivec2(26, -3)), p.x, p.y))
            .map_or(ivec2(26, -3), |(&p, _)| p);
        let enemy_tower = terrain
            .iter()
            .filter(|&(&p, &t)| {
                t == 0
                    && (p.x as f32 + 0.5 * p.y as f32) >= 14.5
                    && hex_dist2(p, enemy_base) >= 25
                    && !trees.contains(&p)
            })
            .min_by_key(|&(&p, _)| (hex_dist2(p, ivec2(20, -3)), p.x, p.y))
            .map_or(ivec2(20, -3), |(&p, _)| p);
        let mut enemy = EnemyFaction::new(enemy_base, enemy_tower);
        enemy.raids_enabled = false;
        Self {
            home: IVec2::ZERO,
            measured: false,
            shared: false,
            grow_trees: true,
            piles: vec![],
            rival: None,
            valley: Valley::default(),
            manual_crew: [false; 2],
            depot_kits: [5, 5],
            rush: None,
            direct_runs: 0,
            pickup_streak: 0,
            hauling: true,
            rack: Rack::initial(),
            priority: None,
            upgrades: 0,
            terrain,
            stone_nodes,
            deposits,
            saplings: HashMap::new(),
            plots: HashSet::new(),
            trees,
            sites: vec![],
            food: 0,
            water: 0,
            flour: 0,
            bread: 0,
            fish: 0,
            pigs: 0,
            meat: 0,
            coal: 0,
            iron_ore: 0,
            iron: 0,
            gold_ore: 0,
            gold: 0,
            swords: 0,
            bows: 0,
            logs: 0,
            boards: 0,
            stone: 0,

            baked_gain: 0,
            bread_baked: 0,
            fish_caught: 0,
            meat_produced: 0,
            grain_used: 0,
            mine_food: 0,
            coal_mined: 0,
            iron_smelted: 0,
            gold_smelted: 0,
            swords_forged: 0,
            bows_forged: 0,
            tools_forged: 0,
            logs_burned: 0,
            territory_rules: false,
            recruit_mode: RecruitMode::Mixed,
            soldiers: Vec::new(),
            next_unit_id: 1,
            arrows: Vec::new(),
            enemy,
            tower_cd: Vec::new(),
            workers: (0..4)
                .map(|i| {
                    let mut a = Worker::new(vec2(i as f32 - 2., 2.));
                    if i >= 2 {
                        a.profession =
                            Profession::Crew(if i == 2 { Kit::Spade } else { Kit::Hammer });
                    }
                    a
                })
                .collect(),
        }
    }
    pub fn outposts(&self) -> u32 {
        self.sites
            .iter()
            .filter(|s| s.kind == 14 && s.is_built())
            .count() as u32
    }
    pub fn wood_cap(&self) -> u32 {
        64 + 32 * (self.upgrades + self.outposts())
    }
    pub fn food_cap(&self) -> u32 {
        2 * self.wood_cap()
    }
    pub fn depot_get(&self, depot: Option<usize>, g: Good) -> u32 {
        if let Some(i) = depot {
            return self.sites[i].stock.get(g);
        }
        match g {
            Good::Log => self.logs,
            Good::Board => self.boards,
            Good::Stone => self.stone,
            Good::Grain => self.food,
            Good::Water => self.water,
            Good::Flour => self.flour,
            Good::Bread => self.bread,
            Good::Fish => self.fish,
            Good::Pig => self.pigs,
            Good::Meat => self.meat,
            Good::Coal => self.coal,
            Good::IronOre => self.iron_ore,
            Good::Iron => self.iron,
            Good::GoldOre => self.gold_ore,
            Good::Gold => self.gold,
            Good::Sword => self.swords,
            Good::Bow => self.bows,
        }
    }
    pub fn owner_at(&self, p: IVec2) -> Option<FactionId> {
        let mut best: Option<(FactionId, i32)> = None;
        let mut consider = |f: FactionId, anchor: IVec2, r2: i32| {
            let d2 = hex_dist2(p, anchor);
            if d2 <= r2 && best.is_none_or(|(_, bd)| d2 < bd) {
                best = Some((f, d2));
            }
        };
        for &p in &self.valley.markers {
            consider(PLAYER, p, 36);
        }
        consider(PLAYER, self.home, DEPOT_TERRITORY_R2);
        for s in &self.sites {
            if s.kind == 8 && s.is_built() && s.garrison > 0 {
                consider(PLAYER, s.pos, TOWER_TERRITORY_R2);
            }
        }
        if self.enemy.alive {
            consider(ENEMY, self.enemy.base_pos, ENEMY_BASE_R2);
        }
        for t in &self.enemy.towers {
            let r2 = if t.owner == PLAYER {
                TOWER_TERRITORY_R2
            } else {
                ENEMY_TOWER_R2
            };
            consider(t.owner, t.pos, r2);
        }
        best.map(|(f, _)| f)
    }
    pub fn max_soldiers(&self) -> usize {
        let homes = self
            .sites
            .iter()
            .filter(|s| s.capacity() > 0 && s.is_built())
            .count();
        let barracks = self
            .sites
            .iter()
            .filter(|s| s.kind == 23 && s.is_built())
            .count();
        4 + 2 * homes + 4 * barracks
    }
    pub fn player_soldier_count(&self) -> usize {
        self.soldiers.iter().filter(|s| s.faction == PLAYER).count()
    }
    pub fn spawn_soldier(&mut self, faction: FactionId, kind: SoldierKind, pos: Vec2) -> UnitId {
        let id = self.next_unit_id;
        self.next_unit_id += 1;
        self.soldiers.push(Soldier::new(id, faction, kind, pos));
        id
    }
    pub fn command_soldiers(&mut self, ids: &[UnitId], goal: Vec2, target_unit: Option<UnitId>) {
        let n = ids.len().max(1);
        let cols = (n as f32).sqrt().ceil() as usize;
        for (idx, &uid) in ids.iter().enumerate() {
            if let Some(s) = self
                .soldiers
                .iter_mut()
                .find(|s| s.id == uid && s.faction == PLAYER)
            {
                let row = idx / cols;
                let col = idx % cols;
                let rows = n.div_ceil(cols);
                let width = cols.min(n - row * cols);
                let r = (row as f32 - (rows - 1) as f32 * 0.5) * 0.9;
                let x = (col as f32 - (width - 1) as f32 * 0.5) * 0.9;
                let off = vec2(x - r * 0.5, r);
                s.order = Some((goal + off).clamp(Vec2::splat(-N as f32), Vec2::splat(N as f32)));
                s.target_unit = target_unit;
            }
        }
    }
    pub fn demobilize_soldier(&mut self, id: UnitId) -> bool {
        if let Some(pos) = self
            .soldiers
            .iter()
            .position(|s| s.id == id && s.faction == PLAYER)
        {
            let s = self.soldiers.remove(pos);
            self.workers.push(Worker::new(Vec2::ZERO));
            match s.kind {
                SoldierKind::Swordsman => self.swords += 1,
                SoldierKind::Archer => self.bows += 1,
            }
            true
        } else {
            false
        }
    }
    pub fn total_good(&self, g: Good) -> u32 {
        let n = self.ground_materials();
        let outside = match g {
            Good::Log => n.logs,
            Good::Board => n.boards,
            Good::Stone => n.stone,
            _ => 0,
        };
        outside
            + self.depot_get(None, g)
            + self
                .sites
                .iter()
                .filter(|s| s.is_built())
                .map(|s| s.stock.get(g))
                .sum::<u32>()
    }
    pub fn total_prepared_food(&self) -> u32 {
        self.total_good(Good::Bread) + self.total_good(Good::Fish) + self.total_good(Good::Meat)
    }
    pub fn total_edible_food(&self) -> u32 {
        self.total_good(Good::Grain) + self.total_prepared_food()
    }
    pub fn river_bank_near(&self, p: IVec2) -> Option<IVec2> {
        river_bank_near_map(&self.terrain, p)
    }
    pub fn reserved_mats(&self) -> MatCost {
        let mut r = MatCost::default();
        for s in &self.sites {
            if !s.is_built() {
                r.logs += s.reserved_mats.logs;
                r.boards += s.reserved_mats.boards;
                r.stone += s.reserved_mats.stone;
            }
        }
        r
    }
    pub fn available_logs(&self) -> u32 {
        (self.logs + self.ground_materials().logs).saturating_sub(
            self.reserved_mats().logs
                + self
                    .workers
                    .iter()
                    .flat_map(|w| &w.booked)
                    .filter(|&&g| g == Good::Log)
                    .count() as u32,
        )
    }
    pub fn available_boards(&self) -> u32 {
        (self.boards + self.ground_materials().boards).saturating_sub(self.reserved_mats().boards)
    }
    pub fn available_stone(&self) -> u32 {
        (self.stone + self.ground_materials().stone).saturating_sub(self.reserved_mats().stone)
    }
    #[cfg(test)]
    pub fn equipped_tools(&self) -> u32 {
        let site_tools: u32 = self
            .sites
            .iter()
            .map(|s| {
                if s.kind != 8 && Tool::for_kind(s.kind).is_some() && s.equipped {
                    1
                } else if s.kind == 8 {
                    s.garrison
                } else {
                    0
                }
            })
            .sum();
        let in_transit = self
            .jobs()
            .map(|job| match job {
                Job::Garrison(_) => 1,
                Job::ToolDeliver(..) => 2,
                _ => 0,
            })
            .sum::<u32>();
        site_tools + in_transit
    }
    pub fn population(&self) -> usize {
        self.workers.len() + self.player_soldier_count()
    }
    pub fn rank(&self) -> (usize, &'static str, &'static str) {
        let has = |k: usize| self.sites.iter().any(|s| s.kind == k && s.is_built());
        let pop = self.population();
        let has_guard = self
            .sites
            .iter()
            .any(|s| s.kind == 8 && s.is_built() && s.garrison > 0);
        if !has(2) || !has(4) {
            (0, "Telep", "Építs Favágóházat és Fűrészmalmot")
        } else if !has(5) || !has(6) {
            (1, "Falu", "Építs Kőfejtőt és Kovácsműhelyt")
        } else if !has(7) || (self.upgrades == 0 && self.outposts() == 0) || pop < 12 {
            (
                2,
                "Nagyközség",
                "Építs Pékséget, bővítsd a Raktárat, 12 lakos",
            )
        } else if !has(19) || !has_guard || pop < 16 {
            (
                3,
                "Mezőváros",
                "Építs Vasolvasztót, Őrtornyot (1+ őr), 16 lakos",
            )
        } else if self.gold_smelted == 0 {
            (3, "Mezőváros", "Olvassz Aranyrudat az Aranyolvasztóban!")
        } else {
            (4, "Váruradalom", "Győzelem! Virágzó kárpáti uradalom")
        }
    }
    pub fn food_balance(&self) -> FoodBalance {
        let mut bal = FoodBalance {
            depot: self.total_edible_food(),

            baked_gain: self.baked_gain,
            fish_caught: self.fish_caught,
            meat_produced: self.meat_produced,
            grain_used: self.grain_used,
            mine_food: self.mine_food + self.valley.food_used + self.valley.service_food,
            ..Default::default()
        };
        bal.harvested = self.sites.iter().map(|s| s.harvests).sum();
        for job in self.jobs() {
            bal.in_transit += match job {
                Job::GrainDelivery(_) | Job::FishDeliver(..) => 1,
                Job::MeatDeliver(_) => 2,
                Job::BreadDeliver(_) => 3,
                Job::HaulDeliver(_, _, g, n) if g.is_edible() => n,
                _ => 0,
            };
        }
        bal
    }
    pub fn pause_reason(&self, id: usize) -> Option<&'static str> {
        let a = &self.workers[id];
        if a.job == Job::Idle
            && matches!(a.profession, Profession::Specialist { kind: 2, .. })
            && self.logs >= self.wood_cap()
        {
            return Some("A raktár megtelt (rönk)");
        }
        None
    }
    pub fn expand(&mut self) {
        if self.boards >= UPGRADE_COST && self.available_boards() >= UPGRADE_COST {
            self.boards -= UPGRADE_COST;
            self.upgrades += 1;
        }
    }
    pub fn assigned_boards(&self) -> u32 {
        self.boards
            + self
                .workers
                .iter()
                .filter(|w| matches!(w.job, Job::Collect(_) | Job::Deliver(_)))
                .count() as u32
                * LOAD
    }
    pub fn free(&self, p: IVec2) -> bool {
        self.terrain.get(&p) == Some(&0)
            && self.rival_at(p).is_none_or(|(t, q)| {
                !t.trees.contains(&q)
                    && !t.saplings.contains_key(&q)
                    && t.sites.iter().all(|s| {
                        hex_dist2(s.pos, q) > 4 && !s.field.is_some_and(|f| f.contains(&q))
                    })
            })
            && self.piles.iter().all(|s| hex_dist2(s.pos, p) > 1)
            && hex_dist2(p, self.home) > 4
            && !self.trees.contains(&p)
            && !self.saplings.contains_key(&p)
            && !self.plots.contains(&p)
            && self
                .sites
                .iter()
                .all(|s| hex_dist2(s.pos, p) > 4 && !s.field.is_some_and(|land| land.contains(&p)))
    }
    pub fn field_at(&self, p: IVec2) -> Option<[IVec2; 4]> {
        let x = IVec2::X;
        let y = IVec2::Y;
        for (start, a, b) in [
            (p + x + y, x, y),
            (p + y * 2, y, x),
            (p + x * 2, x, y),
            (p - y * 2, -y, x),
            (p - x * 2, -x, y),
            (p + ivec2(2, -2), x, y),
            (p + ivec2(-2, 2), -x, -y),
        ] {
            let land = [start, start + b, start + a, start + a + b];
            if land.iter().all(|v| {
                self.terrain.get(v) == Some(&0)
                    && hex_dist2(*v, self.home) > 2
                    && !self.piles.iter().any(|s| s.pos == *v)
                    && !self.trees.contains(v)
                    && !self.plots.contains(v)
                    && !self.saplings.contains_key(v)
                    && self.sites.iter().all(|s| {
                        hex_dist2(s.pos, *v) > 1 && !s.field.is_some_and(|f| f.contains(v))
                    })
            }) {
                return Some(land);
            }
        }
        None
    }
    pub fn can_move_field(&self, site_idx: usize, anchor: IVec2) -> Option<[IVec2; 4]> {
        let farm = self.sites.get(site_idx)?;
        if farm.kind != 1 {
            return None;
        }
        let land = [
            anchor,
            anchor + IVec2::X,
            anchor + IVec2::Y,
            anchor + IVec2::X + IVec2::Y,
        ];
        let valid = land.iter().all(|v| {
            self.terrain.get(v) == Some(&0)
                && hex_dist2(*v, self.home) > 2
                && hex_dist2(*v, farm.pos) <= 36
                && (!self.territory_rules || self.owner_at(*v) == Some(PLAYER))
                && !self.piles.iter().any(|s| s.pos == *v)
                && !self.trees.contains(v)
                && !self.plots.contains(v)
                && !self.saplings.contains_key(v)
                && self.sites.iter().enumerate().all(|(i, s)| {
                    hex_dist2(s.pos, *v) > 1
                        && (i == site_idx || !s.field.is_some_and(|f| f.contains(v)))
                })
        });
        valid.then_some(land)
    }
    pub fn move_field(&mut self, site_idx: usize, anchor: IVec2) -> bool {
        let Some(new_land) = self.can_move_field(site_idx, anchor) else {
            return false;
        };
        self.sites[site_idx].field = Some(new_land);
        for (idx, w) in self.workers.iter_mut().enumerate() {
            if self.sites[site_idx].staff == Some(idx)
                && let Job::Farm(p) = w.job
                && !new_land.contains(&p)
            {
                w.job = Job::Farm(new_land[idx % new_land.len()]);
                w.path.clear();
                w.timer = 0.;
            }
        }
        true
    }
    pub fn can_place(&self, p: IVec2, kind: usize) -> bool {
        if !self.free(p) {
            return false;
        }
        if self.territory_rules && self.owner_at(p) != Some(PLAYER) {
            return false;
        }
        match kind {
            1 => self.field_at(p).is_some(),
            9 | 11 | QUAY => self.river_bank_near(p).is_some(),
            17 => deposit_near(&self.deposits, p, OreKind::Coal).is_some(),
            18 => deposit_near(&self.deposits, p, OreKind::Iron).is_some(),
            20 => deposit_near(&self.deposits, p, OreKind::Gold).is_some(),
            _ => true,
        }
    }
    pub fn place(&mut self, p: IVec2, kind: usize) {
        if self.can_place(p, kind) {
            let field = if kind == 1 { self.field_at(p) } else { None };
            self.sites.push(Site {
                shifts: 0,
                store_only: None,
                paused: false,
                priority: false,
                area: None,
                batches: VecDeque::new(),
                pending: None,
                output: 0,
                porter: None,

                field,
                pos: p,
                kind,
                delivered: 0,
                reserved_mats: MatCost::default(),
                builder: None,
                construction: None,
                work_done: 0.,
                durations: if self.measured {
                    work_times(p, kind)
                } else {
                    [3., 4.]
                },
                equipped: matches!(kind, 14 | 23),
                garrison: 0,
                clock: 0.,
                staff: None,
                arrived: 0,
                harvests: 0,
                stock: LocalStock::default(),
            })
        }
    }
    pub fn command(&mut self, i: usize, p: IVec2) {
        let w = &mut self.workers[i];
        if matches!(w.job, Job::Saw(_)) {
            return;
        }
        if self.terrain.get(&p) != Some(&0) {
            return;
        }
        let start = crate::sim::hex_round(w.pos);
        if let Some(mut path) = route(&self.terrain, start, p) {
            path.push(start);
            w.path = path;
            w.order = Some(p);
            w.timer = 0.;
        }
    }
    pub fn tick(&mut self, dt: f32) {
        use Job::*;

        let avail_boards = self.available_boards();
        let avail_stone = self.available_stone();
        let demand = self.sites.iter().any(|s| {
            !s.paused
                && !s.is_built()
                && s.construction.is_none()
                && s.cost().logs > 0
                && s.cost().boards <= avail_boards
                && s.cost().stone <= avail_stone
        });
        if self.grow_trees {
            self.saplings.retain(|&p, age| {
                *age += dt;
                if *age >= if self.measured { 180. } else { GROW } {
                    self.trees.insert(p);
                    false
                } else {
                    true
                }
            });
        }
        if dt <= 0. {
            return;
        }
        self.arrivals(dt);
        self.reassign();
        self.services(dt);
        let mut nurseries = Vec::new();
        for (i, s) in self.sites.iter().enumerate() {
            if s.paused
                || s.kind != 3
                || !s.is_built()
                || s.clock < 3.
                || !s.equipped
                || self
                    .workers
                    .iter()
                    .any(|w| matches!(w.job,Nursery(j,_)|Plant(j,_) if j==i))
            {
                continue;
            }
            let mut spots = vec![];
            let center = s.area.unwrap_or(s.pos);
            for x in -6..=6 {
                for y in -6..=6 {
                    let p = center + ivec2(x, y);
                    if hex_dist2(center, p) <= 36
                        && self.free(p)
                        && p.x != self.home.x
                        && p.y != self.home.y
                        && std::iter::once(self.home)
                            .chain(self.sites.iter().map(|s| s.pos))
                            .all(|b| {
                                let dy = p.y - b.y;
                                let dx2 = 2 * (p.x - b.x) + dy;
                                dx2.abs() > 2 || !(1..=3).contains(&dy)
                            })
                    {
                        spots.push(p)
                    }
                }
            }
            spots.sort_by_key(|p| (hex_dist2(*p, s.pos), hash(*p)));
            nurseries.push((i, spots));
        }
        for (i, spots) in &nurseries {
            if spots.is_empty() {
                self.sites[*i].clock = 0.;
            }
        }
        let mut busy: Vec<_> = self
            .workers
            .iter()
            .filter_map(|w| if let Cut(p) = w.job { Some(p) } else { None })
            .collect();
        let mut busy_rocks: HashMap<IVec2, u32> = HashMap::new();
        for w in &self.workers {
            if let Quarry(_, _, rock) = w.job {
                *busy_rocks.entry(rock).or_insert(0) += 1;
            }
        }
        let logging = self.sites.iter().any(|s| s.kind == 2 && s.is_built());
        let reserve_for_lodge = self.sites.iter().any(|s| s.kind == 1 && s.is_built()) && !logging;
        // Stock already on the way counts toward capacity until it arrives.
        let mut board_space = self.wood_cap().saturating_sub(self.assigned_boards());
        let mut log_space = self.wood_cap().saturating_sub(self.logs);
        let mut stone_space = self.wood_cap().saturating_sub(self.stone);
        let mut tool_space = self.wood_cap().saturating_sub(self.rack.total());
        let mut water_space = self.wood_cap().saturating_sub(self.total_good(Good::Water));
        let mut flour_space = self.wood_cap().saturating_sub(self.total_good(Good::Flour));
        let mut pig_space = self.wood_cap().saturating_sub(self.total_good(Good::Pig));
        let mut coal_space = self.wood_cap().saturating_sub(self.total_good(Good::Coal));
        let mut iron_ore_space = self
            .wood_cap()
            .saturating_sub(self.total_good(Good::IronOre));
        let mut iron_space = self.wood_cap().saturating_sub(self.total_good(Good::Iron));
        let mut gold_ore_space = self
            .wood_cap()
            .saturating_sub(self.total_good(Good::GoldOre));
        let mut gold_space = self.wood_cap().saturating_sub(self.total_good(Good::Gold));
        let mut sword_space = self.wood_cap().saturating_sub(self.total_good(Good::Sword));
        let mut bow_space = self.wood_cap().saturating_sub(self.total_good(Good::Bow));
        let mut outside = self.ground_materials();
        let mut reserved_mats = self.reserved_mats();
        let mut booked = LocalStock::default();
        for g in self.workers.iter().flat_map(|w| &w.booked) {
            *booked.get_mut(*g) += 1;
        }
        let prepared_chain = self
            .sites
            .iter()
            .any(|s| matches!(s.kind, 7 | 11 | 13 | 28) && s.is_built());
        let mut food_space = self.food_cap().saturating_sub(self.total_edible_food());

        let mut garrison_enroute = vec![0u32; self.sites.len()];
        let mut busy_prospects: Vec<IVec2> = Vec::new();
        let mut haul_active: Vec<(Option<usize>, Option<usize>, Good)> = Vec::new();
        for job in self.jobs() {
            match job {
                Cut(_) | Return => log_space = log_space.saturating_sub(1),
                Quarry(..) | StoneReturn => stone_space = stone_space.saturating_sub(1),
                Farm(_) | Harvest(_) | GrainDelivery(_) | Fish(..) | FishDeliver(..) => {
                    food_space = food_space.saturating_sub(1)
                }
                BakeFetch(_) | BakeCarry(_) | Bake(_) | BreadDeliver(_) => {
                    food_space = food_space.saturating_sub(3)
                }
                Hunt(..) | ButcherFetch(_) | ButcherCarry(_) | Butcher(_) | MeatDeliver(_) => {
                    food_space = food_space.saturating_sub(2)
                }
                WaterDraw(..) | WaterDeliver(..) => water_space = water_space.saturating_sub(2),
                GrainMillFetch(_) | GrainMillCarry(_) | Grind(_) | FlourDeliver(_) => {
                    flour_space = flour_space.saturating_sub(2)
                }
                PigFetch(_) | PigCarry(_) | RaisePig(_) | PigDeliver(_) => {
                    pig_space = pig_space.saturating_sub(2)
                }
                CharcoalFetch(_) | CharcoalCarry(_) | BurnCharcoal(_) | CoalDeliver(_) => {
                    coal_space = coal_space.saturating_sub(2)
                }
                MineWork(_, ore, _) | MineDeliver(_, ore, _) => match ore {
                    OreKind::Coal => coal_space = coal_space.saturating_sub(2),
                    OreKind::Iron => iron_ore_space = iron_ore_space.saturating_sub(2),
                    OreKind::Gold => gold_ore_space = gold_ore_space.saturating_sub(2),
                },
                SmeltFetch(_, ore) | SmeltCarry(_, ore) | Smelt(_, ore) | BarDeliver(_, ore) => {
                    match ore {
                        OreKind::Iron => iron_space = iron_space.saturating_sub(2),
                        OreKind::Gold => gold_space = gold_space.saturating_sub(2),
                        OreKind::Coal => (),
                    }
                }
                WeaponFetch(_, sk)
                | WeaponCarry(_, sk)
                | ForgeWeapon(_, sk)
                | WeaponDeliver(_, sk) => match sk {
                    SoldierKind::Swordsman => sword_space = sword_space.saturating_sub(2),
                    SoldierKind::Archer => bow_space = bow_space.saturating_sub(2),
                },
                Prospect(_, _, mtn) => busy_prospects.push(mtn),
                SmithFetch(_) | SmithCarry(_) | Forge(_) | ToolDeliver(..) => {
                    tool_space = tool_space.saturating_sub(2)
                }
                HaulFetch(from, to, g, _) => {
                    haul_active.push((from, to, g));
                }
                HaulDeliver(from, to, g, n) => {
                    haul_active.push((from, to, g));
                    match g {
                        Good::Water => water_space = water_space.saturating_sub(n),
                        Good::Flour => flour_space = flour_space.saturating_sub(n),
                        Good::Pig => pig_space = pig_space.saturating_sub(n),
                        Good::Coal => coal_space = coal_space.saturating_sub(n),
                        Good::IronOre => iron_ore_space = iron_ore_space.saturating_sub(n),
                        Good::GoldOre => gold_ore_space = gold_ore_space.saturating_sub(n),
                        _ => (),
                    }
                    if g.is_edible() {
                        food_space = food_space.saturating_sub(n);
                    }
                }
                Garrison(i) => garrison_enroute[i] += 1,
                _ => (),
            }
        }
        let mut available = self.rack;
        for worker in &self.workers {
            if let Equip(i) = worker.job
                && let Some(tool) = Tool::for_kind(self.sites[i].kind)
            {
                available[tool] -= 1;
                if tool == Tool::Spear {
                    garrison_enroute[i] += 1;
                }
            }
        }
        let mut forecast = self.rack.forecast(self.jobs());
        let demand_tools = Rack::needs(&self.sites);
        let mut enlisted = Vec::new();
        let mut slots = self.max_soldiers().saturating_sub(
            self.player_soldier_count()
                + self
                    .workers
                    .iter()
                    .filter(|w| matches!(w.job, Enlist(_)))
                    .count(),
        );
        let prefer_bow = self
            .soldiers
            .iter()
            .filter(|s| s.faction == PLAYER && s.kind == SoldierKind::Swordsman)
            .count()
            * 2
            > self.player_soldier_count();
        let mut crews = vec![0usize; self.sites.len()];
        for w in &mut self.workers {
            if let Dig(i) | Hammer(i) = w.job {
                let k = if matches!(w.job, Dig(_)) {
                    Kit::Spade
                } else {
                    Kit::Hammer
                };
                if !k.needed(&self.sites[i]) {
                    w.job = Idle;
                    w.path.clear();
                    w.timer = 0.;
                } else {
                    w.station = crews[i];
                    crews[i] += 1;
                }
            }
        }
        for (i, s) in self.sites.iter_mut().enumerate() {
            if crews[i] == 0 {
                match s.construction {
                    Some(Construction::Digging) => {
                        s.construction = Some(Construction::NeedsDigging)
                    }
                    Some(Construction::Hammering) => s.construction = Some(Construction::Level),
                    _ => (),
                }
            }
        }
        for kit in [Kit::Spade, Kit::Hammer] {
            if !self.manual_crew[kit as usize]
                && self.crew_count(kit) == 0
                && self.sites.iter().any(|s| kit.needed(s))
            {
                self.recruit_crew(kit, 1);
            }
        }
        for (id, w) in self.workers.iter_mut().enumerate() {
            w.moving = false;
            if let Dig(i) | Hammer(i) = w.job {
                let expected = if matches!(w.job, Dig(_)) {
                    Construction::Digging
                } else {
                    Construction::Hammering
                };
                if self.sites[i].construction != Some(expected) {
                    w.path.clear();
                    w.timer = 0.;
                    w.job = Idle;
                    continue;
                }
            }
            if let Some(&v) = w.path.last() {
                let d = v.as_vec2() - w.pos;
                let hlen = hex_world(d).length();
                if hlen > 0. && dt > 0. {
                    w.facing = d / hlen;
                    w.moving = true;
                    w.stride = (w.stride + hlen.min(dt * WALK) * std::f32::consts::TAU / 1.35)
                        .rem_euclid(std::f32::consts::TAU);
                }
                if hlen > dt * WALK {
                    w.pos += d * (dt * WALK / hlen);
                } else {
                    w.pos = v.as_vec2();
                    w.path.pop();
                }
                continue;
            }
            if w.order.take().is_some() {
                w.timer = -2.;
            }
            if w.timer < 0. {
                w.timer += dt;
                continue;
            }

            if w.job == Idle {
                if let Profession::Crew(k) = w.profession {
                    let Some((i, site)) = self
                        .sites
                        .iter_mut()
                        .enumerate()
                        .filter(|(_, s)| k.needed(s))
                        .min_by_key(|(i, s)| {
                            (!s.priority, crews[*i], hex_dist2(hex_round(w.pos), s.pos))
                        })
                    else {
                        continue;
                    };
                    let (stage, job) = match k {
                        Kit::Spade => (Construction::Digging, Dig(i)),
                        Kit::Hammer => (Construction::Hammering, Hammer(i)),
                    };
                    w.station = crews[i];
                    crews[i] += 1;
                    site.construction = Some(stage);
                    w.job = job;
                } else if let Profession::Specialist { site: i, kind } = w.profession {
                    let s = &mut self.sites[i];
                    if s.kind == 0 {
                        continue;
                    }
                    debug_assert_eq!(kind, s.kind);
                    if let Some(task) = s.pending.filter(|t| t.pickup.is_none()) {
                        s.pending = None;
                        s.staff = Some(id);
                        w.job = task.job;
                    } else if s.staff.is_none()
                        && !s.paused
                        && (s.pending.is_none()
                            || (matches!(kind, 1 | 2 | 5 | 9 | 11) && s.batches.len() < 3))
                    {
                        match kind {
                            17 | 18 | 20 => {
                                let (ore, meal) = s.mine().unwrap();
                                let space = match ore {
                                    OreKind::Coal => &mut coal_space,
                                    OreKind::Iron => &mut iron_ore_space,
                                    OreKind::Gold => &mut gold_ore_space,
                                };
                                if *space >= 2 && deposit_near(&self.deposits, s.pos, ore).is_some()
                                {
                                    if s.shifts == 0
                                        && let Some(g) = [meal, Good::Bread, Good::Meat, Good::Fish]
                                            .into_iter()
                                            .find(|&g| s.stock.get(g) > 0)
                                    {
                                        *s.stock.get_mut(g) -= 1;
                                        s.shifts = if g == meal { 3 } else { 1 };
                                        self.mine_food += 1;
                                    }
                                    if s.shifts > 0 {
                                        let preferred = s.shifts > 1;
                                        s.shifts -= 1;
                                        *space -= 2;
                                        w.job = MineWork(i, ore, preferred);
                                    }
                                }
                            }
                            SURVEY if s.area.is_some() => {
                                w.job = Explore(i, s.area.take().unwrap());
                            }
                            HUNTER if food_space >= 2 && s.clock >= 20. => {
                                let center = s.area.unwrap_or(s.pos);
                                if let Some(&p) = self
                                    .trees
                                    .iter()
                                    .filter(|&&p| hex_dist2(p, center) <= 100)
                                    .min_by_key(|&&p| (hex_dist2(p, center), p.x, p.y))
                                {
                                    w.job = Hunt(i, p);
                                    food_space -= 2;
                                }
                            }
                            1 if food_space > 0 && (food_space > 6 || !prepared_chain) => {
                                let land = s.field.unwrap();
                                w.job = Farm(land[s.harvests as usize % land.len()]);
                                food_space -= 1;
                            }
                            2 if log_space > 0 => {
                                if let Some(&p) = self
                                    .trees
                                    .iter()
                                    .filter(|p| {
                                        !busy.contains(p)
                                            && s.area
                                                .is_none_or(|center| hex_dist2(**p, center) <= 36)
                                    })
                                    .min_by_key(|p| {
                                        (hex_dist2(**p, s.area.unwrap_or(s.pos)), p.x, p.y)
                                    })
                                {
                                    log_space -= 1;
                                    busy.push(p);
                                    w.job = Cut(p);
                                }
                            }
                            3 => {
                                if let Some((_, spots)) = nurseries.iter().find(|(j, _)| *j == i)
                                    && let Some(&p) = spots.iter().find(|&&p| self.plots.insert(p))
                                {
                                    w.job = Nursery(i, p);
                                }
                            }
                            5 if stone_space > 0 => {
                                if let Some((rock, stand)) = self
                                    .stone_nodes
                                    .iter()
                                    .filter(|&(&rp, &rem)| {
                                        rem > busy_rocks.get(&rp).copied().unwrap_or(0)
                                            && hex_dist2(rp, s.area.unwrap_or(s.pos)) <= 144
                                    })
                                    .filter_map(|(&rp, _)| {
                                        HEX_DIRS
                                            .into_iter()
                                            .map(|d| rp + d)
                                            .find(|st| self.terrain.get(st) == Some(&0))
                                            .map(|st| (rp, st))
                                    })
                                    .min_by_key(|(rp, _)| (hex_dist2(*rp, s.pos), rp.x, rp.y))
                                {
                                    stone_space -= 1;
                                    *busy_rocks.entry(rock).or_insert(0) += 1;
                                    w.job = Quarry(i, stand, rock);
                                }
                            }
                            9 if water_space >= 2 => {
                                if let Some(bank) = river_bank_near_map(&self.terrain, s.pos) {
                                    water_space -= 2;
                                    w.job = WaterDraw(i, bank);
                                }
                            }
                            11 if food_space > 0 => {
                                if let Some(bank) = river_bank_near_map(&self.terrain, s.pos) {
                                    food_space -= 1;
                                    w.job = Fish(i, bank);
                                }
                            }
                            15 => {
                                if let Some((mtn, stand)) = self
                                    .deposits
                                    .iter()
                                    .filter(|&(&mp, dep)| {
                                        !dep.prospected
                                            && !busy_prospects.contains(&mp)
                                            && hex_dist2(mp, s.area.unwrap_or(s.pos)) <= 256
                                    })
                                    .filter_map(|(&mp, _)| {
                                        HEX_DIRS
                                            .into_iter()
                                            .map(|d| mp + d)
                                            .find(|st| self.terrain.get(st) == Some(&0))
                                            .map(|st| (mp, st))
                                    })
                                    .min_by_key(|(mp, _)| (hex_dist2(*mp, s.pos), mp.x, mp.y))
                                {
                                    busy_prospects.push(mtn);
                                    w.job = Prospect(i, stand, mtn);
                                }
                            }
                            _ => (),
                        }
                        if w.job != Idle {
                            s.staff = Some(id);
                        }
                    }
                } else if self.pickup_streak < 2
                    && let Some((i, site)) = self
                        .sites
                        .iter_mut()
                        .enumerate()
                        .filter(|(_, s)| {
                            s.pending.is_some_and(|t| t.pickup.is_some()) && s.porter.is_none()
                        })
                        .min_by_key(|(_, s)| {
                            (
                                !s.priority,
                                self.rush.is_none()
                                    || s.pending.unwrap().job.output_good() != self.rush,
                                hex_dist2(hex_round(w.pos), s.pending.unwrap().pickup.unwrap()),
                            )
                        })
                {
                    self.pickup_streak += 1;
                    let task = site.pending.take().unwrap();
                    site.pending = site.batches.pop_front();
                    w.job = task.job;
                    w.pickup = task.pickup;
                    site.porter = Some(id);
                    w.freight_site = Some(i);
                } else if let Some((i, s)) = self
                    .sites
                    .iter_mut()
                    .enumerate()
                    .filter(|(_, s)| {
                        if s.paused || s.is_built() || s.construction.is_some() {
                            return false;
                        }
                        let cost = s.cost();
                        let extra_logs = if !reserve_for_lodge || s.kind == 2 {
                            0
                        } else {
                            COST
                        };
                        (self.logs + outside.logs).saturating_sub(reserved_mats.logs + booked.logs)
                            >= cost.logs + extra_logs
                            && (self.boards + outside.boards).saturating_sub(reserved_mats.boards)
                                >= cost.boards
                            && (self.stone + outside.stone).saturating_sub(reserved_mats.stone)
                                >= cost.stone
                    })
                    .min_by_key(|(_, s)| !s.priority)
                {
                    let cost = s.cost();
                    s.builder = Some(id);
                    s.construction = Some(Construction::NeedsDigging);
                    s.reserved_mats = cost;
                    reserved_mats.logs += cost.logs;
                    reserved_mats.boards += cost.boards;
                    reserved_mats.stone += cost.stone;

                    w.job = Fetch(i)
                } else if self.hauling
                    && board_space >= LOAD
                    && let Some((i, s)) = self
                        .sites
                        .iter_mut()
                        .enumerate()
                        .filter(|(_, s)| s.kind == 4 && s.output >= LOAD && s.porter.is_none())
                        .max_by_key(|(_, s)| s.output)
                {
                    s.porter = Some(id);
                    board_space -= LOAD;

                    w.job = Collect(i)
                } else if let Some((i, s)) = self.sites.iter_mut().enumerate().find(|(i, s)| {
                    s.is_built()
                        && !s.equipped
                        && !s.busy()
                        && (s.kind == 6
                            || Tool::for_kind(s.kind).is_some_and(|t| {
                                available[t] > 0
                                    && (t != Tool::Spear || s.garrison + garrison_enroute[*i] < 2)
                            }))
                }) {
                    if let Some(tool) = Tool::for_kind(s.kind) {
                        available[tool] -= 1;
                        if tool == Tool::Spear {
                            garrison_enroute[i] += 1;
                        }
                    }
                    s.staff = Some(id);
                    w.job = Equip(i);
                } else if !demand
                    && self
                        .logs
                        .saturating_sub(booked.logs)
                        .saturating_sub(reserved_mats.logs)
                        > if !reserve_for_lodge { 0 } else { COST }
                    && let Some((i, s)) = self.sites.iter_mut().enumerate().find(|(_, s)| {
                        s.kind == 4
                            && s.is_built()
                            && !s.busy()
                            && s.equipped
                            && s.output + LOAD <= MILL_CAP
                    })
                {
                    w.booked.push(Good::Log);
                    booked.logs += 1;
                    s.staff = Some(id);

                    w.job = MillFetch(i)
                } else if !demand
                    && tool_space >= 2
                    && forecast.forge_needed(demand_tools, self.priority)
                    && self.iron.saturating_sub(booked.iron) >= 1
                    && self.coal.saturating_sub(booked.coal) >= 1
                    && let Some((i, s)) = self
                        .sites
                        .iter_mut()
                        .enumerate()
                        .find(|(_, s)| s.kind == 6 && s.equipped && s.is_built() && !s.busy())
                {
                    w.booked.push(Good::Iron);
                    booked.iron += 1;
                    w.booked.push(Good::Coal);
                    booked.coal += 1;
                    tool_space -= 2;
                    s.staff = Some(id);

                    w.job = SmithFetch(i)
                } else if !demand
                    && food_space >= 3
                    && let Some((i, s)) = self.sites.iter_mut().enumerate().find(|(_, s)| {
                        s.kind == 7
                            && (s.stock.water + self.water.saturating_sub(booked.water) > 0)
                            && (s.stock.flour + self.flour.saturating_sub(booked.flour) > 0)
                            && s.is_built()
                            && !s.busy()
                            && s.equipped
                    })
                {
                    let local = w.book_inputs(s, &mut booked, &[Good::Flour, Good::Water]);
                    food_space -= 3;

                    if local {
                        s.queue(Bake(i), None);
                    } else {
                        s.staff = Some(id);
                        w.job = BakeFetch(i);
                    }
                } else if !demand
                    && flour_space >= 2
                    && self.food.saturating_sub(booked.grain) >= 1
                    && !self.valley.favor_pigs(
                        &self.sites,
                        self.water.saturating_sub(booked.water),
                        pig_space,
                    )
                    && let Some((i, s)) = self
                        .sites
                        .iter_mut()
                        .enumerate()
                        .find(|(_, s)| s.kind == 10 && s.is_built() && !s.busy() && s.equipped)
                {
                    w.booked.push(Good::Grain);
                    booked.grain += 1;

                    flour_space -= 2;
                    s.staff = Some(id);

                    self.valley.grain_route += 1;
                    w.job = GrainMillFetch(i)
                } else if !demand
                    && pig_space >= 2
                    && self.food.saturating_sub(booked.grain) >= 1
                    && let Some((i, s)) = self.sites.iter_mut().enumerate().find(|(_, s)| {
                        s.kind == 12
                            && (s.stock.water + self.water.saturating_sub(booked.water) > 0)
                            && s.is_built()
                            && !s.busy()
                            && s.equipped
                    })
                {
                    w.booked.push(Good::Grain);
                    booked.grain += 1;
                    if s.stock.water > 0 {
                        w.local_input.push(Good::Water);
                    } else {
                        w.booked.push(Good::Water);
                        booked.water += 1;
                    }

                    pig_space -= 2;

                    s.staff = Some(id);
                    self.valley.grain_route += 1;
                    w.job = PigFetch(i);
                } else if !demand
                    && food_space >= 2
                    && let Some((i, s)) = self.sites.iter_mut().enumerate().find(|(_, s)| {
                        s.kind == 13
                            && (s.stock.pigs + self.pigs.saturating_sub(booked.pigs) > 0)
                            && s.is_built()
                            && !s.busy()
                            && s.equipped
                    })
                {
                    let local = w.book_inputs(s, &mut booked, &[Good::Pig]);
                    food_space -= 2;

                    if local {
                        s.queue(Butcher(i), None);
                    } else {
                        s.staff = Some(id);
                        w.job = ButcherFetch(i);
                    }
                } else if !demand
                    && coal_space >= 2
                    && self
                        .logs
                        .saturating_sub(booked.logs)
                        .saturating_sub(reserved_mats.logs)
                        >= 2 + if !reserve_for_lodge { 0 } else { COST }
                    && let Some((i, s)) = self
                        .sites
                        .iter_mut()
                        .enumerate()
                        .find(|(_, s)| s.kind == 16 && s.is_built() && !s.busy() && s.equipped)
                {
                    w.booked.push(Good::Log);
                    w.booked.push(Good::Log);
                    booked.logs += 2;

                    coal_space -= 2;
                    s.staff = Some(id);

                    w.job = CharcoalFetch(i)
                } else if let Some((i, g)) = self
                    .sites
                    .iter()
                    .enumerate()
                    .filter(|(i, s)| {
                        s.is_built()
                            && s.equipped
                            && !s.paused
                            && s.shifts == 0
                            && s.stock.prepared_food() == 0
                            && !haul_active.iter().any(|(_, to, _)| *to == Some(*i))
                    })
                    .filter_map(|(i, s)| {
                        let (ore, preferred) = s.mine()?;
                        deposit_near(&self.deposits, s.pos, ore)?;
                        [preferred, Good::Bread, Good::Fish, Good::Meat]
                            .into_iter()
                            .find(|&g| match g {
                                Good::Bread => self.bread > 0,
                                Good::Fish => self.fish > 0,
                                Good::Meat => self.meat > 0,
                                _ => false,
                            })
                            .map(|g| (i, g))
                    })
                    .min_by_key(|(i, _)| !self.sites[*i].priority)
                {
                    haul_active.push((None, Some(i), g));
                    w.job = HaulFetch(None, Some(i), g, 1);
                } else if !demand
                    && iron_space >= 2
                    && let Some((i, s)) = self.sites.iter_mut().enumerate().find(|(_, s)| {
                        s.kind == 19
                            && (s.stock.coal + self.coal.saturating_sub(booked.coal) > 0)
                            && (s.stock.iron_ore + self.iron_ore.saturating_sub(booked.iron_ore)
                                > 0)
                            && s.is_built()
                            && !s.busy()
                            && s.equipped
                    })
                {
                    let local = w.book_inputs(s, &mut booked, &[Good::IronOre, Good::Coal]);
                    iron_space -= 2;

                    if local {
                        s.queue(Smelt(i, OreKind::Iron), None);
                    } else {
                        s.staff = Some(id);
                        w.job = SmeltFetch(i, OreKind::Iron);
                    }
                } else if !demand
                    && gold_space >= 2
                    && let Some((i, s)) = self.sites.iter_mut().enumerate().find(|(_, s)| {
                        s.kind == 21
                            && (s.stock.coal + self.coal.saturating_sub(booked.coal) > 0)
                            && (s.stock.gold_ore + self.gold_ore.saturating_sub(booked.gold_ore)
                                > 0)
                            && s.is_built()
                            && !s.busy()
                            && s.equipped
                    })
                {
                    let local = w.book_inputs(s, &mut booked, &[Good::GoldOre, Good::Coal]);
                    gold_space -= 2;

                    if local {
                        s.queue(Smelt(i, OreKind::Gold), None);
                    } else {
                        s.staff = Some(id);
                        w.job = SmeltFetch(i, OreKind::Gold);
                    }
                } else if !demand
                    && self.iron.saturating_sub(booked.iron) >= 1
                    && let Some((i, sk)) = self.sites.iter().enumerate().find_map(|(i, s)| {
                        if s.kind != 22 || !s.is_built() || s.busy() || !s.equipped {
                            return None;
                        }
                        let can_sword =
                            sword_space >= 2 && self.coal.saturating_sub(booked.coal) >= 1;
                        let can_bow = bow_space >= 2
                            && self
                                .logs
                                .saturating_sub(booked.logs)
                                .saturating_sub(reserved_mats.logs)
                                > if !reserve_for_lodge { 0 } else { COST };
                        if can_sword && (!can_bow || self.swords <= self.bows) {
                            Some((i, SoldierKind::Swordsman))
                        } else if can_bow {
                            Some((i, SoldierKind::Archer))
                        } else {
                            None
                        }
                    })
                {
                    w.booked.push(Good::Iron);
                    booked.iron += 1;
                    match sk {
                        SoldierKind::Swordsman => {
                            w.booked.push(Good::Coal);
                            booked.coal += 1;
                            sword_space -= 2;
                        }
                        SoldierKind::Archer => {
                            w.booked.push(Good::Log);
                            booked.logs += 1;

                            bow_space -= 2;
                        }
                    }
                    self.sites[i].staff = Some(id);

                    w.job = WeaponFetch(i, sk)
                } else if slots > 0
                    && let Some((i, need)) = self.sites.iter().enumerate().find_map(|(i, s)| {
                        if s.kind != 23
                            || !s.is_built()
                            || s.busy()
                            || s.clock < 3.5
                            || haul_active.iter().any(|(_, t, _)| *t == Some(i))
                        {
                            return None;
                        }
                        if s.stock.swords + s.stock.bows == 0 {
                            let weapon = match self.recruit_mode {
                                RecruitMode::Swordsman if self.swords > 0 => Good::Sword,
                                RecruitMode::Archer if self.bows > 0 => Good::Bow,
                                RecruitMode::Mixed
                                    if self.bows > 0 && (prefer_bow || self.swords == 0) =>
                                {
                                    Good::Bow
                                }
                                RecruitMode::Mixed if self.swords > 0 => Good::Sword,
                                _ => return None,
                            };
                            return Some((i, Some(weapon)));
                        }
                        if s.stock.prepared_food() == 0 {
                            let meal = if self.bread > 0 {
                                Good::Bread
                            } else if self.meat > 0 {
                                Good::Meat
                            } else if self.fish > 0 {
                                Good::Fish
                            } else {
                                return None;
                            };
                            return Some((i, Some(meal)));
                        }
                        Some((i, None))
                    })
                {
                    if let Some(g) = need {
                        haul_active.push((None, Some(i), g));
                        w.job = HaulFetch(None, Some(i), g, 1);
                    } else {
                        slots -= 1;
                        self.sites[i].staff = Some(id);
                        w.job = Enlist(i);
                    }
                } else if let Some((from, to, good)) =
                    self.sites.iter().enumerate().find_map(|(oi, s)| {
                        if matches!(s.kind, MARKET | QUAY) {
                            let g = if s.kind == MARKET {
                                Good::Gold
                            } else {
                                Good::Iron
                            };
                            if s.stock.get(g) > 0 && !haul_active.contains(&(Some(oi), None, g)) {
                                return Some((Some(oi), None, g));
                            }
                        }
                        if s.is_built()
                            && !s.paused
                            && let Some((g, n)) = s.service_input()
                        {
                            let available = match g {
                                Good::Board => self.boards.saturating_sub(reserved_mats.boards),
                                Good::Fish => self.fish,
                                Good::Bread => self.bread,
                                Good::Grain => self.food.saturating_sub(booked.grain),
                                _ => 0,
                            };
                            if s.stock.get(g) < n
                                && available >= n
                                && !haul_active.contains(&(None, Some(oi), g))
                            {
                                return Some((None, Some(oi), g));
                            }
                        }
                        if s.paused && s.is_built() && s.staff.is_none() {
                            return Good::ALL
                                .into_iter()
                                .find(|&g| {
                                    s.stock.get(g) > 0
                                        && !haul_active.contains(&(Some(oi), None, g))
                                })
                                .map(|g| (Some(oi), None, g));
                        }
                        if s.kind != 14 || !s.is_built() {
                            return None;
                        }
                        // Pull surplus from outpost to central depot.
                        for g in [
                            Good::Coal,
                            Good::IronOre,
                            Good::GoldOre,
                            Good::Fish,
                            Good::Water,
                            Good::Log,
                            Good::Stone,
                            Good::Flour,
                            Good::Bread,
                            Good::Pig,
                            Good::Meat,
                            Good::Iron,
                            Good::Gold,
                        ] {
                            let out_n = s.stock.get(g);
                            if out_n >= 4 && !haul_active.contains(&(Some(oi), None, g)) {
                                return Some((Some(oi), None, g));
                            }
                        }
                        // Push operational food/supplies from central depot to outpost.
                        for g in [
                            Good::Bread,
                            Good::Fish,
                            Good::Meat,
                            Good::Grain,
                            Good::Log,
                            Good::Board,
                            Good::Stone,
                        ] {
                            let cen_n = match g {
                                Good::Bread => self.bread,
                                Good::Fish => self.fish,
                                Good::Meat => self.meat,
                                Good::Grain => self.food.saturating_sub(booked.grain),
                                Good::Log => self
                                    .logs
                                    .saturating_sub(booked.logs)
                                    .saturating_sub(reserved_mats.logs),
                                Good::Board => self.boards.saturating_sub(reserved_mats.boards),
                                Good::Stone => self.stone.saturating_sub(reserved_mats.stone),
                                _ => 0,
                            };
                            if s.store_only.is_none_or(|pick| pick == g)
                                && cen_n >= 4
                                && s.stock.get(g) < 2
                                && !haul_active.contains(&(None, Some(oi), g))
                            {
                                return Some((None, Some(oi), g));
                            }
                        }
                        None
                    })
                {
                    haul_active.push((from, to, good));

                    w.job = HaulFetch(
                        from,
                        to,
                        good,
                        to.and_then(|i| self.sites[i].service_input())
                            .map_or(LOAD, |(_, n)| n),
                    )
                }
                if w.porter() && w.pickup.is_none() {
                    self.pickup_streak = 0;
                }
                if w.job == Idle {
                    w.timer = -0.3;
                    continue;
                }
            }
            if let Some(p) = w.pickup {
                if w.pos != p.as_vec2() {
                    w.path = path_to(&self.terrain, w.pos, p);
                    continue;
                }
                if !matches!(w.job, Return)
                    && let Some(i) = w.freight_site.take()
                {
                    self.sites[i].porter = None;
                }
                if let Some(g) = w.job.output_good()
                    && matches!(
                        g,
                        Good::Water
                            | Good::Bread
                            | Good::Fish
                            | Good::Meat
                            | Good::Flour
                            | Good::Pig
                            | Good::IronOre
                            | Good::GoldOre
                            | Good::Coal
                    )
                    && let Some((i, _)) = self
                        .sites
                        .iter()
                        .enumerate()
                        .filter(|(i, s)| {
                            s.equipped
                                && !s.paused
                                && s.is_built()
                                && s.accepts(g)
                                && s.stock.get(g) <= 2
                                && !haul_active
                                    .iter()
                                    .any(|(_, to, good)| *to == Some(*i) && *good == g)
                        })
                        .min_by_key(|(_, s)| (!s.priority, s.stock.get(g), hex_dist2(s.pos, p)))
                {
                    let qty = match g {
                        Good::Bread => 3,
                        Good::Fish => 1,
                        _ => 2,
                    };
                    w.job = HaulDeliver(None, Some(i), g, qty);
                    haul_active.push((None, Some(i), g));
                    self.direct_runs += 1;
                }
                // Decide at physical pickup, never reserve the same input slot twice.
                if !demand
                    && let Some((kind, space)) = match w.job {
                        Return => Some((4, true)),
                        GrainDelivery(_) => Some((
                            10,
                            flour_space >= 2
                                && !self.valley.favor_pigs(&self.sites, self.water, pig_space),
                        )),
                        _ => None,
                    }
                    && space
                    && let Some((i, _)) = self
                        .sites
                        .iter_mut()
                        .enumerate()
                        .filter(|(_, s)| {
                            s.kind == kind
                                && s.equipped
                                && s.is_built()
                                && !s.busy()
                                && (kind != 4 || s.output + LOAD <= MILL_CAP)
                        })
                        .min_by_key(|(_, s)| (!s.priority, hex_dist2(s.pos, p)))
                {
                    if let Some(source) = w.freight_site.take() {
                        self.sites[source].porter = None;
                    }
                    self.sites[i].staff = Some(id);
                    w.job = if kind == 4 {
                        MillCarry(i)
                    } else {
                        self.grain_used += 1;
                        flour_space -= 2;
                        self.valley.grain_route += 1;
                        GrainMillCarry(i)
                    };
                    self.direct_runs += 1;
                }
                w.pickup = None;
                w.timer = 0.;
                continue;
            }
            let pile = crate::piles::pickup(&self.piles, w.job, &self.sites, w.pos);
            let target = match w.job {
                _ if pile.is_some() => pile.unwrap().1,

                Nursery(i, _) => self.sites[i].pos,
                Hunt(_, p)
                | Explore(_, p)
                | Farm(p)
                | Plant(_, p)
                | Quarry(_, p, _)
                | Patrol(_, p)
                | WaterDraw(_, p)
                | Fish(_, p)
                | Prospect(_, p, _) => p,
                Harvest(i)
                | Lodge(i, _)
                | MillCarry(i)
                | Collect(i)
                | Saw(i)
                | SmithCarry(i)
                | Forge(i)
                | BakeCarry(i)
                | Bake(i)
                | GrainMillCarry(i)
                | Grind(i)
                | PigCarry(i)
                | RaisePig(i)
                | ButcherCarry(i)
                | Butcher(i)
                | CharcoalCarry(i)
                | BurnCharcoal(i)
                | MineWork(i, ..)
                | SmeltCarry(i, _)
                | Smelt(i, _)
                | WeaponCarry(i, _)
                | ForgeWeapon(i, _)
                | Enlist(i)
                | Garrison(i) => self.sites[i].pos,
                WaterDeliver(_, d) | FishDeliver(_, d) | MineDeliver(_, _, d) => {
                    d.map_or(self.home, |i| self.sites[i].pos)
                }
                HaulFetch(from, ..) => from.map_or(self.home, |i| self.sites[i].pos),
                HaulDeliver(_, to, ..) => to.map_or(self.home, |i| self.sites[i].pos),
                Equip(i) if self.sites[i].kind == 6 => self.sites[i].pos,
                Cut(p) => p,
                Build(i) | Dig(i) | Hammer(i) => self.sites[i].pos,
                _ => self.home,
            };
            if w.pos != target.as_vec2() {
                w.path = path_to(&self.terrain, w.pos, target);
                continue;
            }
            if let Quarry(_, _, rock) = w.job {
                let d = (rock.as_vec2() - w.pos).normalize_or_zero();
                if d.length_squared() > 0. {
                    w.facing = d;
                }
            }

            w.timer += dt;
            if let Dig(i) | Hammer(i) = w.job {
                let s = &mut self.sites[i];
                s.work_done += dt;
                let need = s.durations[usize::from(matches!(w.job, Hammer(_)))];
                if s.work_done < need {
                    continue;
                }
                s.work_done = 0.;
            }
            if w.timer
                < match w.job {
                    Cut(_) if self.measured => 10.,
                    Quarry(..) | Saw(_) if self.measured => 12.,
                    Bake(_) if self.measured => 15.,
                    Forge(_) | ForgeWeapon(..) | Smelt(..) | RaisePig(_) if self.measured => 16.,
                    Fish(..) | Grind(_) | Butcher(_) | BurnCharcoal(_) | Farm(_)
                        if self.measured =>
                    {
                        9.
                    }
                    MineWork(_, _, favorite) if self.measured => {
                        if favorite {
                            8.
                        } else {
                            14.
                        }
                    }
                    WaterDraw(..) if self.measured => 5.,
                    Cut(_) => 1.4,
                    Explore(..) => 5.,
                    Hunt(..) => 4.,
                    Farm(_) => 2.,
                    Saw(_) => 4.,
                    Quarry(..) => 2.2,
                    Forge(_) => 4.5,
                    Bake(_) => 4.0,
                    WaterDraw(..) => 2.0,
                    Grind(_) => 3.0,
                    Fish(..) => 3.2,
                    RaisePig(_) => 4.0,
                    Butcher(_) => 3.5,
                    Prospect(..) => 1.8,
                    BurnCharcoal(_) => 3.5,
                    MineWork(_, _, true) => 2.0,
                    MineWork(_, _, false) => 4.0,
                    Smelt(_, OreKind::Iron) => 4.0,
                    Smelt(_, OreKind::Gold) => 4.5,
                    ForgeWeapon(..) => 4.0,
                    Patrol(..) => 2.6,
                    Collect(_) => 0.6,
                    Equip(_) => 0.5,
                    Plant(_, _) => 1.6,
                    Nursery(_, _) => 0.7,
                    Build(_) => 0.25,
                    Dig(_) | Hammer(_) => 0.,
                    _ => 0.1,
                }
            {
                continue;
            }
            w.timer = 0.;
            if let Some((index, _)) = pile {
                let stack = &mut self.piles[index];
                stack.count -= 1;
                if stack.count == 0 {
                    self.piles.remove(index);
                }
            }
            // The booking remains part of depot stock until physical pickup.
            if !w.booked.is_empty() {
                debug_assert_eq!(target, self.home);
                for g in w.booked.drain(..) {
                    *booked.get_mut(g) -= 1;
                    match g {
                        Good::Log => {
                            self.logs -= 1;
                            if !matches!(w.job, MillFetch(_)) {
                                self.logs_burned += 1;
                            }
                        }
                        Good::Grain => {
                            self.food -= 1;
                            self.grain_used += 1;
                        }
                        Good::Iron => self.iron -= 1,
                        Good::Coal => self.coal -= 1,
                        Good::Flour => self.flour -= 1,
                        Good::Water => self.water -= 1,
                        Good::Pig => self.pigs -= 1,
                        Good::IronOre => self.iron_ore -= 1,
                        Good::GoldOre => self.gold_ore -= 1,
                        _ => unreachable!(),
                    }
                }
            }
            if let Some((i, false)) = w.job.handoff() {
                for g in w.local_input.drain(..) {
                    *self.sites[i].stock.get_mut(g) -= 1;
                }
            }
            let previous = w.job;
            let next_job = match w.job {
                Farm(_) => Harvest(w.profession.workplace().expect("farmer has a field")),
                Explore(i, p) => {
                    self.sites[i].staff = None;
                    if !self.valley.markers.contains(&p) {
                        self.valley.markers.push(p);
                    }
                    Idle
                }
                Hunt(i, _) => {
                    self.sites[i].clock = 0.;
                    self.valley.hunts += 1;
                    self.meat_produced += 2;
                    MeatDeliver(i)
                }
                Harvest(i) => {
                    self.sites[i].harvests += 1;
                    GrainDelivery(i)
                }
                GrainDelivery(_) => {
                    self.food += 1;
                    Idle
                }
                Lodge(i, _) => {
                    self.sites[i].staff = None;
                    Idle
                }
                Equip(i) => {
                    let s = &mut self.sites[i];
                    w.profession = Profession::Specialist {
                        site: i,
                        kind: s.kind,
                    };
                    if let Some(tool) = Tool::for_kind(s.kind) {
                        self.rack[tool] -= 1;
                        if tool == Tool::Spear {
                            s.staff = None;
                            Garrison(i)
                        } else {
                            s.equipped = true;
                            Lodge(i, tool)
                        }
                    } else {
                        // The toolsmith's starting hammer is supplied with the workshop.
                        debug_assert_eq!(s.kind, 6);
                        s.equipped = true;
                        s.staff = None;
                        Idle
                    }
                }
                MillFetch(i) => MillCarry(i),
                MillCarry(i) => Saw(i),
                Saw(i) => {
                    let s = &mut self.sites[i];
                    s.output += LOAD;
                    s.staff = None;

                    Idle
                }
                Collect(i) => {
                    let s = &mut self.sites[i];
                    s.output -= LOAD;
                    s.porter = None;
                    Deliver(i)
                }
                Deliver(_) => {
                    self.boards += LOAD;
                    Idle
                }
                Nursery(i, p) => Plant(i, p),
                Plant(i, p) => {
                    self.plots.remove(&p);
                    self.saplings.insert(p, 0.);
                    self.sites[i].staff = None;
                    self.sites[i].clock = 0.;
                    Idle
                }
                Cut(p) => {
                    if !self.trees.remove(&p) {
                        self.sites[w.profession.workplace().unwrap()].staff = None;
                        w.job = Idle;
                        continue;
                    }
                    Return
                }
                Return => {
                    self.logs += 1;
                    Idle
                }
                PickKit(k, source) => {
                    if source.is_none() {
                        self.depot_kits[k as usize] -= 1;
                    }
                    w.profession = Profession::Crew(k);
                    Idle
                }
                Dig(i) => {
                    self.sites[i].construction = Some(Construction::Level);
                    Idle
                }
                Hammer(i) => {
                    self.sites[i].construction = None;
                    Idle
                }
                Fetch(i) => {
                    let rm = &mut self.sites[i].reserved_mats;
                    let mat = if rm.logs > 0 {
                        rm.logs -= 1;
                        reserved_mats.logs -= 1;
                        if pile.is_some() {
                            outside.logs -= 1;
                        } else {
                            self.logs -= 1;
                        }
                        Mat::Log
                    } else if rm.boards > 0 {
                        rm.boards -= 1;
                        reserved_mats.boards -= 1;
                        if pile.is_some() {
                            outside.boards -= 1;
                        } else {
                            self.boards -= 1;
                        }
                        Mat::Board
                    } else {
                        rm.stone -= 1;
                        reserved_mats.stone -= 1;
                        if pile.is_some() {
                            outside.stone -= 1;
                        } else {
                            self.stone -= 1;
                        }
                        Mat::Stone
                    };
                    w.carry_mat = Some(mat);
                    Build(i)
                }
                Build(i) => {
                    let s = &mut self.sites[i];
                    s.delivered += 1;
                    w.carry_mat = None;
                    if s.reserved_mats.total() > 0 {
                        Fetch(i)
                    } else {
                        s.builder = None;
                        Idle
                    }
                }
                Quarry(i, _, rock) => {
                    self.sites[i].staff = None;
                    if let Some(rem) = self.stone_nodes.get_mut(&rock) {
                        *rem -= 1;
                        if *rem == 0 {
                            self.stone_nodes.remove(&rock);
                            self.terrain.insert(rock, 0);
                        }
                    } else {
                        w.job = Idle;
                        continue;
                    }
                    StoneReturn
                }
                StoneReturn => {
                    self.stone += 1;
                    Idle
                }
                SmithFetch(i) => SmithCarry(i),
                SmithCarry(i) => Forge(i),
                Forge(i) => {
                    self.sites[i].staff = None;
                    self.tools_forged += 2;
                    let batch = forecast.batch(demand_tools, self.priority);
                    for t in batch {
                        forecast[t] += 1;
                    }
                    ToolDeliver(i, batch)
                }
                ToolDeliver(_, batch) => {
                    for t in batch {
                        self.rack[t] += 1;
                    }
                    Idle
                }
                BakeFetch(i) => BakeCarry(i),
                BakeCarry(i) => Bake(i),
                Bake(i) => {
                    self.sites[i].staff = None;
                    self.bread_baked += 3;
                    self.baked_gain += 3;
                    BreadDeliver(i)
                }
                BreadDeliver(_) => {
                    self.bread += 3;
                    Idle
                }
                WaterDraw(i, _) => {
                    self.sites[i].staff = None;
                    let d = self
                        .sites
                        .iter()
                        .enumerate()
                        .filter(|(_, s)| {
                            s.kind == 14 && s.is_built() && !s.paused && s.store_only.is_none()
                        })
                        .min_by_key(|(_, s)| hex_dist2(s.pos, self.sites[i].pos))
                        .filter(|(_, s)| {
                            hex_dist2(s.pos, self.sites[i].pos)
                                < hex_dist2(self.sites[i].pos, self.home)
                        })
                        .map(|(idx, _)| idx);
                    WaterDeliver(i, d)
                }
                WaterDeliver(_, d) => {
                    if let Some(oi) = d {
                        self.sites[oi].stock.water += 2;
                    } else {
                        self.water += 2;
                    }
                    Idle
                }
                GrainMillFetch(i) => GrainMillCarry(i),
                GrainMillCarry(i) => Grind(i),
                Grind(i) => {
                    self.sites[i].staff = None;
                    FlourDeliver(i)
                }
                FlourDeliver(_) => {
                    self.flour += 2;
                    Idle
                }
                Fish(i, _) => {
                    self.sites[i].staff = None;
                    self.fish_caught += 1;
                    let d = self
                        .sites
                        .iter()
                        .enumerate()
                        .filter(|(_, s)| {
                            s.kind == 14 && s.is_built() && !s.paused && s.store_only.is_none()
                        })
                        .min_by_key(|(_, s)| hex_dist2(s.pos, self.sites[i].pos))
                        .filter(|(_, s)| {
                            hex_dist2(s.pos, self.sites[i].pos)
                                < hex_dist2(self.sites[i].pos, self.home)
                        })
                        .map(|(idx, _)| idx);
                    FishDeliver(i, d)
                }
                FishDeliver(_, d) => {
                    if let Some(oi) = d {
                        self.sites[oi].stock.fish += 1;
                    } else {
                        self.fish += 1;
                    }
                    Idle
                }
                PigFetch(i) => PigCarry(i),
                PigCarry(i) => RaisePig(i),
                RaisePig(i) => {
                    self.sites[i].staff = None;
                    PigDeliver(i)
                }
                PigDeliver(_) => {
                    self.pigs += 2;
                    Idle
                }
                ButcherFetch(i) => ButcherCarry(i),
                ButcherCarry(i) => Butcher(i),
                Butcher(i) => {
                    self.sites[i].staff = None;
                    self.meat_produced += 2;
                    MeatDeliver(i)
                }
                MeatDeliver(_) => {
                    self.meat += 2;
                    Idle
                }
                HaulFetch(from, to, g, qty) => {
                    let avail = if let Some(fi) = from {
                        let source = &self.sites[fi];
                        if source.kind != 14 && source.staff.is_some() {
                            0
                        } else {
                            source.stock.get(g)
                        }
                    } else {
                        match g {
                            Good::Log => self.logs.saturating_sub(reserved_mats.logs),
                            Good::Board => self.boards.saturating_sub(reserved_mats.boards),
                            Good::Stone => self.stone.saturating_sub(reserved_mats.stone),
                            Good::Grain => self.food,
                            Good::Water => self.water,
                            Good::Flour => self.flour,
                            Good::Bread => self.bread,
                            Good::Fish => self.fish,
                            Good::Pig => self.pigs,
                            Good::Meat => self.meat,
                            Good::Coal => self.coal,
                            Good::IronOre => self.iron_ore,
                            Good::Iron => self.iron,
                            Good::GoldOre => self.gold_ore,
                            Good::Gold => self.gold,
                            Good::Sword => self.swords,
                            Good::Bow => self.bows,
                        }
                    }
                    .saturating_sub(if from.is_none() {
                        booked.get(g)
                    } else {
                        0
                    });
                    let take = qty.min(avail);
                    if take > 0 {
                        if let Some(fi) = from {
                            *self.sites[fi].stock.get_mut(g) -= take;
                        } else {
                            match g {
                                Good::Log => self.logs -= take,
                                Good::Board => self.boards -= take,
                                Good::Stone => self.stone -= take,
                                Good::Grain => self.food -= take,
                                Good::Water => self.water -= take,
                                Good::Flour => self.flour -= take,
                                Good::Bread => self.bread -= take,
                                Good::Fish => self.fish -= take,
                                Good::Pig => self.pigs -= take,
                                Good::Meat => self.meat -= take,
                                Good::Coal => self.coal -= take,
                                Good::IronOre => self.iron_ore -= take,
                                Good::Iron => self.iron -= take,
                                Good::GoldOre => self.gold_ore -= take,
                                Good::Gold => self.gold -= take,
                                Good::Sword => self.swords -= take,
                                Good::Bow => self.bows -= take,
                            }
                        }
                        HaulDeliver(from, to, g, take)
                    } else {
                        Idle
                    }
                }
                HaulDeliver(_, to, g, qty) => {
                    if let Some(ti) = to {
                        *self.sites[ti].stock.get_mut(g) += qty;
                    } else {
                        match g {
                            Good::Log => self.logs += qty,
                            Good::Board => self.boards += qty,
                            Good::Stone => self.stone += qty,
                            Good::Grain => self.food += qty,
                            Good::Water => self.water += qty,
                            Good::Flour => self.flour += qty,
                            Good::Bread => self.bread += qty,
                            Good::Fish => self.fish += qty,
                            Good::Pig => self.pigs += qty,
                            Good::Meat => self.meat += qty,
                            Good::Coal => self.coal += qty,
                            Good::IronOre => self.iron_ore += qty,
                            Good::Iron => self.iron += qty,
                            Good::GoldOre => self.gold_ore += qty,
                            Good::Gold => self.gold += qty,
                            Good::Sword => self.swords += qty,
                            Good::Bow => self.bows += qty,
                        }
                    }
                    Idle
                }
                Prospect(i, _, mtn) => {
                    self.sites[i].staff = None;
                    for d in std::iter::once(IVec2::ZERO).chain(HEX_DIRS) {
                        if let Some(dep) = self.deposits.get_mut(&(mtn + d)) {
                            dep.prospected = true;
                        }
                    }
                    Idle
                }
                CharcoalFetch(i) => CharcoalCarry(i),
                CharcoalCarry(i) => BurnCharcoal(i),
                BurnCharcoal(i) => {
                    self.sites[i].staff = None;
                    self.coal_mined += 2;
                    CoalDeliver(i)
                }
                CoalDeliver(_) => {
                    self.coal += 2;
                    Idle
                }
                MineWork(i, ore, _) => {
                    self.sites[i].staff = None;
                    if let Some(mtn) = deposit_near(&self.deposits, self.sites[i].pos, ore)
                        && let Some(dep) = self.deposits.get_mut(&mtn)
                    {
                        dep.amount = dep.amount.saturating_sub(2);
                    } else {
                        w.job = Idle;
                        continue;
                    }
                    if ore == OreKind::Coal {
                        self.coal_mined += 2;
                    }
                    let d = self
                        .sites
                        .iter()
                        .enumerate()
                        .filter(|(_, s)| {
                            s.kind == 14 && s.is_built() && !s.paused && s.store_only.is_none()
                        })
                        .min_by_key(|(_, s)| hex_dist2(s.pos, self.sites[i].pos))
                        .filter(|(_, s)| {
                            hex_dist2(s.pos, self.sites[i].pos)
                                < hex_dist2(self.sites[i].pos, self.home)
                        })
                        .map(|(idx, _)| idx);
                    MineDeliver(i, ore, d)
                }
                MineDeliver(_, ore, d) => {
                    let g = match ore {
                        OreKind::Coal => Good::Coal,
                        OreKind::Iron => Good::IronOre,
                        OreKind::Gold => Good::GoldOre,
                    };
                    if let Some(oi) = d {
                        *self.sites[oi].stock.get_mut(g) += 2;
                    } else {
                        match ore {
                            OreKind::Coal => self.coal += 2,
                            OreKind::Iron => self.iron_ore += 2,
                            OreKind::Gold => self.gold_ore += 2,
                        }
                    }
                    Idle
                }
                SmeltFetch(i, ore) => SmeltCarry(i, ore),
                SmeltCarry(i, ore) => Smelt(i, ore),
                Smelt(i, ore) => {
                    self.sites[i].staff = None;
                    match ore {
                        OreKind::Iron => self.iron_smelted += 2,
                        OreKind::Gold => self.gold_smelted += 2,
                        OreKind::Coal => (),
                    }
                    BarDeliver(i, ore)
                }
                BarDeliver(_, ore) => {
                    match ore {
                        OreKind::Iron => self.iron += 2,
                        OreKind::Gold => self.gold += 2,
                        OreKind::Coal => (),
                    }
                    Idle
                }
                WeaponFetch(i, sk) => WeaponCarry(i, sk),
                WeaponCarry(i, sk) => ForgeWeapon(i, sk),
                ForgeWeapon(i, sk) => {
                    self.sites[i].staff = None;
                    match sk {
                        SoldierKind::Swordsman => self.swords_forged += 2,
                        SoldierKind::Archer => self.bows_forged += 2,
                    }
                    WeaponDeliver(i, sk)
                }
                WeaponDeliver(_, sk) => {
                    match sk {
                        SoldierKind::Swordsman => self.swords += 2,
                        SoldierKind::Archer => self.bows += 2,
                    }
                    Idle
                }
                Enlist(i) => {
                    let s = &mut self.sites[i];
                    s.staff = None;
                    if !s.paused {
                        let sk = if s.stock.swords > 0 {
                            s.stock.swords -= 1;
                            SoldierKind::Swordsman
                        } else {
                            s.stock.bows -= 1;
                            SoldierKind::Archer
                        };
                        if s.stock.bread > 0 {
                            s.stock.bread -= 1;
                        } else if s.stock.meat > 0 {
                            s.stock.meat -= 1;
                        } else {
                            s.stock.fish -= 1;
                        }
                        self.valley.service_food += 1;
                        self.valley.recruits += 1;
                        s.clock = 0.;
                        enlisted.push((id, sk, w.pos));
                    }
                    Idle
                }
                Garrison(i) => {
                    self.sites[i].garrison += 1;
                    let tp = self.sites[i].pos;
                    let next = HEX_DIRS
                        .into_iter()
                        .map(|d| tp + d * 2)
                        .find(|p| self.terrain.get(p) == Some(&0))
                        .unwrap_or(tp);
                    Patrol(i, next)
                }
                Patrol(i, cur) => {
                    let tp = self.sites[i].pos;
                    let ring = [
                        tp + ivec2(2, 0),
                        tp + ivec2(0, 2),
                        tp + ivec2(-2, 2),
                        tp + ivec2(-2, 0),
                        tp + ivec2(0, -2),
                        tp + ivec2(2, -2),
                    ];
                    let start_idx = ring.iter().position(|&p| p == cur).unwrap_or(0);
                    let next = (1..=6)
                        .map(|off| ring[(start_idx + off) % 6])
                        .find(|p| self.terrain.get(p) == Some(&0))
                        .unwrap_or(tp);
                    Patrol(i, next)
                }
                Idle => Idle,
            };
            if let Some(i) = w.freight_site.take() {
                self.sites[i].porter = None;
            }
            let next = if matches!(previous, Cut(_)) {
                Some((w.profession.workplace().expect("logger has a lodge"), true))
            } else {
                previous.handoff()
            };
            if let Some((i, output)) = next {
                self.sites[i].queue(next_job, output.then_some(target));
                w.job = Idle;
            } else {
                w.job = next_job;
            }
        }
        for (recruit, sk, pos) in enlisted.into_iter().rev() {
            self.workers.swap_remove(recruit);
            let moved = self.workers.len();
            for s in &mut self.sites {
                for slot in [&mut s.staff, &mut s.porter, &mut s.builder] {
                    if *slot == Some(moved) {
                        *slot = Some(recruit);
                    }
                }
            }
            self.spawn_soldier(PLAYER, sk, pos);
        }
        if !self.shared {
            self.step_combat(dt);
        }
    }

    pub(crate) fn step_combat(&mut self, dt: f32) {
        if dt <= 0. {
            return;
        }
        for ar in &mut self.arrows {
            ar.t += dt * 3.5;
        }
        self.arrows.retain(|ar| ar.t < 1.0);

        // 1. AI Enemy Faction training & periodic raids.
        if self.enemy.alive {
            self.advance_rival(dt);
        }
        if self.enemy.alive && self.enemy.raids_enabled {
            self.enemy.raid_timer -= dt;
            if self.enemy.raid_timer <= 20. && self.enemy.raid_timer > 0. {
                self.enemy.raid_warn = self.enemy.raid_timer;
            } else {
                self.enemy.raid_warn = 0.;
            }
            if self.enemy.raid_timer <= 0. {
                self.enemy.raid_wave += 1;
                self.enemy.raid_timer = 180.;
                self.enemy.raid_warn = 0.;
                let raid_goal = self
                    .sites
                    .iter()
                    .filter(|s| s.kind == 8 && s.is_built())
                    .min_by_key(|s| hex_dist2(s.pos, self.enemy.base_pos))
                    .map_or(Vec2::ZERO, |s| s.pos.as_vec2());
                let mut sent = 0usize;
                let wave_size = (2 + self.enemy.raid_wave as usize).min(7);
                for s in &mut self.soldiers {
                    if s.faction == ENEMY && s.order.is_none() && sent < wave_size {
                        s.order = Some(raid_goal);
                        sent += 1;
                    }
                }
            }
        } else {
            self.enemy.raid_warn = 0.;
        }

        // 2. Watchtower defensive arrow fire against nearby enemy soldiers.
        if self.tower_cd.len() < self.sites.len() {
            self.tower_cd.resize(self.sites.len(), 0.);
        }
        for (i, s) in self.sites.iter().enumerate() {
            self.tower_cd[i] = (self.tower_cd[i] - dt).max(0.);
            if s.kind == 8 && s.is_built() && s.garrison > 0 && self.tower_cd[i] <= 0. {
                let tp = s.pos.as_vec2();
                if let Some(target) = self
                    .soldiers
                    .iter_mut()
                    .filter(|u| {
                        u.faction == ENEMY && u.hp > 0. && hex_world(u.pos - tp).length() <= 6.5
                    })
                    .min_by(|a, b| {
                        hex_world(a.pos - tp)
                            .length_squared()
                            .total_cmp(&hex_world(b.pos - tp).length_squared())
                    })
                {
                    target.hp -= 12. * s.garrison as f32;
                    self.arrows.push(Arrow {
                        from: tp + vec2(0., -0.6),
                        to: target.pos,
                        t: 0.,
                        faction: PLAYER,
                    });
                    self.tower_cd[i] = 1.4;
                }
            }
        }

        // 3. Soldier combat & movement.
        let player_mult = gold_damage_mult(self.total_good(Good::Gold))
            * if self.valley.blessings > 0. { 1.15 } else { 1. };
        let enemy_mult = gold_damage_mult(self.enemy.gold);
        let snap: Vec<(UnitId, FactionId, Vec2, f32)> = self
            .soldiers
            .iter()
            .map(|u| (u.id, u.faction, u.pos, u.hp))
            .collect();
        let mut dmg_to_unit: Vec<(UnitId, f32)> = Vec::new();
        let mut new_arrows: Vec<Arrow> = Vec::new();
        let mut tower_dmg: Vec<(usize, f32)> = Vec::new();
        let mut base_dmg = 0f32;

        for u in &mut self.soldiers {
            u.atk_cd = (u.atk_cd - dt).max(0.);
            u.moving = false;
            if u.hp <= 0. {
                continue;
            }
            let mult = if self.shared {
                u.skill()
            } else if u.faction == PLAYER {
                player_mult * u.skill()
            } else {
                enemy_mult
            };
            let mut enemy_unit = u.target_unit.and_then(|tid| {
                snap.iter()
                    .find(|(id, f, _, hp)| *id == tid && *f != u.faction && *hp > 0.)
                    .copied()
            });
            if enemy_unit.is_none() {
                u.target_unit = None;
                enemy_unit = snap
                    .iter()
                    .filter(|(_, f, pos, hp)| {
                        *f != u.faction && *hp > 0. && hex_world(*pos - u.pos).length() <= 7.5
                    })
                    .min_by(|a, b| {
                        hex_world(a.2 - u.pos)
                            .length_squared()
                            .total_cmp(&hex_world(b.2 - u.pos).length_squared())
                    })
                    .copied();
            }

            if let Some((tid, _, tpos, _)) = enemy_unit {
                let d = tpos - u.pos;
                let dist = hex_world(d).length();
                if dist > 0.01 {
                    u.facing = d / dist;
                }
                if dist <= u.kind.range() {
                    if u.atk_cd <= 0. {
                        u.strikes = u.strikes.saturating_add(1);
                        dmg_to_unit.push((tid, u.kind.base_damage() * mult));
                        if u.kind == SoldierKind::Archer {
                            new_arrows.push(Arrow {
                                from: u.pos,
                                to: tpos,
                                t: 0.,
                                faction: u.faction,
                            });
                        }
                        u.atk_cd = u.kind.cooldown();
                    }
                    continue;
                }
                let step = u.kind.speed() * dt;
                let next = u.pos + u.facing * step.min(dist);
                if self.terrain.get(&crate::sim::hex_round(next)) == Some(&0) {
                    u.pos = next;
                    u.stride += step * 5.2;
                    u.moving = true;
                }
                continue;
            }

            if u.faction == PLAYER {
                if let Some((ti, tpos)) = self
                    .enemy
                    .towers
                    .iter()
                    .enumerate()
                    .find(|(_, t)| {
                        t.owner == ENEMY
                            && hex_world(t.pos.as_vec2() - u.pos).length() <= u.kind.range() + 0.8
                    })
                    .map(|(i, t)| (i, t.pos.as_vec2()))
                {
                    let d = tpos - u.pos;
                    let dist = hex_world(d).length();
                    if dist > 0.01 {
                        u.facing = d / dist;
                    }
                    if u.atk_cd <= 0. {
                        tower_dmg.push((ti, u.kind.base_damage() * mult));
                        if u.kind == SoldierKind::Archer {
                            new_arrows.push(Arrow {
                                from: u.pos,
                                to: tpos,
                                t: 0.,
                                faction: PLAYER,
                            });
                        }
                        u.atk_cd = u.kind.cooldown();
                    }
                    continue;
                }
                if self.enemy.alive
                    && hex_world(self.enemy.base_pos.as_vec2() - u.pos).length()
                        <= u.kind.range() + 1.0
                {
                    let tpos = self.enemy.base_pos.as_vec2();
                    let d = tpos - u.pos;
                    let dist = hex_world(d).length();
                    if dist > 0.01 {
                        u.facing = d / dist;
                    }
                    if u.atk_cd <= 0. {
                        base_dmg += u.kind.base_damage() * mult;
                        if u.kind == SoldierKind::Archer {
                            new_arrows.push(Arrow {
                                from: u.pos,
                                to: tpos,
                                t: 0.,
                                faction: PLAYER,
                            });
                        }
                        u.atk_cd = u.kind.cooldown();
                    }
                    continue;
                }
            }

            if let Some(goal) = u.order {
                let d = goal - u.pos;
                let dist = hex_world(d).length();
                if dist <= 0.35 {
                    u.order = None;
                } else {
                    let step = u.kind.speed() * dt;
                    let dir = d / dist;
                    let direct = u.pos + dir * step.min(dist);
                    if self.terrain.get(&crate::sim::hex_round(direct)) == Some(&0) {
                        u.pos = direct;
                        u.facing = dir;
                        u.stride += step * 5.2;
                        u.moving = true;
                    } else if let Some(path) = route(
                        &self.terrain,
                        crate::sim::hex_round(u.pos),
                        crate::sim::hex_round(goal),
                    ) && let Some(&wp) = path.last()
                    {
                        let wd = wp.as_vec2() - u.pos;
                        let wlen = hex_world(wd).length();
                        if wlen > 0.01 {
                            u.facing = wd / wlen;
                            u.pos += u.facing * step.min(wlen);
                            u.stride += step * 5.2;
                            u.moving = true;
                        }
                    } else {
                        u.order = None;
                    }
                }
            }
        }

        for (tid, dmg) in dmg_to_unit {
            if let Some(u) = self.soldiers.iter_mut().find(|u| u.id == tid) {
                u.hp -= dmg;
            }
        }
        self.soldiers.retain(|u| u.hp > 0.);
        self.arrows.extend(new_arrows);
        for (ti, dmg) in tower_dmg {
            let t = &mut self.enemy.towers[ti];
            if t.owner == ENEMY {
                t.hp -= dmg;
                if t.hp <= 0. {
                    t.owner = PLAYER;
                    t.hp = t.max_hp * 0.6;
                }
            }
        }
        if base_dmg > 0. && self.enemy.alive {
            self.enemy.base_hp -= base_dmg;
            if self.enemy.base_hp <= 0. {
                self.enemy.base_hp = 0.;
                self.enemy.alive = false;
            }
        }
    }
}
#[cfg(test)]
mod tests {
    #[test]
    fn harvest_and_build() {
        let mut w = World::new();
        w.logs = 4;
        w.place(ivec2(3, 0), 2);
        let count = w.trees.len();
        for _ in 0..900 {
            w.tick(0.05)
        }
        assert_eq!(w.sites[0].delivered, 4);
        assert!(count > w.trees.len());
    }
    use super::*;
    #[test]
    fn detour() {
        let mut w = World::new();
        w.terrain.insert(ivec2(1, 0), 1);
        w.terrain.insert(ivec2(1, 1), 7);
        let path = route(&w.terrain, IVec2::ZERO, ivec2(2, 0)).unwrap();
        assert_eq!(path.len(), 3);
        assert!(path.contains(&ivec2(1, -1)));
        assert!(path.iter().all(|p| w.terrain[p] == 0));
    }
    #[test]
    fn delivery_after_command() {
        let mut w = World::new();
        w.workers.truncate(1);
        w.trees.clear();
        w.logs = 4;
        w.place(ivec2(3, 0), 1);
        w.place(ivec2(3, 0), 1);
        for _ in 0..200 {
            w.tick(0.05);
            if w.workers[0].job == Job::Build(0) {
                break;
            }
        }
        assert_eq!(w.workers[0].job, Job::Build(0));
        w.command(0, ivec2(-3, 1));
        let mut arrived = false;
        for _ in 0..600 {
            w.tick(0.05);
            arrived |= w.workers[0].pos == vec2(-3., 1.)
        }
        assert!(arrived);
        assert_eq!(w.sites.len(), 1);
        assert_eq!(w.sites[0].delivered, 4);
        assert_eq!(w.logs, 0);
    }
    #[test]
    fn industry() {
        let mut w = World::new();
        w.trees.clear();
        w.workers.clear();
        w.place(ivec2(3, 0), 4);
        w.place(ivec2(-3, 0), 3);
        for s in &mut w.sites {
            s.delivered = COST;
            s.reserved_mats = MatCost::default();
        }
        w.logs = 1;
        w.place(ivec2(0, 3), 1);
        for _ in 0..130 {
            w.tick(0.05)
        }
        assert_eq!(w.logs, 1);
        assert!(w.trees.is_empty() && w.saplings.is_empty());
        w.sites.pop();
        w.sites.pop();
        w.tick(0.05);
        assert_eq!((w.logs, w.boards), (1, 0));
        w.workers.push(Worker::new(Vec2::ZERO));
        w.workers.push(Worker::new(Vec2::ZERO));
        for _ in 0..360 {
            w.tick(0.05)
        }
        assert_eq!((w.logs, w.boards), (0, 2));
    }
}

#[test]
fn forest_cycle() {
    let mut w = World::new();
    w.trees.clear();
    w.logs = 4;
    w.place(ivec2(3, 0), 3);
    for _ in 0..800 {
        w.tick(0.05);
        if !w.saplings.is_empty() {
            break;
        }
    }
    let p = *w.saplings.keys().next().unwrap();
    assert_eq!(
        w.workers
            .iter()
            .find(|a| matches!(a.profession, Profession::Specialist { kind: 3, .. }))
            .unwrap()
            .pos,
        p.as_vec2()
    );
    assert_eq!(w.logs, 0);
    for _ in 0..470 {
        w.tick(0.05)
    }
    assert!(w.trees.is_empty());
    assert_eq!(w.logs, 0);
    for _ in 0..500 {
        w.tick(0.05)
    }
    assert_eq!(w.logs, 0);
    assert!(w.trees.contains(&p));
}
#[test]
fn logging_capacity() {
    let mut w = World::new();
    let count = |w: &World| {
        w.workers
            .iter()
            .filter(|a| matches!(a.job, Job::Cut(_)))
            .count()
    };
    w.tick(0.05);
    assert_eq!(count(&w), 0);
    w.logs = 4;
    w.place(ivec2(3, 0), 2);
    for _ in 0..1200 {
        w.tick(0.05);
        assert!(count(&w) <= if w.sites[0].delivered == COST { 1 } else { 0 });
    }
    assert!(!w.trees.is_empty() && w.logs > 0);
}

#[test]
fn steps_follow_distance() {
    let mut w = World::new();
    w.command(0, ivec2(-1, 2));
    for _ in 0..4 {
        w.tick(0.05)
    }
    let a = &w.workers[0];
    assert!(a.moving);
    assert!((a.stride - 0.27 * std::f32::consts::TAU / 1.35).abs() < 0.001);
    for _ in 0..10 {
        w.tick(0.05)
    }
    assert!(!w.workers[0].moving);
}
#[test]
fn mill_delivery() {
    let mut w = World::village();
    w.place(ivec2(-3, -3), 4);
    let mut sawyer = None;
    let mut porter = None;
    for _ in 0..1800 {
        w.tick(0.05);
        for (i, a) in w.workers.iter().enumerate() {
            match a.job {
                Job::Saw(2) if sawyer.is_none() => sawyer = Some(i),
                Job::Collect(2) => {
                    assert!(w.sites[2].output >= LOAD);
                    porter = Some(i)
                }
                Job::Deliver(2) => assert_eq!(porter, Some(i)),
                _ => (),
            }
        }
        if w.boards > 0 {
            break;
        }
    }
    assert!(sawyer.is_some() && porter.is_some());
    assert_ne!(sawyer, porter);
    assert_eq!(w.boards, LOAD);
}
#[test]
fn mill_stops_and_resumes() {
    let mut w = World::village();
    w.hauling = false;
    w.place(ivec2(-3, -3), 4);
    for _ in 0..3000 {
        w.tick(0.05)
    }
    assert_eq!(w.sites[2].output, MILL_CAP);
    assert_eq!(w.boards, 0);
    let left = w.logs;
    for _ in 0..500 {
        w.tick(0.05)
    }
    assert_eq!(left, w.logs);
    assert!(w.sites[2].staff.is_none());
    w.hauling = true;
    for _ in 0..600 {
        w.tick(0.05);
        assert!(w.sites[2].output <= MILL_CAP)
    }
    assert!(w.boards >= LOAD && w.logs < left);
}
#[test]
fn last_space_reserved_once() {
    let mut w = World::village();
    for p in [ivec2(-3, -3), ivec2(3, 1)] {
        w.place(p, 4);
        let s = w.sites.last_mut().unwrap();
        s.delivered = COST;
        s.reserved_mats = MatCost::default();
        s.output = MILL_CAP;
    }
    w.boards = w.wood_cap() - LOAD;
    for _ in 0..1000 {
        w.tick(0.05);
        assert!(w.assigned_boards() <= w.wood_cap());
    }
    assert_eq!(w.boards, w.wood_cap());
    assert!(w.sites[2..].iter().all(|s| s.output == MILL_CAP));
    w.expand();
    for _ in 0..500 {
        w.tick(0.05)
    }
    assert!(w.boards > 64 - UPGRADE_COST);
}

#[test]
fn cargo_preserved_across_command() {
    let mut w = World::village();
    w.food = 10;
    w.place(ivec2(4, 0), 3); // Forestry site to build (costs 4 logs).
    let initial_food = w.food_balance().total();

    // Advance until a worker picks up the build job (Role::State, Job::Build(2)).
    let mut builder = None;
    for _ in 0..400 {
        w.tick(0.05);
        if let Some(i) = w.workers.iter().position(|a| a.job == Job::Build(2)) {
            builder = Some(i);
            break;
        }
    }
    let b = builder.expect("builder started carrying logs");

    w.command(b, ivec2(0, 3));

    for _ in 0..1600 {
        w.tick(0.05);
        let bal = w.food_balance();
        assert_eq!(initial_food + bal.harvested, bal.total());
        if w.sites[2].delivered == COST {
            break;
        }
    }
    assert_eq!(w.sites[2].delivered, COST);
}

#[test]
fn distant_worker_multi_cycle_and_auto_resume() {
    let mut w = World::village();
    w.territory_rules = false;
    w.enemy.raids_enabled = false;
    // Place a lumber lodge far across the river (~29s round-trip to depot).
    let far = w
        .terrain
        .keys()
        .filter(|&&p| {
            w.can_place(p, 2)
                && (p.x as f32 + 0.5 * p.y as f32) > 14.
                && (360..=625).contains(&hex_dist2(p, IVec2::ZERO))
        })
        .min_by_key(|p| (hex_dist2(**p, IVec2::ZERO), p.x, p.y))
        .copied()
        .unwrap();
    // Keep only the single distant logger so no farmhouses refill the empty depot in phase 1.
    w.sites.clear();
    w.workers.truncate(1);
    w.place(far, 2);
    let lodge = w.sites.len() - 1;
    w.sites[lodge].delivered = COST;
    w.sites[lodge].reserved_mats = MatCost::default();

    // Assign worker 0 directly to this distant lodge and wait until cutting.
    let logger = 0;
    w.sites[lodge].staff = Some(logger);
    w.workers[logger] = Worker::new(far.as_vec2());
    w.workers[logger].profession = Profession::Specialist {
        site: lodge,
        kind: 2,
    };
    w.sites[lodge].equipped = true;
    w.workers.push(Worker::new(Vec2::ZERO));
    w.workers[logger].job = Job::Lodge(lodge, Tool::Axe);

    w.food = 0;
    let trees_before = w.trees.len();
    for _ in 0..4400 {
        w.tick(0.05);
    }
    assert_eq!(w.food, 0);
    assert!(
        trees_before - w.trees.len() >= 3,
        "distant logger should cut multiple trees automatically after restock"
    );
}

#[test]
fn logs_deducted_on_physical_pickup_not_on_place() {
    let mut w = World::new();
    w.workers.truncate(1);
    w.trees.clear();
    w.logs = 8;
    w.place(ivec2(3, 0), 1);
    assert_eq!(w.logs, 8, "placing a site must not deduct logs immediately");
    assert_eq!(w.sites[0].reserved_mats.total(), 0);
    assert_eq!(w.sites[0].builder, None);

    let mut pickups = 0;
    for step in 1..=800 {
        let prev_logs = w.logs;
        let prev_job = w.workers[0].job;
        w.tick(0.05);
        let carried = u32::from(matches!(w.workers[0].job, Job::Build(_)));
        assert_eq!(
            w.logs + w.sites[0].delivered + carried,
            8,
            "timber conservation violated at tick {step}"
        );
        if w.logs < prev_logs {
            assert_eq!(
                prev_logs - w.logs,
                1,
                "logs must decrease by exactly 1 per physical pickup"
            );
            assert_eq!(prev_job, Job::Fetch(0));
            assert_eq!(w.workers[0].job, Job::Build(0));
            assert_eq!(w.workers[0].pos, Vec2::ZERO);
            pickups += 1;
        }
        if w.sites[0].delivered == COST {
            break;
        }
    }
    assert_eq!(pickups, COST);
    assert_eq!(w.logs, 4);
    assert_eq!(w.sites[0].delivered, COST);
    assert_eq!(w.sites[0].reserved_mats.total(), 0);
    assert_eq!(w.sites[0].builder, None);
}

#[test]
fn quarry_mines_stone_and_depletes_rock() {
    let mut w = World::new();
    w.trees.clear();
    w.stone_nodes.clear();
    for v in w.terrain.values_mut() {
        if *v == 7 {
            *v = 0;
        }
    }
    let rock = ivec2(5, 0);
    w.terrain.insert(rock, 7);
    w.stone_nodes.insert(rock, STONE_PER_ROCK);
    w.logs = 4;
    w.rack = Rack::default();
    w.rack[Tool::Pick] = 2;
    w.place(ivec2(3, 0), 5);
    let initial_stone = STONE_PER_ROCK;
    for step in 1..=3000 {
        w.tick(0.05);
        let in_rocks: u32 = w.stone_nodes.values().sum();
        let carried = w.jobs().filter(|a| matches!(a, Job::StoneReturn)).count() as u32;
        assert_eq!(
            w.stone + in_rocks + carried,
            initial_stone,
            "stone conservation violated at tick {step}"
        );
        if w.stone == STONE_PER_ROCK {
            break;
        }
    }
    assert_eq!(w.stone, STONE_PER_ROCK);
    assert!(!w.stone_nodes.contains_key(&rock));
    assert_eq!(w.terrain[&rock], 0, "depleted rock must become walkable");
    assert!(w.sites[0].equipped);
    assert_eq!(w.rack[Tool::Pick], 1);
}

#[test]
fn toolsmith_forges_tools_and_equips_workplaces() {
    let mut w = World::new();
    w.workers.extend((0..1).map(|_| Worker::new(Vec2::ZERO)));
    w.trees.clear();
    w.stone_nodes.clear();
    for v in w.terrain.values_mut() {
        if *v == 7 {
            *v = 0;
        }
    }
    let rock = ivec2(6, 0);
    w.terrain.insert(rock, 7);
    w.stone_nodes.insert(rock, STONE_PER_ROCK);

    // Start with 0 tools so quarry cannot operate until toolsmith forges tools from iron + coal.
    w.rack = Rack::default();
    w.logs = 10;
    w.boards = 4;
    w.stone = 4;
    w.iron = 4;
    w.coal = 4;
    w.place(ivec2(3, 0), 5); // Quarry (4 logs)
    // Mark quarry built first to verify it stays unequipped with 0 tools.
    w.sites[0].delivered = w.sites[0].cost().total();
    for _ in 0..200 {
        w.tick(0.05);
    }
    assert!(
        !w.sites[0].equipped,
        "quarry must wait when 0 tools are available"
    );
    assert_eq!(w.stone, 4);

    // Now build Toolsmith (2 logs + 2 boards + 2 stone); toolsmith starts equipped.
    w.place(ivec2(-3, 0), 6);
    let initial_tools = w.rack.total() + w.equipped_tools();
    for step in 1..=3000 {
        w.tick(0.05);
        assert_eq!(
            w.rack.total() + w.equipped_tools(),
            initial_tools + w.tools_forged,
            "tool conservation violated at tick {step}"
        );
        if w.tools_forged >= 2 && w.sites[0].equipped && w.stone > 2 {
            break;
        }
    }
    assert!(w.tools_forged >= 2, "toolsmith must forge tools");
    assert!(
        w.iron < 4 && w.coal < 4,
        "toolsmith must consume iron + coal"
    );
    assert!(
        w.sites[0].equipped,
        "quarry must get equipped once tools are forged"
    );
}

#[test]
fn bakery_multiplies_food_with_exact_conservation() {
    let mut w = World::new();
    w.trees.clear();
    w.logs = 8;
    w.boards = 4;
    w.stone = 4;
    w.flour = 4;
    w.water = 4;
    w.place(ivec2(3, 0), 7); // Bakery (2 logs + 2 boards + 2 stone): 1 flour + 1 water -> 3 bread
    let initial_food = w.food_balance().total();
    for step in 1..=3000 {
        w.tick(0.05);
        let bal = w.food_balance();
        assert_eq!(
            initial_food + bal.produced(),
            bal.total(),
            "food conservation violated at tick {step}"
        );
        assert!(
            w.total_edible_food() + bal.in_transit <= w.food_cap(),
            "tick {step}"
        );
        if w.bread_baked >= 6 && w.bread >= 3 {
            break;
        }
    }
    assert!(w.bread_baked >= 6, "bakery must bake bread loaves");
    assert_eq!(w.baked_gain, w.bread_baked);
    assert!(w.bread >= 3);
}

#[test]
fn full_three_food_chains_and_conservation() {
    let mut w = World::village();
    w.workers.extend((0..4).map(|_| Worker::new(Vec2::ZERO)));
    w.logs = 40;
    w.boards = 24;
    w.stone = 20;
    w.food = 12;

    // Place all 6 Stage-1 food buildings: Waterworks (9), Grain Mill (10), Bakery (7),
    // Fisherman (11), Pig Farm (12), Butcher (13).
    for kind in [9, 11, 10, 7, 12, 13] {
        let p = w
            .terrain
            .keys()
            .filter(|&&p| w.can_place(p, kind))
            .min_by_key(|p| (hex_dist2(**p, IVec2::ZERO), p.x, p.y))
            .copied()
            .unwrap_or_else(|| panic!("no valid placement for building kind {kind}"));
        w.place(p, kind);
        let s = w.sites.last_mut().unwrap();
        s.delivered = s.cost().total();
    }

    let initial_food = w.food_balance().total();
    for step in 1..=6000 {
        w.tick(0.05);
        let bal = w.food_balance();
        assert_eq!(
            initial_food + bal.produced(),
            bal.total(),
            "food conservation violated at tick {step}"
        );
        assert!(
            w.total_edible_food() + bal.in_transit <= w.food_cap(),
            "tick {step}"
        );
        if w.bread_baked >= 3 && w.fish_caught >= 2 && w.meat_produced >= 2 {
            break;
        }
    }
    assert!(
        w.bread_baked >= 3,
        "bread chain must bake bread (water={}, flour={}, bread={})",
        w.water,
        w.flour,
        w.bread
    );
    assert!(w.fish_caught >= 2, "fisherman must catch fish");
    assert!(
        w.meat_produced >= 2,
        "pig farm + butcher chain must produce meat (pigs={}, meat={})",
        w.pigs,
        w.meat
    );
}

#[test]
fn outpost_storage_local_stock_and_porter_balancing() {
    let mut w = World::new();
    w.workers.truncate(3);
    w.trees.clear();
    w.bread = 10;
    w.logs = 10;

    // Place an Outpost Storage (14) and mark it built.
    let outpost_pos = w
        .terrain
        .keys()
        .filter(|&&p| w.can_place(p, 14) && (36..=100).contains(&hex_dist2(p, IVec2::ZERO)))
        .min_by_key(|p| (hex_dist2(**p, IVec2::ZERO), p.x, p.y))
        .copied()
        .unwrap();
    w.place(outpost_pos, 14);
    let oi = w.sites.len() - 1;
    w.sites[oi].delivered = w.sites[oi].cost().total();
    // Seed surplus fish in the outpost so porters also haul back to central depot.
    w.sites[oi].stock.fish = 6;

    let initial_food = w.food_balance().total();
    let base_cap = 64 + 32;
    assert_eq!(w.wood_cap(), base_cap);

    for step in 1..=2400 {
        w.tick(0.05);
        let bal = w.food_balance();
        assert_eq!(
            initial_food + bal.produced(),
            bal.total(),
            "food conservation violated during outpost hauling at tick {step}"
        );
        if w.fish >= 2 && w.sites[oi].stock.bread >= 2 {
            break;
        }
    }
    assert!(
        w.fish >= 2,
        "porters should haul surplus fish from outpost to central depot, got fish={}",
        w.fish
    );
    assert!(
        w.sites[oi].stock.bread >= 2,
        "porters should stock bread from central depot into outpost, got outpost bread={}",
        w.sites[oi].stock.bread
    );
}

#[test]
fn multi_material_watchtower_garrison_and_rank() {
    let mut w = World::village();
    w.workers.extend((0..6).map(|_| Worker::new(Vec2::ZERO)));
    w.logs = 30;
    w.boards = 30;
    w.stone = 30;
    assert_eq!(w.rank().0, 0);

    // Place all required progression buildings and build them physically.
    w.iron_ore = 4;
    w.gold_ore = 4;
    w.coal = 8;
    for kind in [2, 4, 5, 6, 7, 19, 21, 8] {
        let p = w
            .terrain
            .keys()
            .filter(|&&p| w.can_place(p, kind))
            .min_by_key(|p| (hex_dist2(**p, IVec2::ZERO), p.x, p.y))
            .copied()
            .unwrap();
        w.place(p, kind);
    }
    let tower_idx = w.sites.len() - 1;
    assert_eq!(w.sites[tower_idx].kind, 8);
    assert_eq!(
        w.sites[tower_idx].cost(),
        MatCost {
            logs: 0,
            boards: 2,
            stone: 4
        }
    );

    let mut saw_board_carry = false;
    let mut saw_stone_carry = false;
    let mut saw_patrol = false;
    for _ in 0..8000 {
        w.tick(0.05);
        for a in &w.workers {
            if matches!(a.job, Job::Build(i) if i == tower_idx) {
                if a.carry_mat == Some(Mat::Board) {
                    saw_board_carry = true;
                }
                if a.carry_mat == Some(Mat::Stone) {
                    saw_stone_carry = true;
                }
            }
            if matches!(a.job, Job::Patrol(i, _) if i == tower_idx) {
                saw_patrol = true;
            }
        }
        if w.sites[tower_idx].is_built()
            && w.sites[tower_idx].garrison >= 1
            && saw_patrol
            && w.gold_smelted > 0
        {
            break;
        }
    }
    assert!(saw_board_carry, "watchtower must pick up boards physically");
    assert!(saw_stone_carry, "watchtower must pick up stone physically");
    assert!(w.sites[tower_idx].is_built());
    assert!(w.sites[tower_idx].garrison >= 1);
    assert!(saw_patrol, "garrisoned guard must patrol around watchtower");

    // Verify rank progression up to Váruradalom (rank 4).
    w.upgrades = 1;
    while w.population() < 16 {
        w.workers.push(Worker::new(Vec2::ZERO));
    }
    assert_eq!(w.rank().0, 4);
    assert_eq!(w.rank().1, "Váruradalom");
}

#[test]
fn geologist_prospects_and_metal_gold_chains() {
    let mut w = World::village();
    w.workers.extend((0..4).map(|_| Worker::new(Vec2::ZERO)));
    w.territory_rules = false;
    w.enemy.raids_enabled = false;
    w.logs = 40;
    w.boards = 30;
    w.stone = 30;
    w.bread = 6;
    w.meat = 6;
    w.fish = 6;
    w.coal = 0;
    w.iron = 0;
    w.gold = 0;

    // 1. Place Geologist's Hut (15) near the northwest mountain ridge and mark it built.
    let mtn_sample = *w
        .deposits
        .keys()
        .min_by_key(|p| (hex_dist2(**p, IVec2::ZERO), p.x, p.y))
        .unwrap();
    let geo_pos = w
        .terrain
        .keys()
        .filter(|&&p| w.can_place(p, 15))
        .min_by_key(|p| (hex_dist2(**p, mtn_sample), p.x, p.y))
        .copied()
        .unwrap();
    w.place(geo_pos, 15);
    let gi = w.sites.len() - 1;
    w.sites[gi].delivered = w.sites[gi].cost().total();

    // A single hex may be suitable for several ores. Reserve each footprint
    // before checking the next mine, continuing exploration if they overlap.
    let mut plan = Vec::new();
    let initial_food = w.food_balance().total();
    for step in 1..=6000 {
        w.tick(0.05);
        let bal = w.food_balance();
        assert_eq!(
            initial_food + bal.produced(),
            bal.total(),
            "food conservation during prospecting at tick {step}"
        );
        if step % 100 != 0 {
            continue;
        }
        plan.clear();
        for kind in [16, 17, 18, 20, 19, 21] {
            let Some(p) = w
                .terrain
                .keys()
                .copied()
                .filter(|&p| w.can_place(p, kind) && plan.iter().all(|&(_, q)| hex_dist2(p, q) > 4))
                .min_by_key(|&p| (hex_dist2(p, IVec2::ZERO), p.x, p.y))
            else {
                break;
            };
            plan.push((kind, p));
        }
        if plan.len() == 6 {
            break;
        }
    }
    assert_eq!(plan.len(), 6, "incomplete mining district: {plan:?}");
    for (kind, p) in plan {
        assert!(w.can_place(p, kind));
        w.place(p, kind);
        let s = w.sites.last_mut().unwrap();
        s.delivered = s.cost().total();
    }

    // Run until coal is mined/burned, iron & gold bars are smelted, and preferred mine food is consumed.
    for step in 1..=8000 {
        w.tick(0.05);
        let bal = w.food_balance();
        assert_eq!(
            initial_food + bal.produced(),
            bal.total(),
            "food conservation during mining/smelting at tick {step}"
        );
        if w.coal_mined >= 2 && w.iron_smelted >= 2 && w.gold_smelted >= 2 {
            break;
        }
    }
    assert!(w.coal_mined >= 2, "must mine/burn coal");
    assert!(w.iron_smelted >= 2, "must smelt iron bars");
    assert!(w.gold_smelted >= 2, "must smelt gold bars");
    assert!(w.mine_food >= 2, "mines must consume prepared food");
}

#[test]
fn territory_borders_expand_with_garrisoned_watchtower() {
    let mut w = World::village();
    w.enemy.raids_enabled = false;
    // Tile just outside starting Depot radius (15) cannot be built on initially.
    let outside = w
        .terrain
        .keys()
        .filter(|&&p| {
            w.free(p)
                && p.x < 0
                && hex_dist2(p, IVec2::ZERO) > DEPOT_TERRITORY_R2
                && hex_dist2(p, IVec2::ZERO) <= 19 * 19
        })
        .min_by_key(|p| (hex_dist2(**p, IVec2::ZERO), p.x, p.y))
        .copied()
        .unwrap();
    assert!(!w.can_place(outside, 2), "must not build outside territory");

    // Place a Watchtower near the border toward `outside` (keeping >2 tile building spacing) and garrison it.
    let edge = w
        .terrain
        .keys()
        .filter(|&&p| {
            let d2 = hex_dist2(p, outside);
            w.can_place(p, 8) && d2 > 4 && d2 <= TOWER_TERRITORY_R2
        })
        .min_by_key(|p| (hex_dist2(**p, outside), p.x, p.y))
        .copied()
        .unwrap();
    w.place(edge, 8);
    let ti = w.sites.len() - 1;
    w.sites[ti].delivered = w.sites[ti].cost().total();
    assert!(
        !w.can_place(outside, 2),
        "ungarrisoned watchtower must not expand territory yet"
    );
    w.sites[ti].garrison = 1;
    assert!(
        w.can_place(outside, 2),
        "garrisoned watchtower must expand player territory"
    );
}

#[test]
fn weaponsmith_barracks_recruitment_demobilize_and_combat() {
    let mut w = World::village();
    w.enemy.raids_enabled = false;
    w.logs = 30;
    w.boards = 30;
    w.stone = 30;
    w.iron = 10;
    w.coal = 10;
    w.gold = 10; // +50% combat bonus!
    w.bread = 10;

    // Build Weaponsmith (22) and Barracks (23).
    for kind in [22, 23] {
        let p = w
            .terrain
            .keys()
            .filter(|&&p| w.can_place(p, kind))
            .min_by_key(|p| (hex_dist2(**p, IVec2::ZERO), p.x, p.y))
            .copied()
            .unwrap();
        w.place(p, kind);
        let s = w.sites.last_mut().unwrap();
        s.delivered = s.cost().total();
    }

    let initial_food = w.food_balance().total();
    for step in 1..=3600 {
        w.tick(0.05);
        let bal = w.food_balance();
        assert_eq!(
            initial_food + bal.produced(),
            bal.total(),
            "food conservation violated during weapon/barracks test at tick {step}"
        );
        if w.player_soldier_count() >= 2 && w.swords_forged >= 2 && w.bows_forged >= 2 {
            break;
        }
    }
    assert!(w.swords_forged >= 2, "weaponsmith must forge swords");
    assert!(w.bows_forged >= 2, "weaponsmith must forge bows");
    assert!(
        w.player_soldier_count() >= 2,
        "barracks must recruit controllable soldiers"
    );

    // Demobilize 1 soldier and verify weapon refund.
    let first_id = w.soldiers.iter().find(|s| s.faction == PLAYER).unwrap().id;
    let weapons_before = w.swords + w.bows;
    assert!(w.demobilize_soldier(first_id));
    assert_eq!(w.swords + w.bows, weapons_before + 1);

    // Send a strong squad to conquer the enemy Watchtower and defeat Enemy Base!
    let mut squad = Vec::new();
    let et_pos = w.enemy.towers[0].pos.as_vec2();
    for i in 0..5 {
        let kind = if i % 2 == 0 {
            SoldierKind::Swordsman
        } else {
            SoldierKind::Archer
        };
        squad.push(w.spawn_soldier(PLAYER, kind, et_pos + vec2(-1.5, (i as f32 - 2.) * 0.4)));
    }
    w.command_soldiers(&squad, et_pos, None);
    for _ in 0..600 {
        w.tick(0.05);
        if w.enemy.towers[0].owner == PLAYER {
            break;
        }
    }
    assert_eq!(
        w.enemy.towers[0].owner, PLAYER,
        "player soldiers must conquer enemy watchtower and flip territory"
    );
    assert_eq!(w.owner_at(w.enemy.towers[0].pos), Some(PLAYER));

    // March onto Enemy Base and achieve Military Victory!
    let eb_pos = w.enemy.base_pos.as_vec2();
    for s in &mut w.soldiers {
        if s.faction == PLAYER {
            s.pos = eb_pos + vec2(-1.5, 0.);
            s.order = Some(eb_pos);
        }
    }
    for _ in 0..800 {
        w.tick(0.05);
        if !w.enemy.alive {
            break;
        }
    }
    assert!(!w.enemy.alive, "player army must defeat enemy base");
}

#[test]
fn ai_enemy_triggers_raid_warning_and_dispatches_wave() {
    let mut w = World::village();
    w.enemy.raid_timer = 15.;
    let mut saw_warn = false;
    for _ in 0..400 {
        w.tick(0.05);
        if w.enemy.raid_warn > 0. {
            saw_warn = true;
        }
        if w.enemy.raid_wave >= 1 {
            break;
        }
    }
    assert!(saw_warn, "raid warning must trigger before wave");
    assert_eq!(w.enemy.raid_wave, 1, "AI enemy must launch raid wave");
    assert!(
        w.soldiers
            .iter()
            .any(|s| s.faction == ENEMY && s.order.is_some()),
        "enemy soldiers must march toward player village on raid"
    );
}

#[test]
fn reposition_farmhouse_field() {
    let mut w = World::village();
    w.enemy.raids_enabled = false;
    let old_field = w.sites[0].field.unwrap();
    let farm_pos = w.sites[0].pos;
    let new_anchor = w
        .terrain
        .keys()
        .filter(|&&p| p != old_field[0] && w.can_move_field(0, p).is_some())
        .min_by_key(|p| (hex_dist2(**p, farm_pos), p.x, p.y))
        .copied()
        .expect("must find an alternative valid 2x2 farmland spot");
    assert!(w.move_field(0, new_anchor));
    let new_field = w.sites[0].field.unwrap();
    assert_ne!(new_field, old_field);
    // Run simulation and verify farmers smoothly harvest on the relocated field with exact conservation.
    let initial = w.food_balance().total();
    for step in 1..=600 {
        w.tick(0.05);
        let bal = w.food_balance();
        assert_eq!(initial + bal.produced(), bal.total(), "tick {step}");
    }
    assert!(w.sites[0].harvests > 0);
}

#[test]
fn settlement_crews_finish_after_delivery_and_keep_kits() {
    let mut w = World::village();
    w.tick(0.05);
    assert_eq!(w.workers.iter().filter(|a| a.job == Job::Idle).count(), 8);
    w.place(ivec2(3, 1), 2);
    w.place(ivec2(-3, -3), 4);
    let mut dug = [false; 2];
    let mut hammered = [false; 2];
    let mut parallel = false;
    for _ in 0..2200 {
        w.tick(0.05);
        for kit in [Kit::Spade, Kit::Hammer] {
            assert!(
                w.workers
                    .iter()
                    .filter(|a| a.job.kit() == Some(kit))
                    .count()
                    <= 1
            );
        }
        for (id, a) in w.workers.iter().enumerate() {
            match a.job {
                Job::Dig(i) => {
                    dug[i - 2] = true;
                    assert_ne!(w.sites[i].builder, Some(id));
                    parallel |= w.sites[i].builder.is_some();
                }
                Job::Hammer(i) => {
                    assert!(dug[i - 2]);
                    assert_eq!(w.sites[i].delivered, w.sites[i].cost().total());
                    assert!(!w.sites[i].is_built());
                    hammered[i - 2] = true;
                }
                _ => (),
            }
        }
        if w.boards > 0 && w.sites[2].is_built() && w.workers.iter().all(|a| a.job.kit().is_none())
        {
            break;
        }
    }
    for k in [Kit::Spade, Kit::Hammer] {
        assert_eq!(
            w.workers
                .iter()
                .filter(|a| a.profession == Profession::Crew(k))
                .count(),
            1
        );
    }
    assert!(parallel && hammered == [true, true]);
    assert!(w.sites.iter().all(Site::is_built));
    assert!(w.workers.iter().all(|a| a.job.kit().is_none()));
    assert!(w.boards > 0);
}

#[test]
fn only_an_axe_can_start_a_lodge() {
    let mut w = World::new();
    w.rack[Tool::Axe] = 0;
    for p in [ivec2(3, 1), ivec2(-3, -3)] {
        w.place(p, 2);
        w.sites.last_mut().unwrap().delivered = COST;
    }
    let forest = w.trees.len();
    for _ in 0..150 {
        w.tick(0.05);
    }
    assert_eq!(forest, w.trees.len());
    assert!(w.sites.iter().all(|s| s.staff.is_none()));
    w.rack[Tool::Axe] = 1;
    let mut picked_up = false;
    for _ in 0..600 {
        let before = w.rack[Tool::Axe];
        w.tick(0.05);
        if before != w.rack[Tool::Axe] {
            assert!(
                w.workers
                    .iter()
                    .any(|a| matches!(a.job, Job::Lodge(..)) && a.pos == Vec2::ZERO)
            );
            picked_up = true;
        }
        assert!(w.sites.iter().filter(|s| s.staff.is_some()).count() <= 1);
    }
    assert!(picked_up && w.trees.len() < forest);
    assert_eq!(w.sites.iter().filter(|s| s.equipped).count(), 1);
}

#[test]
fn grain_pickup_never_reassigns_farmers_or_porters() {
    let mut w = World::village();
    w.enemy.raids_enabled = false;
    let mut deliveries = 0;
    for _ in 0..2400 {
        w.tick(0.05);
        for (id, a) in w.workers.iter().enumerate() {
            if id < 2 {
                assert_eq!(a.profession, Profession::Specialist { site: id, kind: 1 });
                assert!(!a.porter());
                match a.job {
                    Job::Farm(p) => assert!(w.sites[id].field.unwrap().contains(&p)),
                    Job::Harvest(i) => assert_eq!(i, id),
                    Job::Idle => (),
                    other => panic!("farmer assigned {other:?}"),
                }
            } else if id >= 4 {
                assert!(a.porter());
                if matches!(a.job, Job::GrainDelivery(_)) {
                    deliveries += 1;
                }
            }
        }
    }
    assert!(deliveries > 0);
    assert!(w.sites.iter().all(|s| s.harvests > 1));
}

#[test]
fn new_farm_recruits_only_at_scythe_pickup() {
    let mut w = World::new();
    w.place(ivec2(3, 0), 1);
    w.sites[0].delivered = COST;
    w.rack[Tool::Scythe] = 0;
    for _ in 0..400 {
        w.tick(0.05);
    }
    assert!(w.workers.iter().all(|a| !a.farmer()));
    w.rack[Tool::Scythe] = 1;
    for _ in 0..1200 {
        w.tick(0.05);
    }
    assert_eq!(w.rack[Tool::Scythe], 0);
    assert_eq!(w.workers.iter().filter(|a| a.farmer()).count(), 1);
    assert!(w.sites[0].harvests > 1);
}

#[test]
fn farmers_and_porters_can_restart_an_empty_depot() {
    let mut w = World::village();
    w.food = 0;
    for _ in 0..800 {
        w.tick(0.05);
    }
    assert!(w.food > 0);
    assert!(w.sites.iter().all(|s| s.harvests > 1));
}

#[test]
fn sawyers_and_crews_keep_their_professions_between_batches() {
    let mut w = World::village();
    w.enemy.raids_enabled = false;
    for p in [ivec2(3, 1), ivec2(-3, -3)] {
        w.place(p, 4);
        let s = w.sites.last_mut().unwrap();
        s.delivered = s.cost().total();
    }
    w.rack[Tool::Saw] = 0;
    w.logs = 32;
    let original: Vec<_> = w.workers.iter().map(|a| a.profession).collect();
    for _ in 0..200 {
        w.tick(0.05);
    }
    assert_eq!(w.logs, 32);
    assert!(
        w.workers
            .iter()
            .zip(original)
            .all(|(a, p)| a.profession == p)
    );
    w.rack[Tool::Saw] = 2;
    for _ in 0..300 {
        w.tick(0.05);
    }
    let assigned: Vec<_> = w.workers.iter().map(|a| a.profession).collect();
    let mut batches = [0; 2];
    let mut waited = [false; 2];
    for i in 2..4 {
        let id = assigned
            .iter()
            .position(|p| p.workplace() == Some(i))
            .unwrap();
        assert!(!w.workers[id].porter());
    }
    for _ in 0..2600 {
        w.tick(0.05);
        for (a, &p) in w.workers.iter().zip(&assigned) {
            assert_eq!(a.profession, p);
            if let Profession::Specialist { kind: 4, site } = p {
                match a.job {
                    Job::Saw(i) => assert_eq!(i, site),
                    Job::Idle => waited[site - 2] = true,
                    other => panic!("sawyer changed work: {other:?}"),
                }
            }
            if let Job::Deliver(i) = a.job {
                assert!(a.porter());
                batches[i - 2] += 1;
            }
        }
    }
    assert!(w.boards >= 4 * LOAD);
    assert!(batches.iter().all(|&n| n > 0));
    assert_eq!(waited, [true, true]);
}

#[test]
fn last_porter_can_become_a_logger() {
    let mut w = World::new();
    w.rack[Tool::Axe] = 2;
    for p in [ivec2(3, 1), ivec2(-3, -3)] {
        w.place(p, 2);
        w.sites.last_mut().unwrap().delivered = COST;
    }
    for _ in 0..800 {
        w.tick(0.05);
    }
    assert_eq!(w.workers.iter().filter(|a| a.porter()).count(), 0);
    assert_eq!(w.rack[Tool::Axe], 0);
}
