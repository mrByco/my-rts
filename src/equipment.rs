//! Stock is keyed by tool, not by workplace. For example, mines and
//! quarries compete for picks, but cannot take the last saw.
use crate::sim::{Job, Site};
use std::ops::{Index, IndexMut};

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Tool {
    Axe,
    Hoe,
    Saw,
    Pick,
    Peel,
    Spear,
    Bucket,
    Millstone,
    Rod,
    Fork,
    Knife,
    SurveyHammer,
    Rake,
    Tongs,
    SmithHammer,
    Scythe,
}

impl Tool {
    pub const ALL: [Self; 16] = [
        Self::Axe,
        Self::Hoe,
        Self::Saw,
        Self::Pick,
        Self::Peel,
        Self::Spear,
        Self::Bucket,
        Self::Millstone,
        Self::Rod,
        Self::Fork,
        Self::Knife,
        Self::SurveyHammer,
        Self::Rake,
        Self::Tongs,
        Self::SmithHammer,
        Self::Scythe,
    ];
    pub fn for_kind(kind: usize) -> Option<Self> {
        use Tool::*;
        Some(match kind {
            1 => Scythe,
            2 => Axe,
            3 => Hoe,
            4 => Saw,
            5 | 17 | 18 | 20 => Pick,
            7 => Peel,
            8 => Spear,
            9 => Bucket,
            10 => Millstone,
            11 => Rod,
            12 => Fork,
            13 => Knife,
            15 | 27 => SurveyHammer,
            28 => Knife,
            16 => Rake,
            19 | 21 => Tongs,
            22 => SmithHammer,
            _ => return None,
        })
    }
    pub const fn name(self) -> &'static str {
        use Tool::*;
        match self {
            Axe => "Balta",
            Hoe => "Kapa",
            Saw => "Fűrész",
            Pick => "Csákány",
            Peel => "Sütőlapát",
            Spear => "Lándzsa",
            Bucket => "Vödör",
            Millstone => "Malomkő",
            Rod => "Horgászbot",
            Fork => "Vasvilla",
            Knife => "Bárd",
            SurveyHammer => "Kőzetkalapács",
            Rake => "Gereblye",
            Tongs => "Fogó",
            SmithHammer => "Pöröly",
            Scythe => "Kasza",
        }
    }
}

#[derive(Clone, Copy, Debug, Default)]
pub struct Rack([u32; Tool::ALL.len()]);
impl Index<Tool> for Rack {
    type Output = u32;
    fn index(&self, t: Tool) -> &u32 {
        &self.0[t as usize]
    }
}
impl IndexMut<Tool> for Rack {
    fn index_mut(&mut self, t: Tool) -> &mut u32 {
        &mut self.0[t as usize]
    }
}
impl Rack {
    pub fn initial() -> Self {
        let mut r = Self([1; Tool::ALL.len()]);
        r[Tool::Axe] = 2;
        r[Tool::Saw] = 2;
        r[Tool::Pick] = 4;
        r[Tool::Spear] = 2;
        r[Tool::Tongs] = 2;
        r[Tool::Scythe] = 8;
        r
    }
    pub fn total(&self) -> u32 {
        self.0.iter().sum()
    }
    pub fn needs(sites: &[Site]) -> Self {
        let mut wanted = Self::default();
        for s in sites {
            if let Some(t) = Tool::for_kind(s.kind) {
                if t == Tool::Spear {
                    wanted[t] += 2u32.saturating_sub(s.garrison);
                } else if !s.equipped {
                    wanted[t] += 1;
                }
            }
        }
        wanted
    }
    pub fn forecast(mut self, jobs: impl Iterator<Item = Job>) -> Self {
        for j in jobs {
            match j {
                Job::ToolDeliver(_, batch) => {
                    for t in batch {
                        self[t] += 1;
                    }
                }
                Job::Garrison(_) => self[Tool::Spear] += 1,
                _ => (),
            }
        }
        self
    }
    pub fn forge_needed(self, need: Self, priority: Option<Tool>) -> bool {
        Tool::ALL
            .into_iter()
            .any(|t| self[t] < need[t].max(if Some(t) == priority { 2 } else { 1 }))
    }
    pub fn batch(mut self, need: Self, priority: Option<Tool>) -> [Tool; 2] {
        std::array::from_fn(|_| {
            let t = priority
                .filter(|&t| self[t] < need[t].max(2))
                .or_else(|| Tool::ALL.into_iter().find(|&t| self[t] < need[t]))
                .unwrap_or_else(|| Tool::ALL.into_iter().min_by_key(|&t| self[t]).unwrap());
            self[t] += 1;
            t
        })
    }
}
