use macroquad::prelude::*;

pub type FactionId = u8;
pub type UnitId = u32;

pub const PLAYER: FactionId = 0;
pub const ENEMY: FactionId = 1;

pub const DEPOT_TERRITORY_R2: i32 = 15 * 15;
pub const TOWER_TERRITORY_R2: i32 = 12 * 12;
pub const ENEMY_BASE_R2: i32 = 11 * 11;
pub const ENEMY_TOWER_R2: i32 = 10 * 10;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum SoldierKind {
    Swordsman,
    Archer,
}

impl SoldierKind {
    pub const fn max_hp(self) -> f32 {
        match self {
            Self::Swordsman => 100.,
            Self::Archer => 70.,
        }
    }
    pub const fn base_damage(self) -> f32 {
        match self {
            Self::Swordsman => 14.,
            Self::Archer => 10.,
        }
    }
    pub const fn range(self) -> f32 {
        match self {
            Self::Swordsman => 1.35,
            Self::Archer => 5.5,
        }
    }
    pub const fn speed(self) -> f32 {
        match self {
            Self::Swordsman => 2.1,
            Self::Archer => 2.25,
        }
    }
    pub const fn cooldown(self) -> f32 {
        match self {
            Self::Swordsman => 0.9,
            Self::Archer => 1.25,
        }
    }
    pub const fn label(self) -> &'static str {
        match self {
            Self::Swordsman => "Kardos gyalogos",
            Self::Archer => "Íjász",
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum RecruitMode {
    #[default]
    Mixed,
    Swordsman,
    Archer,
}

impl RecruitMode {
    pub const fn next(self) -> Self {
        match self {
            Self::Mixed => Self::Swordsman,
            Self::Swordsman => Self::Archer,
            Self::Archer => Self::Mixed,
        }
    }
    pub const fn label(self) -> &'static str {
        match self {
            Self::Mixed => "Vegyes",
            Self::Swordsman => "Csak kardos",
            Self::Archer => "Csak íjász",
        }
    }
}

#[derive(Clone, Debug)]
pub struct Soldier {
    pub strikes: u32,
    pub id: UnitId,
    pub faction: FactionId,
    pub kind: SoldierKind,
    pub pos: Vec2,
    pub hp: f32,
    pub max_hp: f32,
    pub atk_cd: f32,
    pub order: Option<Vec2>,
    pub target_unit: Option<UnitId>,
    pub facing: Vec2,
    pub stride: f32,
    pub moving: bool,
}

impl Soldier {
    pub fn skill(&self) -> f32 {
        1. + (self.strikes / 6).min(2) as f32 * 0.12
    }

    pub fn new(id: UnitId, faction: FactionId, kind: SoldierKind, pos: Vec2) -> Self {
        Self {
            strikes: 0,
            id,
            faction,
            kind,
            pos,
            hp: kind.max_hp(),
            max_hp: kind.max_hp(),
            atk_cd: 0.,
            order: None,
            target_unit: None,
            facing: if faction == PLAYER {
                Vec2::X
            } else {
                Vec2::NEG_X
            },
            stride: 0.,
            moving: false,
        }
    }
}

#[derive(Clone, Copy, Debug)]
pub struct Arrow {
    pub from: Vec2,
    pub to: Vec2,
    pub t: f32,
    pub faction: FactionId,
}

#[derive(Clone, Copy, Debug)]
pub struct EnemyTower {
    pub pos: IVec2,
    pub hp: f32,
    pub max_hp: f32,
    pub owner: FactionId,
}

#[derive(Clone, Debug)]
pub struct EnemyFaction {
    pub base_pos: IVec2,
    pub base_hp: f32,
    pub base_max_hp: f32,
    pub alive: bool,
    pub towers: Vec<EnemyTower>,
    pub raids_enabled: bool,
    pub raid_timer: f32,
    pub raid_warn: f32,
    pub raid_wave: u32,

    pub gold: u32,
}

impl EnemyFaction {
    pub fn new(base_pos: IVec2, tower_pos: IVec2) -> Self {
        Self {
            base_pos,
            base_hp: 360.,
            base_max_hp: 360.,
            alive: true,
            towers: vec![EnemyTower {
                pos: tower_pos,
                hp: 180.,
                max_hp: 180.,
                owner: ENEMY,
            }],
            raids_enabled: true,
            raid_timer: 260.,
            raid_warn: 0.,
            raid_wave: 0,

            gold: 0,
        }
    }
}

pub fn gold_damage_mult(gold_bars: u32) -> f32 {
    1. + (gold_bars.min(20) as f32) * 0.05
}
