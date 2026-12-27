use super::*;
const GOLD: u32 = 0xf5c679;
const IVORY: u32 = 0xffefd1;
const MINT: u32 = 0xb3e3b8;
const RED_INK: u32 = 0xff9979;

fn tab(i: usize) -> Rect {
    Rect::new(12. + i as f32 * 51., 252., 50., 26.)
}
fn pitch(h: f32) -> f32 {
    ((h - 403.) / 17.).clamp(14., 21.)
}
fn row(i: usize, h: f32) -> Rect {
    Rect::new(12., 307. + pitch(h) * i as f32, 202., pitch(h))
}
fn auto(h: f32) -> Rect {
    Rect::new(12., row(16, h).y + 3., 202., 23.)
}

const GOODS: [(&str, Good); 17] = {
    use Good::*;
    [
        ("Rönk", Log),
        ("Deszka", Board),
        ("Kő", Stone),
        ("Gabona", Grain),
        ("Víz", Water),
        ("Liszt", Flour),
        ("Kenyér", Bread),
        ("Hal", Fish),
        ("Disznó", Pig),
        ("Hús", Meat),
        ("Szén", Coal),
        ("Vasérc", IronOre),
        ("Vasrúd", Iron),
        ("Aranyérc", GoldOre),
        ("Aranyrúd", Gold),
        ("Kard", Sword),
        ("Íj", Bow),
    ]
};
const STEPS: [i32; 4] = [-5, -1, 1, 5];
fn crew_button(k: usize, i: usize, h: f32) -> Rect {
    let r = row(7 + k, h);
    Rect::new(107. + 27. * i as f32, r.y, 25., r.h - 1.)
}
pub fn click(world: &mut World, page: &mut usize, m: Vec2, h: f32) {
    for i in 0..4 {
        if tab(i).contains(m) {
            *page = i;
            return;
        }
    }
    if *page == 3 && row(12, h).contains(m) {
        world.valley.pig_share = (world.valley.pig_share + 1) % 5;
        return;
    }
    if *page == 0 {
        for kit in [Kit::Spade, Kit::Hammer] {
            for (i, d) in STEPS.into_iter().enumerate() {
                if crew_button(kit as usize, i, h).contains(m) {
                    world.change_crew(kit, d);
                    return;
                }
            }
        }
    }
    if *page == 1 {
        for (i, (_, g)) in GOODS.into_iter().enumerate() {
            if row(i, h).contains(m) {
                world.rush = (world.rush != Some(g)).then_some(g);
            }
        }
    }
    if *page != 2 {
        return;
    }
    for (i, t) in Tool::ALL.into_iter().enumerate() {
        if row(i, h).contains(m) {
            world.priority = (world.priority != Some(t)).then_some(t);
            return;
        }
    }
    if auto(h).contains(m) {
        world.priority = None;
    }
}

pub fn free(w: &World) -> usize {
    w.workers
        .iter()
        .filter(|a| a.porter() && a.job == Job::Idle && a.order.is_none())
        .count()
}
pub fn carrying(w: &World) -> usize {
    w.workers
        .iter()
        .filter(|a| a.porter() && a.job != Job::Idle)
        .count()
}
pub fn draw(world: &World, page: usize, m: Vec2, h: f32, text: impl Fn(&str, f32, f32, u16, u32)) {
    for (i, title) in ["Munka", "Áruk", "Kovács", "Adatok"]
        .into_iter()
        .enumerate()
    {
        let r = tab(i);
        draw_rectangle(
            r.x,
            r.y,
            r.w,
            r.h,
            c(if i == page {
                0x53613d
            } else if r.contains(m) {
                0x374b40
            } else {
                0x203932
            }),
        );
        if i == page {
            draw_rectangle(r.x, r.y + r.h - 2., r.w, 2., c(GOLD));
        }
        text(
            title,
            r.x + 6.,
            r.y + 17.,
            13,
            if i == page { GOLD } else { IVORY },
        );
    }
    let count =
        |f: fn(Profession) -> bool| world.workers.iter().filter(|a| f(a.profession)).count();
    let line = |i: usize, label: &str, n: usize, col: u32| {
        let r = row(i, h);
        if i.is_multiple_of(2) {
            draw_rectangle(r.x, r.y, r.w, r.h, c(0x303825));
        }
        let y = r.y + r.h * 0.76;
        text(label, 17., y, 13, IVORY);
        text(&n.to_string(), 173., y, 13, col);
    };
    if page == 0 {
        text("MUNKAERŐ", 16., 298., 14, GOLD);

        let waiting = world
            .sites
            .iter()
            .filter(|s| {
                s.pending.is_some_and(|p| p.pickup.is_some())
                    || s.kind == 4 && s.output >= LOAD && s.porter.is_none()
            })
            .count();
        for (i, (name, n)) in [
            ("Népesség", world.population()),
            (
                "Lakóház",
                world
                    .sites
                    .iter()
                    .filter(|s| s.capacity() > 0 && s.is_built())
                    .count(),
            ),
            ("Érkező telepes", world.incoming() as usize),
            ("Közvetlen fuvar", world.direct_runs as usize),
            ("Szabad hordár", free(world)),
            ("Fuvarban", carrying(world)),
            ("Fuvarra váró hely", waiting),
            ("Ásós", count(|j| j == Profession::Crew(Kit::Spade))),
            ("Kalapácsos", count(|j| j == Profession::Crew(Kit::Hammer))),
            (
                "Favágó és erdész",
                count(|j| matches!(j, Profession::Specialist { kind: 2 | 3, .. })),
            ),
            (
                "Földműves",
                world.workers.iter().filter(|a| a.farmer()).count(),
            ),
            (
                "Fűrészmester",
                count(|j| matches!(j, Profession::Specialist { kind: 4, .. })),
            ),
            (
                "Kőfejtő és bányász",
                count(|j| {
                    matches!(
                        j,
                        Profession::Specialist {
                            kind: 5 | 17 | 18 | 20,
                            ..
                        }
                    )
                }),
            ),
            (
                "Őrség",
                world.sites.iter().map(|s| s.garrison as usize).sum(),
            ),
            ("Katonák", world.player_soldier_count()),
            (
                "Gabonafarm",
                world
                    .sites
                    .iter()
                    .filter(|s| s.kind == 1 && s.is_built())
                    .count(),
            ),
        ]
        .into_iter()
        .enumerate()
        {
            if (7..=8).contains(&i) {
                let k = i - 7;
                let kit = [Kit::Spade, Kit::Hammer][k];
                let r = row(i, h);
                let y = r.y + r.h * 0.73;
                text(name, 14., y, 12, IVORY);
                text(&format!("{n}/{}", world.crew_count(kit)), 78., y, 12, GOLD);
                for (j, d) in STEPS.into_iter().enumerate() {
                    let b = crew_button(k, j, h);
                    draw_rectangle(
                        b.x,
                        b.y,
                        b.w,
                        b.h,
                        c(if b.contains(m) { 0x766336 } else { 0x405441 }),
                    );
                    text(&format!("{d:+}"), b.x + 5., y, 12, IVORY);
                }
                continue;
            }
            line(
                i,
                name,
                n,
                if i == 6 && n > 0 {
                    RED_INK
                } else if i == 4 {
                    MINT
                } else {
                    GOLD
                },
            );
        }
        let y = row(16, h).y;
        text("Létszám / felvétellel együtt", 16., y + 14., 12, GOLD);
        text(
            &format!(
                "Szabad ásó {} · Kalapács {}",
                world.free_kits(Kit::Spade),
                world.free_kits(Kit::Hammer)
            ),
            16.,
            y + 33.,
            12,
            IVORY,
        );
    } else if page == 1 {
        text("FUVAR · KATTINTS AZ ÁRURA", 16., 298., 14, GOLD);
        for (i, (label, g)) in GOODS.into_iter().enumerate() {
            let selected = world.rush == Some(g);
            line(
                i,
                label,
                world.total_good(g) as usize,
                if selected { MINT } else { GOLD },
            );
            if selected {
                let r = row(i, h);
                text("ELSŐ", 122., r.y + r.h * 0.76, 12, MINT);
            }
        }
        let bal = world.food_balance();
        text(
            &format!(
                "Étel úton {} · Felhasznált {}",
                bal.in_transit, bal.mine_food
            ),
            15.,
            row(17, h).y + 18.,
            12,
            MINT,
        );
    } else if page == 3 {
        text("KÉSZLETEK · 5 PERC", 15., 298., 14, GOLD);
        let top = row(0, h).y + 4.;
        let bottom = row(7, h).y;
        draw_rectangle(12., top, 202., bottom - top, c(0x1d2c22));
        let hist = &world.valley.history;
        let ceiling = hist.iter().flatten().copied().max().unwrap_or(1).max(1) as f32;
        for (i, (label, col)) in [("Rönk", 0xf2935b), ("Deszka", 0xe8c369), ("Étel", MINT)]
            .into_iter()
            .enumerate()
        {
            let y = |v: u32| bottom - (bottom - top) * v as f32 / ceiling;
            for k in 1..hist.len() {
                let x = 14. + (60 - hist.len() + k) as f32 * 3.3;
                draw_line(x - 3.3, y(hist[k - 1][i]), x, y(hist[k][i]), 1.8, c(col));
            }
            line(7 + i, label, hist.back().map_or(0, |v| v[i]) as usize, col);
        }
        text("GABONA · KATTINTS AZ ARÁNYRA", 15., row(11, h).y, 11, GOLD);
        let share = world.valley.pig_share * 25;
        text(
            &format!("Malom {}% · Sertés {}%", 100 - share, share),
            15.,
            row(12, h).y + 13.,
            13,
            MINT,
        );
        line(14, "Kereskedések", world.valley.exports as usize, GOLD);
        line(15, "Hit · G áldás", world.valley.faith as usize, GOLD);
    } else {
        let need = Rack::needs(&world.sites);
        let supplied = world.rack.forecast(world.jobs());
        text("KOVÁCS", 16., 298., 14, GOLD);
        text("Készlet   Hiány", 119., 298., 13, IVORY);
        for (i, t) in Tool::ALL.into_iter().enumerate() {
            let r = row(i, h);
            let active = world.priority == Some(t);
            let bg = if active {
                0x60502a
            } else if r.contains(m) {
                0x43543b
            } else if i % 2 == 0 {
                0x303825
            } else {
                0x252e20
            };
            draw_rectangle(r.x, r.y, r.w, r.h, c(bg));
            if active {
                draw_rectangle(r.x, r.y, 3., r.h, c(GOLD));
            }
            let y = r.y + r.h * 0.76;
            text(t.name(), 18., y, 13, if active { GOLD } else { IVORY });
            text(&world.rack[t].to_string(), 136., y, 13, MINT);
            let deficit = need[t].saturating_sub(supplied[t]);
            text(
                &deficit.to_string(),
                187.,
                y,
                13,
                if deficit > 0 { RED_INK } else { 0x98a488 },
            );
        }
        let r = auto(h);
        draw_rectangle(r.x, r.y, r.w, r.h, c(0x29483f));
        text(
            "Automatikus sorrend",
            23.,
            r.y + 16.,
            13,
            if world.priority.is_none() {
                GOLD
            } else {
                IVORY
            },
        );
        text(
            "Kattints az elsőként kért eszközre.",
            13.,
            r.y + 41.,
            12,
            IVORY,
        );
    }
}

#[test]
fn crew_controls_adjust_only_the_selected_profession() {
    let mut world = World::settlement();
    let mut page = 0;
    for kit in [Kit::Spade, Kit::Hammer] {
        for (i, n) in [(3, 5), (2, 6), (1, 5), (0, 0)] {
            let r = crew_button(kit as usize, i, 720.);
            click(&mut world, &mut page, r.point() + r.size() * 0.5, 720.);
            assert_eq!(world.crew_count(kit), n);
            assert_eq!(world.free_kits(kit), 6 - n);
        }
    }
    world.depot_kits = [0, 0];
    world.change_crew(Kit::Spade, 5);
    assert_eq!(world.crew_count(Kit::Spade), 1);
    assert_eq!(world.crew_count(Kit::Hammer), 0);
}
