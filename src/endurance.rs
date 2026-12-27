use crate::sim::*;
use macroquad::prelude::*;
fn measure_round_trip(w: &World, from: IVec2, to: IVec2) -> f32 {
    let mut probe = World::new();
    probe.terrain = w.terrain.clone();
    probe.trees.clear();
    probe.workers = vec![Worker::new(from.as_vec2())];
    probe.command(0, to);
    let mut t = 0.;
    let dt = 0.05;
    while probe.workers[0].pos != to.as_vec2() {
        probe.tick(dt);
        t += dt;
        assert!(t < 300., "unreachable {to:?} from {from:?}");
    }
    probe.workers[0].order = None;
    probe.workers[0].timer = 0.;
    probe.command(0, from);
    while probe.workers[0].pos != from.as_vec2() {
        probe.tick(dt);
        t += dt;
        assert!(t < 600., "unreachable {from:?} from {to:?}");
    }
    t
}

#[test]
#[ignore = "One simulated hour per village"]
fn villages() {
    for kind in [24, 25, 26] {
        let mut w = World::village();
        let initial = w.food_balance().total();
        w.boards = 12;
        w.stone = 8;
        w.place(ivec2(3, 1), kind);
        let capacity = w.sites[2].capacity();
        for tick in 1..=72000 {
            w.tick(0.05);
            let bal = w.food_balance();
            assert_eq!(initial + bal.produced(), bal.total(), "tick {tick}");
            assert!(w.total_edible_food() + bal.in_transit <= w.food_cap());
            assert_eq!(w.population(), 10 + w.sites[2].arrived as usize);
            assert!(w.sites[2].arrived <= capacity);
            if tick % 20 == 0 {
                assert!(
                    w.workers
                        .iter()
                        .all(|a| a.pos.is_finite() && w.terrain[&hex_round(a.pos)] == 0)
                );
            }
        }
        assert_eq!(w.population(), 10 + capacity as usize);
        assert!(w.sites.iter().take(2).all(|s| s.harvests > 0));
    }
}

#[test]
#[ignore = "Four simulated hours with the complete timber chain"]
fn industry() {
    let mut w = World::village();
    let initial = w.logs + w.trees.len() as u32;
    let initial_food = w.food_balance().total();
    for kind in [2, 3, 4, 24, 24, 24] {
        let p = w
            .terrain
            .keys()
            .filter(|&&p| w.can_place(p, kind))
            .min_by_key(|p| (hex_dist2(**p, IVec2::ZERO), p.x, p.y))
            .copied()
            .unwrap();
        w.place(p, kind);
    }
    let mut planted = 0;
    let mut boards = 0;
    for step in 1..=288000 {
        let planting = w
            .workers
            .iter()
            .enumerate()
            .find_map(|(id, a)| matches!(a.job, Job::Plant(..)).then_some(id));
        w.tick(0.05);
        let forest = w.trees.len() + w.saplings.len();
        let carried = w
            .jobs()
            .filter(|j| matches!(j, Job::Return | Job::Build(_) | Job::Deliver(_)) || j.mill())
            .count() as u32;
        if planting.is_some_and(|id| w.workers[id].job == Job::Idle) {
            planted += 1;
        }
        let timber = forest as u32
            + carried
            + w.logs
            + (w.boards
                + w.upgrades * UPGRADE_COST
                + w.sites.iter().map(|s| s.output).sum::<u32>())
                / 2
            + w.sites[2..].iter().map(|s| s.delivered).sum::<u32>();
        assert_eq!(timber, initial + planted, "tick {step}");
        let bal = w.food_balance();
        assert_eq!(initial_food + bal.produced(), bal.total(), "tick {step}");
        assert!(
            w.logs <= w.wood_cap()
                && w.food + bal.in_transit <= w.food_cap()
                && w.assigned_boards() <= w.wood_cap()
        );
        assert!(w.sites.iter().all(|s| s.output <= MILL_CAP));
        if w.boards == w.wood_cap() {
            w.expand()
        }
        if step % 72000 == 0 {
            println!(
                "hour={} planted={planted} boards={} logs={} forest={forest} adults={} food={}/{}",
                step / 72000,
                w.boards,
                w.logs,
                w.workers.len(),
                w.food,
                w.food_cap(),
            );
            let total = w.boards + w.upgrades * UPGRADE_COST;
            assert!(total > boards);
            boards = total;
            assert!(w.sites.iter().all(|s| s.delivered == COST));
        }
    }
    assert!(planted > 0)
}

#[test]
#[ignore = "Supply baseline: full depot, uninterrupted harvesting and distant workplaces"]
fn supply_baseline() {
    let mut w = World::village();
    w.food = w.food_cap();
    let initial = w.food_balance().total();
    for step in 0..36000 {
        w.tick(0.05);
        let bal = w.food_balance();
        assert_eq!(initial + bal.produced(), bal.total(), "step {step}");
        assert!(w.food + bal.in_transit <= w.food_cap());
    }
    assert_eq!(w.food, initial);
    assert!(w.sites.iter().all(|s| s.harvests == 0));
    // 4. Actual round-trip walking times from farms and distant workplaces to depot.
    {
        let w = World::village();
        println!("walk_round_trips (WALK={WALK} tiles/s):");
        for (i, s) in w.sites.iter().enumerate() {
            let rt_depot = measure_round_trip(&w, s.pos, IVec2::ZERO);
            let field = s.field.unwrap();
            let rt_field_near = measure_round_trip(&w, s.pos, field[0]);
            let rt_field_far = measure_round_trip(&w, s.pos, field[3]);
            println!(
                "  farm#{i} ({},{}) <-> depot: {:.2}s | <-> field near: {:.2}s, far: {:.2}s",
                s.pos.x, s.pos.y, rt_depot, rt_field_near, rt_field_far
            );
        }
        for (label, min_d2, max_d2, across_river) in [
            ("near_workplace", 25, 64, false),
            ("mid_workplace", 140, 225, false),
            ("far_across_river", 360, 625, true),
            ("edge_workplace", 800, 1200, true),
        ] {
            if let Some(&p) = w
                .terrain
                .keys()
                .filter(|&&p| {
                    let d2 = hex_dist2(p, IVec2::ZERO);
                    w.can_place(p, 2)
                        && (min_d2..=max_d2).contains(&d2)
                        && (!across_river || (p.x as f32 + 0.5 * p.y as f32) > 14.)
                })
                .min_by_key(|p| (hex_dist2(**p, IVec2::ZERO), p.x, p.y))
            {
                let rt = measure_round_trip(&w, p, IVec2::ZERO);
                println!(
                    "  {label} ({},{}) hex_euclid={:.1} <-> depot round-trip: {:.2}s (one-way {:.2}s)",
                    p.x,
                    p.y,
                    hex_world(p.as_vec2()).length(),
                    rt,
                    rt / 2.
                );
            }
        }
    }
}

#[test]
#[ignore = "Two simulated hours with all 21 Settlers IV building types and full 4-resource conservation"]
fn full_economy() {
    let mut w = World::village();
    w.enemy.raids_enabled = false;
    w.territory_rules = false;
    let initial_timber = w.logs + w.trees.len() as u32;
    let initial_stone: u32 = w.stone + w.stone_nodes.values().sum::<u32>();
    let initial_tools = w.rack.total() + w.equipped_tools();
    let initial_food = w.food_balance().total();

    // Place complete v0.2.0 Settlers IV economy (mines are placed dynamically once Geologist flags mountains).
    for kind in [
        2, 3, 4, 24, 24, 5, 24, 24, 9, 10, 7, 11, 12, 13, 14, 15, 16, 19, 21, 6, 8, 1, 1,
    ] {
        let p = w
            .terrain
            .keys()
            .filter(|&&p| w.can_place(p, kind))
            .min_by_key(|p| {
                if kind == 15 {
                    let mtn = *w
                        .deposits
                        .keys()
                        .min_by_key(|m| (hex_dist2(**m, IVec2::ZERO), m.x, m.y))
                        .unwrap();
                    (hex_dist2(**p, mtn), p.x, p.y)
                } else {
                    (hex_dist2(**p, IVec2::ZERO), p.x, p.y)
                }
            })
            .copied()
            .unwrap_or_else(|| panic!("no valid placement for kind {kind}"));
        w.place(p, kind);
    }

    let mut planted = 0u32;
    let mut reached_rank4 = false;
    let mut placed_mines = [false; 3]; // Coal (17), Iron (18), Gold (20)

    for step in 1..=144000 {
        let planting = w
            .workers
            .iter()
            .enumerate()
            .find_map(|(id, a)| matches!(a.job, Job::Plant(..)).then_some(id));

        if step % 40 == 1 && w.upgrades == 0 && w.available_boards() >= UPGRADE_COST {
            w.expand();
        }
        if step % 100 == 1 {
            for (idx, kind) in [(0, 17usize), (1, 18), (2, 20)] {
                if !placed_mines[idx]
                    && let Some(&p) = w
                        .terrain
                        .keys()
                        .filter(|&&p| w.can_place(p, kind))
                        .min_by_key(|p| (hex_dist2(**p, IVec2::ZERO), p.x, p.y))
                {
                    w.place(p, kind);
                    placed_mines[idx] = true;
                }
            }
        }

        w.tick(0.05);

        if planting.is_some_and(|id| w.workers[id].job == Job::Idle) {
            planted += 1;
        }

        // 1. Exact food conservation.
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

        // 2. Exact tool conservation.
        assert_eq!(
            w.rack.total() + w.equipped_tools(),
            initial_tools + w.tools_forged,
            "tool conservation violated at tick {step}"
        );

        // 3. Exact stone conservation.
        let stone_in_rocks: u32 = w.stone_nodes.values().sum();
        let carried_stone: u32 = w
            .sites
            .iter()
            .flat_map(|s| s.pending.iter().chain(s.batches.iter()))
            .filter(|b| matches!(b.job, Job::StoneReturn))
            .count() as u32
            + w.workers
                .iter()
                .map(|a| match a.job {
                    Job::StoneReturn => 1,
                    Job::Build(_) if a.carry_mat == Some(Mat::Stone) => 1,
                    Job::HaulDeliver(_, _, Good::Stone, n) => n,
                    _ => 0,
                })
                .sum::<u32>();
        let site_stone: u32 = w
            .sites
            .iter()
            .skip(2)
            .map(|s| {
                if s.delivered == s.cost().total() {
                    s.cost().stone
                } else if let Some(b) = s.builder {
                    s.cost().stone
                        - s.reserved_mats.stone
                        - u32::from(
                            matches!(w.workers[b].job, Job::Build(_))
                                && w.workers[b].carry_mat == Some(Mat::Stone),
                        )
                } else {
                    0
                }
            })
            .sum();
        assert_eq!(
            w.total_good(Good::Stone) + stone_in_rocks + carried_stone + site_stone,
            initial_stone,
            "stone conservation violated at tick {step}"
        );

        // 4. Exact timber conservation in half-log (board) units.
        let forest = (w.trees.len() + w.saplings.len()) as u32;
        let carried_logs: u32 = w
            .sites
            .iter()
            .flat_map(|s| s.pending.iter().chain(s.batches.iter()))
            .filter(|b| matches!(b.job, Job::Return | Job::Saw(_)))
            .count() as u32
            + w.workers
                .iter()
                .map(|a| match a.job {
                    Job::Return | Job::MillCarry(_) | Job::Saw(_) => 1,
                    Job::Build(_) if a.carry_mat == Some(Mat::Log) => 1,
                    Job::HaulDeliver(_, _, Good::Log, n) => n,
                    _ => 0,
                })
                .sum::<u32>();
        let carried_boards: u32 = w
            .workers
            .iter()
            .map(|a| match a.job {
                Job::Deliver(_) => LOAD,
                Job::Build(_) if a.carry_mat == Some(Mat::Board) => 1,
                Job::HaulDeliver(_, _, Good::Board, n) => n,
                _ => 0,
            })
            .sum();
        let (site_logs, site_boards): (u32, u32) =
            w.sites.iter().skip(2).fold((0, 0), |(sl, sb), s| {
                if s.delivered == s.cost().total() {
                    (sl + s.cost().logs, sb + s.cost().boards)
                } else if let Some(b) = s.builder {
                    let c_log = u32::from(
                        matches!(w.workers[b].job, Job::Build(_))
                            && w.workers[b].carry_mat == Some(Mat::Log),
                    );
                    let c_brd = u32::from(
                        matches!(w.workers[b].job, Job::Build(_))
                            && w.workers[b].carry_mat == Some(Mat::Board),
                    );
                    (
                        sl + s.cost().logs - s.reserved_mats.logs - c_log,
                        sb + s.cost().boards - s.reserved_mats.boards - c_brd,
                    )
                } else {
                    (sl, sb)
                }
            });
        let mill_output: u32 = w.sites.iter().map(|s| s.output).sum();
        let half_logs = 2
            * (forest + carried_logs + w.total_good(Good::Log) + site_logs + w.logs_burned)
            + w.total_good(Good::Board)
            + carried_boards
            + w.upgrades * UPGRADE_COST
            + mill_output
            + site_boards;
        assert_eq!(
            half_logs,
            2 * (initial_timber + planted),
            "timber conservation violated at tick {step}"
        );

        if w.rank().0 == 4 {
            reached_rank4 = true;
        }
    }

    println!(
        "  rank={} ({}) pop={} logs={} boards={} stone={} coal={} iron={} gold={} tools={} forged={} bread={} fish={} meat={} upgrades={} planted={planted}",
        w.rank().0,
        w.rank().1,
        w.population(),
        w.total_good(Good::Log),
        w.total_good(Good::Board),
        w.total_good(Good::Stone),
        w.total_good(Good::Coal),
        w.total_good(Good::Iron),
        w.total_good(Good::Gold),
        w.rack.total(),
        w.tools_forged,
        w.bread_baked,
        w.fish_caught,
        w.meat_produced,
        w.upgrades,
    );
    assert!(
        w.sites.iter().all(|s| s.is_built()),
        "all v0.2.0 sites must be built"
    );
    assert!(
        placed_mines.iter().all(|&p| p),
        "all 3 mine types must be prospected and placed"
    );
    assert!(
        w.tools_forged >= 2,
        "toolsmith must forge tools from iron + coal"
    );
    assert!(w.bread_baked >= 3, "bakery must bake bread");
    assert!(w.fish_caught >= 2, "fisherman must catch fish");
    assert!(w.meat_produced >= 2, "butcher must produce meat");
    assert!(w.iron_smelted >= 2, "iron smelter must smelt iron bars");
    assert!(w.gold_smelted >= 2, "gold smelter must smelt gold bars");
    assert!(reached_rank4, "village must reach Váruradalom (rank 4)");
}
