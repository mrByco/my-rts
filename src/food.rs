#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub struct FoodBalance {
    pub harvested: u32,
    pub baked_gain: u32,
    pub fish_caught: u32,
    pub meat_produced: u32,
    pub grain_used: u32,
    pub mine_food: u32,
    pub depot: u32,

    pub in_transit: u32,
}

#[cfg(test)]
impl FoodBalance {
    pub fn total(self) -> u32 {
        self.depot + self.in_transit + self.grain_used + self.mine_food
    }
    pub fn produced(self) -> u32 {
        self.harvested + self.baked_gain + self.fish_caught + self.meat_produced
    }
}
