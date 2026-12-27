use super::*;
use crate::league::*;
const SIDE: f32 = 270.;
const GOLD: u32 = 0xf5c976;
const PAPER: u32 = 0xf7eed4;
const MUTE: u32 = 0xb3cac2;
const SPEED: [usize; 5] = [1, 2, 5, 10, 50];
#[derive(Clone, Copy)]
enum Pick {
    Worker(usize),
    Building(usize),
    Depot,
    Pile(IVec2),
}
enum Thing {
    Object(usize, f32),
    Site(usize, usize),
    Man(usize, usize),
    Stack(piles::Pile),
    Depot(usize),
    Soldier(usize),
}
pub struct View {
    league: League,
    current: usize,
    camera: Vec2,
    zoom: f32,
    pace: usize,
    paused: bool,
    pending: f32,
    pick: Option<Pick>,
    mini: Texture2D,
    drag: Option<Vec2>,
    compare: bool,
}
fn panel(r: Rect, fill: u32, edge: u32) {
    draw_rectangle(r.x, r.y, r.w, r.h, c(fill));
    draw_rectangle_lines(r.x, r.y, r.w, r.h, 1.6, c(edge));
}
fn tint(i: usize) -> Color {
    let col = c(COLORS[i]);
    Color::new(
        0.58 + 0.42 * col.r,
        0.58 + 0.42 * col.g,
        0.58 + 0.42 * col.b,
        1.,
    )
}
impl View {
    pub fn new(count: usize, preview: bool) -> Self {
        let mut league = League::new(count);
        let mut bytes = Vec::with_capacity(256 * 256 * 4);
        for y in LO..=HI {
            for x in LO..=HI {
                let p = ivec2(x, y);
                let col = match league.map.terrain[&p] {
                    1 => [55, 134, 168, 255],
                    7 | 8 => [138, 122, 89, 255],
                    _ if league.map.trees.contains(&p) => [60, 98, 63, 255],
                    _ => [140, 163, 86, 255],
                };
                bytes.extend(col);
            }
        }
        let mini = Texture2D::from_rgba8(256, 256, &bytes);
        if preview {
            let steps = if std::env::args().any(|a| a == "--compare") {
                9000
            } else {
                3600
            };
            for _ in 0..steps {
                league.tick();
            }
        }
        Self {
            league,
            current: 0,
            camera: HOMES[0].as_vec2(),
            zoom: 1.16,
            pace: 2,
            paused: preview,
            pending: 0.,
            pick: None,
            mini,
            drag: None,
            compare: std::env::args().any(|a| a == "--compare"),
        }
    }
    fn focus(&mut self, i: usize) {
        self.pick = None;
        self.current = i;
        self.camera = HOMES[i].as_vec2();
    }
    fn advance(&mut self, dt: f32) {
        if self.paused {
            return;
        }
        self.pending += dt * SPEED[self.pace] as f32;
        let recruits = self.league.towns[self.current].w.valley.recruits;
        let start = std::time::Instant::now();
        while self.pending >= 0.1 {
            self.league.tick();
            self.pending -= 0.1;
            if start.elapsed().as_millis() > 18 {
                self.pending = self.pending.min(1.);
                break;
            }
        }
        if recruits != self.league.towns[self.current].w.valley.recruits
            && matches!(self.pick, Some(Pick::Worker(_)))
        {
            self.pick = None;
        }
    }
    pub fn frame(&mut self, art: &Art<'_>, dt: f32) {
        let text = art.text;
        let (width, h) = (screen_width(), screen_height());
        let center = vec2((width + SIDE) * 0.5, h * 0.5 + 24.);
        let m: Vec2 = mouse_position().into();
        let click = is_mouse_button_pressed(MouseButton::Left);
        let mini = Rect::new(15., 61., SIDE - 30., (h * 0.21).clamp(104., 176.));
        let top = mini.y + mini.h + 41.;
        let n = self.league.towns.len();
        let pitch = ((h - top - 207.) / n as f32).clamp(25., 57.);
        let row = |i: usize| Rect::new(13., top + i as f32 * pitch, SIDE - 26., pitch - 3.);
        let speed_btn = |i: usize| Rect::new(SIDE + 13. + i as f32 * 46., h - 44., 43., 32.);
        let war = Rect::new(SIDE + 297., h - 44., 131., 32.);
        let exit = Rect::new(width - 127., h - 44., 115., 32.);
        let compare = Rect::new(SIDE + 438., h - 44., 142., 32.);
        if is_key_pressed(KeyCode::C) || click && width >= 990. && compare.contains(m) {
            self.compare = !self.compare;
        }
        let keys = [
            KeyCode::Key1,
            KeyCode::Key2,
            KeyCode::Key3,
            KeyCode::Key4,
            KeyCode::Key5,
            KeyCode::Key6,
            KeyCode::Key7,
            KeyCode::Key8,
        ];
        for (i, key) in keys.into_iter().enumerate().take(n) {
            if is_key_pressed(key) || click && row(i).contains(m) {
                self.focus(i);
            }
        }
        if is_key_pressed(KeyCode::Space) || click && speed_btn(0).contains(m) {
            self.paused = !self.paused;
        }
        if is_key_pressed(KeyCode::Tab) {
            self.pace = (self.pace + 1) % 5;
            self.paused = false;
        }
        for i in 0..5 {
            if click && speed_btn(i + 1).contains(m) {
                self.pace = i;
                self.paused = false;
            }
        }
        if is_key_pressed(KeyCode::P) || click && war.contains(m) {
            self.league.war = !self.league.war;
        }
        let held = |a, b| f32::from(is_key_down(a) || is_key_down(b));
        let motion = vec2(
            held(KeyCode::D, KeyCode::Right) - held(KeyCode::A, KeyCode::Left),
            held(KeyCode::S, KeyCode::Down) - held(KeyCode::W, KeyCode::Up),
        );
        self.camera += projection::direction(motion * dt * 510. / self.zoom);
        if is_mouse_button_down(MouseButton::Right) || is_mouse_button_down(MouseButton::Middle) {
            if let Some(last) = self.drag {
                self.camera -= projection::direction((m - last) / self.zoom);
            }
            self.drag = Some(m);
        } else {
            self.drag = None;
        }
        if is_mouse_button_down(MouseButton::Left) && mini.contains(m) {
            self.camera = (m - mini.point()) / mini.size() * 256. + Vec2::splat(LO as f32);
        }
        self.camera = self
            .camera
            .clamp(Vec2::splat(LO as f32), Vec2::splat(HI as f32));
        self.zoom = (self.zoom * 1.12f32.powf(mouse_wheel().1)).clamp(0.47, 2.4);
        self.advance(dt);
        let z = self.zoom;
        let origin = project(self.camera);
        let screen = |p: Vec2| center + (project(p) - origin) * z;
        clear_background(c(0x192f30));
        for x in [-64., 0., 64., 128.] {
            for y in [-64., 0., 64., 128.] {
                let off = vec2(x, y);
                let q = screen(off);
                if (q.x - center.x).abs() < width / 2. + 2380. * z
                    && (q.y - center.y).abs() < h / 2. + 850. * z
                {
                    art.fog
                        .draw_terrain(art.land, |p| screen(p + off), width, h);
                }
            }
        }
        let visible = |p: Vec2| p.x > SIDE - 96. && p.x < width + 96. && p.y > 0. && p.y < h + 150.;
        let mut scene = Vec::new();
        let mut hit = None;
        let mut distance = f32::MAX;
        let mut pick = |p: Vec2, r: f32, i: usize, obj| {
            let d = p.distance(m) / r;
            if d < 1. && d < distance {
                hit = Some((i, obj));
                distance = d;
            }
        };
        let cy = self.camera.y as i32;
        let dy = (h / (48. * z)) as i32 + 10;
        let dx = (width / (96. * z)) as i32 + 7;
        for y in (cy - dy).max(LO)..=(cy + dy).min(HI) {
            let cx = (self.camera.x + (self.camera.y - y as f32) * 0.5) as i32;
            for x in (cx - dx).max(LO)..=(cx + dx).min(HI) {
                let p = ivec2(x, y);
                let q = screen(p.as_vec2());
                if !visible(q) {
                    continue;
                }
                let map = &self.league.map;
                let r = hash(p);
                let obj = match map.terrain[&p] {
                    7 => Some((SPRITE_ROCKS, 43.)),
                    8 if r.is_multiple_of(2) => Some((SPRITE_ROCKS, 69.)),
                    _ if map.trees.contains(&p) => Some((
                        if r.is_multiple_of(3) {
                            SPRITE_OAK
                        } else {
                            SPRITE_PINE
                        },
                        58. + (r % 23) as f32,
                    )),
                    _ => map
                        .saplings
                        .get(&p)
                        .map(|age| (SPRITE_PINE, 16. + age / 4.)),
                };
                if let Some((id, size)) = obj {
                    scene.push((q, Thing::Object(id, size)));
                }
            }
        }
        for (i, t) in self.league.towns.iter().enumerate() {
            let w = &t.w;
            let base = screen(w.home.as_vec2());
            scene.push((base, Thing::Depot(i)));
            pick(base - Vec2::Y * 40. * z, 55. * z, i, Pick::Depot);
            for s in &w.piles {
                let q = screen(s.pos.as_vec2());
                scene.push((q, Thing::Stack(*s)));
                pick(q, 16. * z, i, Pick::Pile(s.pos));
            }
            for (j, s) in w.sites.iter().enumerate() {
                let q = screen(s.pos.as_vec2());
                if !visible(q) {
                    continue;
                }
                if let Some(field) = s.field {
                    for p in field {
                        tile(p, screen, 0.96, c(0x986237));
                        for k in -3..=3 {
                            let b = screen(p.as_vec2()) + vec2(k as f32 * 4., 4.) * z;
                            draw_line(b.x, b.y, b.x + 2. * z, b.y - 10. * z, 2.5 * z, c(0xe4b858));
                        }
                    }
                }
                scene.push((q, Thing::Site(i, j)));
                pick(
                    q - Vec2::Y * if s.is_built() { 32. * z } else { 6. * z },
                    43. * z,
                    i,
                    Pick::Building(j),
                );
            }
            for (j, a) in w.workers.iter().enumerate() {
                let mut q = screen(a.pos);
                if !visible(q) {
                    continue;
                }
                if matches!(a.job, Job::Dig(_) | Job::Hammer(_)) {
                    q += vec2(if a.station % 2 == 0 { -22. } else { 22. }, 16.) * z;
                } else if w.sites.iter().any(|s| s.pos == hex_round(a.pos))
                    || hex_round(a.pos) == w.home
                {
                    q.y += 17. * z;
                }
                scene.push((q, Thing::Man(i, j)));
                let d = q.distance(m + Vec2::Y * 12. * z);
                if d < 12. * z {
                    pick(q - Vec2::Y * 12. * z, 42. * z, i, Pick::Worker(j));
                }
            }
        }
        for (j, s) in self.league.map.soldiers.iter().enumerate() {
            scene.push((screen(s.pos), Thing::Soldier(j)));
        }
        if click && !self.compare && m.x > SIDE && m.y > 50. && m.y < h - 55. {
            self.pick = None;
            if let Some((i, selection)) = hit {
                self.current = i;
                self.pick = Some(selection);
            }
        }
        scene.sort_by(|a, b| a.0.y.total_cmp(&b.0.y));
        for (q, obj) in scene {
            if !visible(q) {
                continue;
            }
            match obj {
                Thing::Object(id, size) => {
                    draw_shadow(art.checker, q, size * 0.22, size * 0.09, z);
                    (art.sprite)(id, q + Vec2::Y * 9. * z, size * z, WHITE);
                }
                Thing::Depot(i) => {
                    draw_building_base(art.checker, q, 1.3, z);
                    (art.sprite)(0, q + Vec2::Y * 9. * z, 119. * z, tint(i));
                    let v = q - Vec2::Y * 87. * z;
                    panel(
                        Rect::new(v.x - 48., v.y - 20., 96., 25.),
                        0x1b2b26,
                        COLORS[i],
                    );
                    text(NAMES[i], v.x - 40., v.y - 3., 14, COLORS[i]);
                }
                Thing::Stack(stack) => {
                    draw_shadow(art.checker, q, 18., 6., z);
                    stocks::pile(q, stack, z);
                }
                Thing::Man(i, j) => {
                    let a = &self.league.towns[i].w.workers[j];
                    if i == self.current && matches!(self.pick,Some(Pick::Worker(k)) if k==j) {
                        draw_ellipse_lines(q.x, q.y, 13. * z, 6. * z, 0., 2., WHITE);
                    }
                    draw_worker(art.people, a, q, z, j, tint(i), Some(art.checker));
                }
                Thing::Site(i, j) => {
                    let s = &self.league.towns[i].w.sites[j];
                    if i == self.current && matches!(self.pick,Some(Pick::Building(k)) if k==j) {
                        draw_ellipse_lines(q.x, q.y, 55. * z, 23. * z, 0., 2., WHITE);
                    }
                    if s.is_built() {
                        draw_building_base(art.checker, q, 1.1, z);
                        (art.sprite)(
                            s.kind,
                            q + Vec2::Y * 9. * z,
                            if s.kind == 24 { 78. } else { 100. } * z,
                            tint(i),
                        );
                        if s.output > 0 {
                            stocks::boards(q + vec2(29., 13.) * z, s.output, z);
                        }
                    } else {
                        stocks::building_site(s, q, z);
                    }
                }
                Thing::Soldier(j) => {
                    let u = &self.league.map.soldiers[j];
                    draw_rig_char(
                        art.people,
                        (
                            if u.kind == SoldierKind::Archer { 7 } else { 6 },
                            (u.stride * 3.) as usize % 16,
                        ),
                        flat(u.facing).normalize_or_zero(),
                        q,
                        32. * z,
                        0.,
                        c(COLORS[u.faction as usize]),
                    );
                    draw_circle(q.x, q.y - 33. * z, 3. * z, c(COLORS[u.faction as usize]));
                }
            }
        }
        let t = &self.league.towns[self.current];
        let w = &t.w;
        let col = COLORS[self.current];
        panel(Rect::new(0., 0., SIDE, h), 0x172b27, 0x927748);
        panel(Rect::new(SIDE, 0., width - SIDE, 48.), 0x192d26, 0x80663d);
        text("FENYŐVÖLGY", 18., 28., 21, GOLD);
        text("MEGFIGYELŐ    /    256 × 256", 18., 47., 12, MUTE);
        draw_texture_ex(
            &self.mini,
            mini.x,
            mini.y,
            WHITE,
            DrawTextureParams {
                dest_size: Some(mini.size()),
                ..Default::default()
            },
        );
        let mp = |p: Vec2| mini.point() + (p - Vec2::splat(LO as f32)) / 256. * mini.size();
        for (i, t) in self.league.towns.iter().enumerate() {
            for s in &t.w.sites {
                let q = mp(s.pos.as_vec2());
                draw_circle(q.x, q.y, 1.5, c(COLORS[i]));
            }
            let q = mp(t.w.home.as_vec2());
            draw_circle(q.x, q.y, 5., BLACK);
            draw_circle(q.x, q.y, 4., c(COLORS[i]));
        }
        let q = mp(self.camera);
        let span = vec2((width - SIDE) / 48., h / 24.) * mini.size() / 256. / z;
        draw_rectangle_lines(
            q.x - span.x / 2.,
            q.y - span.y / 2.,
            span.x,
            span.y,
            1.5,
            WHITE,
        );
        text("FALU", 18., top - 12., 12, GOLD);
        text("FŐ     HÁZ    HAD", 147., top - 12., 12, GOLD);
        for (i, t) in self.league.towns.iter().enumerate() {
            let r = row(i);
            panel(
                r,
                if i == self.current {
                    0x345248
                } else {
                    0x203933
                },
                if i == self.current {
                    COLORS[i]
                } else {
                    0x40584b
                },
            );
            let y = r.y + if pitch >= 42. { 19. } else { r.h * 0.7 };
            text(&format!("{}   {}", i + 1, NAMES[i]), 22., y, 14, COLORS[i]);
            for (j, num) in [
                t.w.workers.len() + t.army,
                t.w.sites.iter().filter(|s| s.is_built()).count(),
                t.army,
            ]
            .iter()
            .enumerate()
            {
                text(&num.to_string(), 148. + 34. * j as f32, y, 14, PAPER);
            }
            if pitch < 42. && (t.hp == 0. || t.stalled >= 120.) {
                text(if t.hp == 0. { "×" } else { "!" }, 244., y, 14, GOLD);
            }
            if pitch >= 42. {
                let busy = t.w.sites.iter().filter(|s| !s.is_built()).count();
                let label = if t.hp == 0. {
                    "Elesett".into()
                } else if t.stalled >= 120. {
                    format!("Elakadás gyanúja · {:.0} mp", t.stalled)
                } else {
                    format!(
                        "Épül {}    Fa {}    Kő {}    Étel {}",
                        busy,
                        t.w.total_good(Good::Log),
                        t.w.total_good(Good::Stone),
                        t.w.total_edible_food()
                    )
                };
                text(
                    &label,
                    22.,
                    y + 17.,
                    12,
                    if t.stalled >= 120. { GOLD } else { MUTE },
                );
            }
        }
        let y = top + pitch * n as f32 + 14.;
        text("KIJELÖLÉS", 17., y, 12, GOLD);
        let (name, lines) = match self.pick {
            Some(Pick::Building(j)) => {
                let s = &w.sites[j];
                let state = if s.is_built() {
                    if s.paused {
                        "Szünet"
                    } else if s.busy() {
                        "Dolgozik"
                    } else {
                        "Készen áll"
                    }
                } else {
                    match s.construction {
                        Some(Construction::Hammering) => "Építés",
                        Some(Construction::Digging) => "Földmunka",
                        _ => "Előkészítés",
                    }
                };
                (
                    art.names[s.kind],
                    vec![
                        if s.is_built() {
                            state.to_string()
                        } else {
                            format!("{}   {:.0}%", state, s.phase_progress() * 100.)
                        },
                        format!("Anyag   {} / {}", s.delivered, s.cost().total()),
                        format!(
                            "Helyi készlet   {} db",
                            Good::ALL.iter().map(|g| s.stock.get(*g)).sum::<u32>()
                        ),
                    ],
                )
            }
            Some(Pick::Worker(j)) => {
                let a = &w.workers[j];
                (
                    a.profession.name(),
                    vec![
                        format!("Telepes   #{}", j + 1),
                        format!("Rakomány   {}", a.job.cargo_name().unwrap_or("–")),
                        if a.moving {
                            "Úton"
                        } else if a.job == Job::Idle {
                            "Várakozik"
                        } else {
                            "Dolgozik"
                        }
                        .into(),
                    ],
                )
            }
            Some(Pick::Pile(p)) => (
                "Készlethalom",
                w.piles
                    .iter()
                    .filter(|a| a.pos == p)
                    .map(|a| format!("{}   {} db", a.item.name(), a.count))
                    .collect(),
            ),
            _ => (
                NAMES[self.current],
                vec![
                    format!(
                        "Hordárok   {}    Szabad   {}",
                        w.workers.iter().filter(|a| a.porter()).count(),
                        economy_hud::free(w)
                    ),
                    format!(
                        "Vas   {}    Szén   {}    Arany   {}",
                        w.iron, w.coal, w.gold
                    ),
                    format!("Vár   {:.0}%    Újoncok   {}", t.hp / 5., t.sent),
                ],
            ),
        };
        text(name, 17., y + 26., 19, col);
        for (i, line) in lines.iter().take(3).enumerate() {
            text(line, 17., y + 49. + 20. * i as f32, 14, PAPER);
        }
        text("WASD   Mozgás     Görgő   Nagyítás", 16., h - 45., 13, MUTE);
        text("Tab   Sebesség     P   Háború", 16., h - 24., 13, MUTE);
        let secs = self.league.time() as u32;
        text(
            &format!(
                "{:02}  :  {:02}  :  {:02}",
                secs / 3600,
                secs / 60 % 60,
                secs % 60
            ),
            SIDE + 17.,
            30.,
            18,
            GOLD,
        );
        text(NAMES[self.current], SIDE + 170., 30., 18, col);
        for (i, (k, label, v)) in [
            (2, "Rönk", w.total_good(Good::Log)),
            (4, "Deszka", w.total_good(Good::Board)),
            (5, "Kő", w.total_good(Good::Stone)),
            (7, "Étel", w.total_edible_food()),
            (22, "Fegyver", w.swords + w.bows),
        ]
        .into_iter()
        .enumerate()
        {
            let x = SIDE + 306. + 117. * i as f32;
            if x + 108. > width {
                break;
            }
            (art.sprite)(k, vec2(x, 39.), 30., WHITE);
            text(&format!("{}  {}", label, v), x + 20., 30., 14, PAPER);
        }
        panel(
            Rect::new(SIDE, h - 55., width - SIDE, 55.),
            0x162923,
            0x80663d,
        );
        for (j, s) in ["II", "1×", "2×", "5×", "10×", "50×"].iter().enumerate() {
            let r = speed_btn(j);
            let active = if self.paused {
                j == 0
            } else {
                j == self.pace + 1
            };
            panel(
                r,
                if active { 0x69552d } else { 0x284138 },
                if active || r.contains(m) {
                    GOLD
                } else {
                    0x597057
                },
            );
            text(s, r.x + 10., r.y + 21., 14, PAPER);
        }
        panel(
            war,
            if self.league.war { 0x733727 } else { 0x284138 },
            0x88744d,
        );
        text(
            if self.league.war {
                "Háború   BE"
            } else {
                "Háború   KI"
            },
            war.x + 14.,
            war.y + 21.,
            14,
            PAPER,
        );
        if width >= 990. {
            panel(
                compare,
                if self.compare { 0x69552d } else { 0x294638 },
                0x998356,
            );
            text("C   Összevetés", compare.x + 15., compare.y + 21., 14, GOLD);
        }
        if self.compare {
            let bw = (width - SIDE - 32.).min(815.);
            let x = (width + SIDE - bw) / 2.;
            let bh = 140. + n as f32 * 36.;
            let y = (h - bh) / 2.;
            panel(Rect::new(x, y, bw, bh), 0x152a23, 0xcb9b57);
            text("Gazdasági összevetés", x + 17., y + 31., 20, GOLD);
            let col = |j: usize| x + 125. + (bw - 129.) / 8. * j as f32;
            text("Település", x + 17., y + 65., 13, MUTE);
            for (j, hdr) in [
                "Szabad", "Rönk", "Deszka", "Étel", "Kenyér", "Vas", "Fegyver", "Újonc",
            ]
            .into_iter()
            .enumerate()
            {
                text(hdr, col(j), y + 65., 12, MUTE);
            }
            for (i, t) in self.league.towns.iter().enumerate() {
                let w = &t.w;
                let yy = y + 92. + i as f32 * 36.;
                if i % 2 == 0 {
                    draw_rectangle(x + 4., yy - 20., bw - 8., 32., c(0x243b30));
                }
                text(NAMES[i], x + 17., yy, 15, COLORS[i]);
                for (j, v) in [
                    economy_hud::free(w) as u32,
                    w.total_good(Good::Log),
                    w.total_good(Good::Board),
                    w.total_edible_food(),
                    w.bread_baked,
                    w.iron_smelted,
                    w.swords_forged + w.bows_forged,
                    t.sent,
                ]
                .into_iter()
                .enumerate()
                {
                    text(
                        &v.to_string(),
                        col(j),
                        yy,
                        15,
                        if j < 4 { PAPER } else { GOLD },
                    );
                }
            }
            text(
                "Világos számok   pillanatnyi értékek",
                x + 17.,
                y + bh - 39.,
                13,
                PAPER,
            );
            text(
                "Arany számok   termelés és toborzás a kezdéstől",
                x + 17.,
                y + bh - 17.,
                13,
                GOLD,
            );
        }
        panel(exit, 0x294638, 0x998356);
        text("F9   Vissza", exit.x + 14., exit.y + 21., 14, GOLD);
    }
}
pub struct Art<'a> {
    pub sprite: &'a dyn Fn(usize, Vec2, f32, Color),
    pub text: &'a dyn Fn(&str, f32, f32, u16, u32),
    pub people: &'a Texture2D,
    pub checker: &'a Texture2D,
    pub fog: &'a ground::FogState,
    pub land: &'a Texture2D,
    pub names: &'a [&'a str],
}
