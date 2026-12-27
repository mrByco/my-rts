//! A workshop has one loading bay. A batch stays accounted for while waiting,
//! on the walk to collect it, and on the walk to its destination.
use crate::sim::*;
use macroquad::prelude::*;

#[derive(Clone, Copy, Debug)]
pub struct Handoff {
    pub job: Job,
    pub pickup: Option<IVec2>,
}

impl Site {
    pub fn busy(&self) -> bool {
        self.paused
            || self.staff.is_some()
            || self.pending.is_some()
            || (self.kind != 4 && self.porter.is_some())
    }
    pub fn queue(&mut self, job: Job, pickup: Option<IVec2>) {
        if self.pending.is_some() {
            assert!(pickup.is_some() && self.batches.len() < 3);
            self.staff = None;
            self.batches.push_back(Handoff { job, pickup });
            return;
        }
        self.staff = None;
        self.pending = Some(Handoff { job, pickup });
    }
}

impl World {
    pub fn jobs(&self) -> impl Iterator<Item = Job> + '_ {
        self.workers
            .iter()
            .map(|a| a.job)
            .chain(
                self.sites
                    .iter()
                    .flat_map(|s| s.batches.iter().map(|b| b.job)),
            )
            .chain(self.sites.iter().filter_map(|s| s.pending.map(|p| p.job)))
    }
}

impl Job {
    pub fn output_good(self) -> Option<Good> {
        use Job::*;
        Some(match self {
            Return => Good::Log,
            StoneReturn => Good::Stone,
            GrainDelivery(_) => Good::Grain,
            WaterDeliver(..) => Good::Water,
            FishDeliver(..) => Good::Fish,
            FlourDeliver(_) => Good::Flour,
            BreadDeliver(_) => Good::Bread,
            MeatDeliver(_) => Good::Meat,
            PigDeliver(_) => Good::Pig,
            CoalDeliver(_) | MineDeliver(_, OreKind::Coal, _) => Good::Coal,
            MineDeliver(_, OreKind::Iron, _) => Good::IronOre,
            MineDeliver(_, OreKind::Gold, _) => Good::GoldOre,
            BarDeliver(_, OreKind::Iron) => Good::Iron,
            BarDeliver(_, OreKind::Gold) => Good::Gold,
            WeaponDeliver(_, SoldierKind::Swordsman) => Good::Sword,
            WeaponDeliver(_, SoldierKind::Archer) => Good::Bow,
            _ => return None,
        })
    }

    // At the end of an input trip the craft can be claimed by a specialist.
    // Once the craft is complete an idle carrier must visit the pickup point.
    pub fn handoff(self) -> Option<(usize, bool)> {
        use Job::*;
        match self {
            MillCarry(i)
            | SmithCarry(i)
            | BakeCarry(i)
            | GrainMillCarry(i)
            | PigCarry(i)
            | ButcherCarry(i)
            | CharcoalCarry(i)
            | SmeltCarry(i, _)
            | WeaponCarry(i, _) => Some((i, false)),
            Hunt(i, _)
            | Harvest(i)
            | Quarry(i, ..)
            | Forge(i)
            | Bake(i)
            | WaterDraw(i, _)
            | Grind(i)
            | Fish(i, _)
            | RaisePig(i)
            | Butcher(i)
            | BurnCharcoal(i)
            | MineWork(i, ..)
            | Smelt(i, _)
            | ForgeWeapon(i, _) => Some((i, true)),
            _ => None,
        }
    }

    pub fn freight(self) -> bool {
        use Job::*;
        matches!(
            self,
            GrainDelivery(_)
                | Return
                | StoneReturn
                | MillFetch(_)
                | MillCarry(_)
                | SmithFetch(_)
                | SmithCarry(_)
                | BakeFetch(_)
                | BakeCarry(_)
                | GrainMillFetch(_)
                | GrainMillCarry(_)
                | PigFetch(_)
                | PigCarry(_)
                | ButcherFetch(_)
                | ButcherCarry(_)
                | CharcoalFetch(_)
                | CharcoalCarry(_)
                | SmeltFetch(..)
                | SmeltCarry(..)
                | WeaponFetch(..)
                | WeaponCarry(..)
                | ToolDeliver(..)
                | BreadDeliver(_)
                | WaterDeliver(..)
                | FlourDeliver(_)
                | FishDeliver(..)
                | PigDeliver(_)
                | MeatDeliver(_)
                | CoalDeliver(_)
                | MineDeliver(..)
                | BarDeliver(..)
                | WeaponDeliver(..)
        )
    }
}

impl Job {
    pub fn cargo_name(self) -> Option<&'static str> {
        use Job::*;
        Some(match self {
            GrainDelivery(_) => "Gabona",
            Return | MillCarry(_) => "Rönk",
            Deliver(_) => "Deszka",
            StoneReturn => "Kő",
            SmithCarry(_) => "Vas és szén",
            ToolDeliver(_, items) => items[0].name(),
            BakeCarry(_) => "Liszt és víz",
            BreadDeliver(_) => "Kenyér",
            WaterDeliver(..) => "Víz",
            GrainMillCarry(_) => "Gabona",
            FlourDeliver(_) => "Liszt",
            FishDeliver(..) => "Hal",
            PigCarry(_) => "Takarmány",
            PigDeliver(_) | ButcherCarry(_) => "Disznó",
            MeatDeliver(_) => "Hús",
            CharcoalCarry(_) => "Tűzifa",
            CoalDeliver(_) | MineDeliver(_, OreKind::Coal, _) => "Szén",
            MineDeliver(_, OreKind::Iron, _) => "Vasérc",
            MineDeliver(_, OreKind::Gold, _) => "Aranyérc",
            SmeltCarry(..) => "Érc és szén",
            BarDeliver(_, OreKind::Gold) => "Aranyrúd",
            BarDeliver(..) => "Vasrúd",
            WeaponCarry(_, SoldierKind::Archer) => "Vas és fa",
            WeaponCarry(..) => "Vas és szén",
            WeaponDeliver(_, SoldierKind::Archer) => "Íj",
            WeaponDeliver(..) => "Kard",
            HaulDeliver(_, _, g, _) => g.name(),
            _ => return None,
        })
    }
}
impl Good {
    pub fn name(self) -> &'static str {
        match self {
            Self::Log => "Rönk",
            Self::Board => "Deszka",
            Self::Stone => "Kő",
            Self::Grain => "Gabona",
            Self::Water => "Víz",
            Self::Flour => "Liszt",
            Self::Bread => "Kenyér",
            Self::Fish => "Hal",
            Self::Pig => "Disznó",
            Self::Meat => "Hús",
            Self::Coal => "Szén",
            Self::IronOre => "Vasérc",
            Self::Iron => "Vasrúd",
            Self::GoldOre => "Aranyérc",
            Self::Gold => "Aranyrúd",
            Self::Sword => "Kard",
            Self::Bow => "Íj",
        }
    }
}

impl Site {
    pub fn mine(&self) -> Option<(OreKind, Good)> {
        match self.kind {
            17 => Some((OreKind::Coal, Good::Bread)),
            18 => Some((OreKind::Iron, Good::Meat)),
            20 => Some((OreKind::Gold, Good::Fish)),
            _ => None,
        }
    }
    pub fn accepts(&self, good: Good) -> bool {
        if let Some((_, meal)) = self.mine() {
            return meal == good && self.stock.prepared_food() == 0 && self.shifts == 0;
        }

        matches!(
            (self.kind, good),
            (7, Good::Flour | Good::Water)
                | (12, Good::Water)
                | (13, Good::Pig)
                | (19, Good::Coal | Good::IronOre)
                | (21, Good::Coal | Good::GoldOre)
        )
    }
}
