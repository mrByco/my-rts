mod audio;
mod civic;
mod combat;
mod economy_hud;
#[cfg(test)]
mod endurance;
mod equipment;
mod food;
mod ground;
mod housing;
mod league;
mod logistics;
mod music;
mod observer;
mod piles;
mod porter_demo;
mod projection;
use projection::{flat, project, unproject};
mod rival;
mod sim;
mod stocks;
use audio::{Soundscape, WorldSnap};
use macroquad::prelude::*;
use sim::*;
fn c(n: u32) -> Color {
    Color::from_hex(n)
}
// The six cell corners are centroids of the adjoining terrain triangles.
fn tile(cell: IVec2, screen: impl Fn(Vec2) -> Vec2, scale: f32, col: Color) {
    let center = cell.as_vec2();
    let p = screen(center);
    let corners = [
        ivec2(1, -2),
        ivec2(2, -1),
        ivec2(1, 1),
        ivec2(-1, 2),
        ivec2(-2, 1),
        ivec2(-1, -1),
    ]
    .map(|v| screen(center + v.as_vec2() / 3.).lerp(p, 1. - scale));
    for i in 0..6 {
        draw_triangle(p, corners[i], corners[(i + 1) % 6], col);
    }
}
fn building_at(world: &World, m: Vec2, z: f32, pos: impl Fn(IVec2) -> Vec2) -> Option<IVec2> {
    world
        .sites
        .iter()
        .map(|s| (s.pos, s.kind))
        .chain([(IVec2::ZERO, 0)])
        .filter(|&(p, k)| {
            let q = pos(p);
            let (width, height) = match k {
                0 => (118., 118.),
                24 => (76., 82.),
                25 => (91., 110.),
                26 => (110., 128.),
                _ => (98., 98.),
            };
            Rect::new(
                q.x - width * 0.5 * z,
                q.y - (height - 12.) * z,
                width * z,
                height * z,
            )
            .contains(m)
        })
        .map(|(p, _)| p)
        .max_by(|a, b| pos(*a).y.total_cmp(&pos(*b).y))
}
fn occluded_by_building(world: &World, feet_q: Vec2, z: f32, pos: impl Fn(IVec2) -> Vec2) -> bool {
    let body = feet_q - vec2(0., 13. * z);
    world
        .sites
        .iter()
        .filter(|s| s.is_built())
        .map(|s| s.pos)
        .chain([IVec2::ZERO])
        .any(|p| {
            let q = pos(p);
            if q.y <= feet_q.y {
                return false;
            }
            let width = if p == IVec2::ZERO { 114. } else { 94. };
            Rect::new(
                q.x - width * 0.48 * z,
                q.y - (width - 14.) * z,
                width * 0.96 * z,
                width * 0.92 * z,
            )
            .contains(body)
        })
}

const MINI_RADIUS: usize = 3 * N as usize;
fn mini_uv(p: Vec2) -> Vec2 {
    let span = (2 * N + 1) as f32;
    vec2((p.x + p.y * 0.5) / 1.5, p.y) / span + Vec2::splat(0.5)
}
fn mini_world(uv: Vec2) -> Vec2 {
    let p = (uv - Vec2::splat(0.5)) * (2 * N + 1) as f32;
    vec2(p.x * 1.5 - p.y * 0.5, p.y)
}
fn bake_minimap(world: &World, buf: &mut [u8], tex: &Texture2D) {
    let side = 2 * MINI_RADIUS + 1;
    for y in 0..side {
        for x in 0..side {
            let p = hex_round(mini_world(
                vec2(x as f32 + 0.5, y as f32 + 0.5) / side as f32,
            ));
            let (region, local) = world.rival_at(p).unwrap_or((world, p));
            let rgb: [u8; 3] = match region.terrain.get(&local).copied().unwrap_or(usize::MAX) {
                usize::MAX => [0x18, 0x24, 0x1d],
                1 => [0x4e, 0xa0, 0xb8],
                7 => [0x75, 0x79, 0x6a],
                8 => [0x58, 0x52, 0x4c],
                _ if region.trees.contains(&local) => [0x38, 0x63, 0x42],
                _ if region.saplings.contains_key(&local) => [0x61, 0x89, 0x4b],
                _ => [0x91, 0xaa, 0x58],
            };
            let idx = (y * side + x) * 4;
            buf[idx] = rgb[0];
            buf[idx + 1] = rgb[1];
            buf[idx + 2] = rgb[2];
            buf[idx + 3] = 255;
        }
    }
    tex.update_from_bytes(side as u32, side as u32, buf);
}

enum SceneItem {
    RivalWorker(usize, Vec2),
    Crates(Vec2, u32),
    Pile(Vec2, piles::Pile),
    Sprite {
        id: usize,
        pos: Vec2,
        size: f32,
        enemy: bool,
        alpha: f32,
        shadow: (f32, f32),
    },
    Worker {
        id: usize,
        feet: Vec2,
    },
    Logs {
        pos: Vec2,
        n: u32,
    },
    Boards {
        pos: Vec2,
        n: u32,
    },
    Food {
        pos: Vec2,
        n: u32,
    },
    Stone {
        pos: Vec2,
        n: u32,
    },
}

struct FallingTree {
    pos: IVec2,
    id: usize,
    size: f32,
    t: f32,
    dir: f32,
}

fn format_cost(cost: MatCost) -> String {
    let mut parts = Vec::new();
    if cost.logs > 0 {
        parts.push(format!("{} rönk", cost.logs));
    }
    if cost.boards > 0 {
        parts.push(format!("{} deszka", cost.boards));
    }
    if cost.stone > 0 {
        parts.push(format!("{} kő", cost.stone));
    }
    parts.join(" · ")
}

const SPRITE_PINE: usize = 33;
const SPRITE_OAK: usize = 34;
const SPRITE_ROCKS: usize = 35;

fn building_role(kind: usize) -> &'static str {
    match kind {
        0 => "Központi raktár · fa, kő, étel",
        1 => "Gabonát termel a raktárnak",
        24 => "Egyszeri 5 telepes",
        25 => "Egyszeri 10 telepes",
        26 => "Egyszeri 20 telepes",
        2 => "A rönköt hordár veszi át",
        3 => "Új fákat ültet (3 perc / fa)",
        4 => "1 rönk » 2 deszka",
        5 => "Sziklából követ bányászik",
        6 => "1 vasrúd + 1 szén » 2 szerszám",
        7 => "1 liszt + 1 víz » 3 kenyér",
        8 => "2 határőr · +12 mező határ",
        9 => "Folyóból 2 vizet merít",
        10 => "1 gabona » 2 liszt",
        11 => "Folyóból halat fog",
        12 => "1 gabona + 1 víz » 2 disznó",
        13 => "1 disznó » 2 hús",
        14 => "Helyi raktár · +32 tárhely",
        15 => "Felderíti a hegyi érceket",
        16 => "2 rönk » 2 szén",
        17 => "2 szén · kenyérrel 3 kör",
        18 => "2 vasérc · hússal 3 kör",
        19 => "1 vasérc + 1 szén » 2 vasrúd",
        20 => "2 aranyérc · hallal 3 kör",
        21 => "1 aranyérc + 1 szén » 2 aranyrúd",
        22 => "Kard (vas+szén) és Íj (fa+vas)",
        23 => "Kardos és íjász katonák képzése",
        27 => "T · Határkő a saját földeden",
        28 => "Vadhús az erdőből",
        29 => "2 kenyér » 1 arany",
        30 => "2 deszka » 2 vas hajón",
        31 => "2 gabona » 1 hit · G áldás",
        32 => "1 hal » 30 életerő",
        _ => "",
    }
}

fn building_note(kind: usize) -> &'static str {
    match kind {
        24..=26 => "Az új telepesek hordárok",
        6 => "Alapfelszereléssel indul",

        14 => "Hordárok automatán feltöltik",
        23 => "1 fegyver + 1 kész étel » katona",
        _ => "",
    }
}

fn draw_smoke(origin: Vec2, time: f32, z: f32, dark: bool) {
    for k in 0..3usize {
        let u = (time * 0.45 + k as f32 / 3.).fract();
        let px = origin.x + ((u * 4.5 + k as f32).sin() * 3.5 + u * 6.) * z;
        let py = origin.y - u * 26. * z;
        let r = (2.6 + u * 4.2) * z;
        let a = (1. - u) * 0.36;
        let col = if dark {
            Color::new(0.28, 0.26, 0.25, a)
        } else {
            Color::new(0.92, 0.90, 0.85, a)
        };
        draw_circle(px, py, r, col);
    }
}

fn dir8(screen_dir: Vec2) -> usize {
    if screen_dir.length_squared() < 1e-4 {
        return 2; // S (facing camera)
    }
    let ang = screen_dir.y.atan2(screen_dir.x);
    let idx = (ang / std::f32::consts::TAU * 8.).round() as i32;
    idx.rem_euclid(8) as usize
}

fn draw_rig_char(
    sheet: &Texture2D,
    (arch, frame): (usize, usize),
    screen_dir: Vec2,
    foot: Vec2,
    height: f32,
    rotation: f32,
    tint: Color,
) {
    let d = dir8(screen_dir);
    let row = arch * 8 + d;
    let src = Rect::new(
        (frame % 24) as f32 * 32. + 0.25,
        row as f32 * 34. + 0.25,
        31.5,
        33.5,
    );
    let w = height * (32. / 34.);
    draw_texture_ex(
        sheet,
        foot.x - w * 0.5,
        foot.y - height,
        tint,
        DrawTextureParams {
            dest_size: Some(vec2(w, height)),
            source: Some(src),
            rotation,
            ..Default::default()
        },
    );
}

fn draw_shadow(checker: &Texture2D, p: Vec2, rx: f32, ry: f32, z: f32) {
    ground::draw_dither_ellipse(
        checker,
        p + vec2(rx * 0.52, ry * 0.48) * z,
        rx * 1.25 * z,
        ry * 1.15 * z,
    );
}

fn draw_building_base(checker: &Texture2D, p: Vec2, scale: f32, z: f32) {
    // Settlers IV organic warm worn-earth yard + pebble accents + strong directional SE cast shadow!
    draw_ellipse(
        p.x,
        p.y + 3. * z,
        46. * scale * z,
        24. * scale * z,
        0.,
        Color::new(0.56, 0.42, 0.22, 0.42),
    );
    draw_ellipse(
        p.x,
        p.y + 2. * z,
        35. * scale * z,
        18. * scale * z,
        0.,
        Color::new(0.48, 0.35, 0.19, 0.56),
    );
    ground::draw_dither_ellipse(
        checker,
        p + vec2(21., 8.) * scale * z,
        39. * scale * z,
        18. * scale * z,
    );
    // Tight contact shadow directly under walls.
    draw_ellipse(
        p.x + 3. * z,
        p.y + 2. * z,
        28. * z * scale,
        12. * z * scale,
        0.,
        Color::new(0.06, 0.09, 0.04, 0.32),
    );
}

#[test]
fn minimap_round_trip() {
    for q in -N..=N {
        for r in -N..=N {
            let p = ivec2(q, r);
            assert_eq!(hex_round(mini_world(mini_uv(p.as_vec2()))), p);
        }
    }
}

#[test]
fn picking() {
    let mut world = World::new();
    let p = ivec2(-3, 1);
    world.place(p, 1);
    for z in [0.55, 1., 2.] {
        let pos = |v: IVec2| project(v.as_vec2()) * z;
        assert_eq!(
            building_at(&world, vec2(0., -50. * z), z, pos),
            Some(IVec2::ZERO)
        );
        assert_eq!(building_at(&world, pos(p), z, pos), Some(p));
        assert_eq!(building_at(&world, vec2(300., 300.), z, pos), None);
        // A settler passing directly behind the depot is detected as occluded (silhouette pass),
        // while a settler standing in front of the depot is not.
        assert!(occluded_by_building(&world, vec2(0., -18. * z), z, pos));
        assert!(!occluded_by_building(&world, vec2(0., 14. * z), z, pos));
    }
}
fn matte_sheet() -> Texture2D {
    let mut atlas = Image::from_file_with_format(
        include_bytes!("../assets/factions/magyar/people_sheet.png"),
        Some(ImageFormat::Png),
    )
    .unwrap();
    let porter = Image::from_file_with_format(
        include_bytes!("../porter-matte.png"),
        Some(ImageFormat::Png),
    )
    .unwrap();
    assert_eq!((porter.width, porter.height), (atlas.width, 8 * 34));
    let len = porter.bytes.len();
    atlas.bytes[5 * len..6 * len].copy_from_slice(&porter.bytes);
    let tex = Texture2D::from_image(&atlas);
    tex.set_filter(FilterMode::Linear);
    tex
}

fn config() -> Conf {
    Conf {
        window_title: "Fenyővölgy • 0.3.0".into(),
        window_width: 1280,
        window_height: 800,
        platform: macroquad::miniquad::conf::Platform {
            linux_x11_gl: if std::env::var("RTS_GL").as_deref() == Ok("glx") {
                macroquad::miniquad::conf::LinuxX11Gl::GLXWithEGLFallback
            } else {
                macroquad::miniquad::conf::LinuxX11Gl::EGLWithGLXFallback
            },
            ..Default::default()
        },
        ..Default::default()
    }
}
fn load_pixel_tex(bytes: &[u8]) -> Texture2D {
    let tex = Texture2D::from_file_with_format(bytes, Some(ImageFormat::Png));
    tex.set_filter(FilterMode::Nearest);
    tex
}

#[macroquad::main(config)]
async fn main() {
    let objects: [Texture2D; 27] = [
        load_pixel_tex(include_bytes!(
            "../assets/factions/magyar/buildings/depot.png"
        )),
        load_pixel_tex(include_bytes!(
            "../assets/factions/magyar/buildings/farm.png"
        )),
        load_pixel_tex(include_bytes!(
            "../assets/factions/magyar/buildings/lodge.png"
        )),
        load_pixel_tex(include_bytes!(
            "../assets/factions/magyar/buildings/forester.png"
        )),
        load_pixel_tex(include_bytes!(
            "../assets/factions/magyar/buildings/mill.png"
        )),
        load_pixel_tex(include_bytes!(
            "../assets/factions/magyar/buildings/quarry.png"
        )),
        load_pixel_tex(include_bytes!(
            "../assets/factions/magyar/buildings/smith.png"
        )),
        load_pixel_tex(include_bytes!(
            "../assets/factions/magyar/buildings/bakery.png"
        )),
        load_pixel_tex(include_bytes!(
            "../assets/factions/magyar/buildings/tower.png"
        )),
        load_pixel_tex(include_bytes!(
            "../assets/factions/magyar/buildings/waterworks.png"
        )),
        load_pixel_tex(include_bytes!(
            "../assets/factions/magyar/buildings/grainmill.png"
        )),
        load_pixel_tex(include_bytes!(
            "../assets/factions/magyar/buildings/fisherman.png"
        )),
        load_pixel_tex(include_bytes!(
            "../assets/factions/magyar/buildings/pigfarm.png"
        )),
        load_pixel_tex(include_bytes!(
            "../assets/factions/magyar/buildings/butcher.png"
        )),
        load_pixel_tex(include_bytes!(
            "../assets/factions/magyar/buildings/storage.png"
        )),
        load_pixel_tex(include_bytes!(
            "../assets/factions/magyar/buildings/geologist.png"
        )),
        load_pixel_tex(include_bytes!(
            "../assets/factions/magyar/buildings/charcoal.png"
        )),
        load_pixel_tex(include_bytes!(
            "../assets/factions/magyar/buildings/coalmine.png"
        )),
        load_pixel_tex(include_bytes!(
            "../assets/factions/magyar/buildings/ironmine.png"
        )),
        load_pixel_tex(include_bytes!(
            "../assets/factions/magyar/buildings/ironsmelter.png"
        )),
        load_pixel_tex(include_bytes!(
            "../assets/factions/magyar/buildings/goldmine.png"
        )),
        load_pixel_tex(include_bytes!(
            "../assets/factions/magyar/buildings/goldsmelter.png"
        )),
        load_pixel_tex(include_bytes!(
            "../assets/factions/magyar/buildings/weaponsmith.png"
        )),
        load_pixel_tex(include_bytes!(
            "../assets/factions/magyar/buildings/barracks.png"
        )),
        load_pixel_tex(include_bytes!("../assets/nature/pine.png")),
        load_pixel_tex(include_bytes!("../assets/nature/oak.png")),
        load_pixel_tex(include_bytes!("../assets/nature/rocks.png")),
    ];
    let houses = Texture2D::from_file_with_format(
        include_bytes!("../assets/factions/magyar/buildings/housing.png"),
        Some(ImageFormat::Png),
    );
    houses.set_filter(FilterMode::Linear);
    let houses_src = [
        Rect::new(109., 154., 512., 550.),
        Rect::new(813., 70., 537., 648.),
        Rect::new(1505., 7., 617., 717.),
    ];
    let mut civic_image = Image::from_file_with_format(
        include_bytes!("../assets/factions/magyar/buildings/civic.png"),
        Some(ImageFormat::Png),
    )
    .unwrap();
    // Reject the atlas's faint matte before linear filtering.
    for rgba in civic_image.get_image_data_mut() {
        rgba[3] = rgba[3].saturating_sub(210).saturating_mul(9);
    }
    let civic_atlas = Texture2D::from_image(&civic_image);
    civic_atlas.set_filter(FilterMode::Linear);
    let civic_src = [
        Rect::new(84., 19., 335., 455.),
        Rect::new(529., 77., 446., 379.),
        Rect::new(1052., 90., 449., 341.),
        Rect::new(35., 578., 436., 406.),
        Rect::new(585., 512., 338., 488.),
        Rect::new(1049., 557., 452., 414.),
    ];
    let sprite = |id: usize, p: Vec2, size: f32, tint: Color| {
        let (tex, source, aspect) = if (24..=26).contains(&id) {
            let rect = houses_src[id - 24];
            (&houses, Some(rect), rect.h / rect.w)
        } else if (27..=32).contains(&id) {
            let rect = civic_src[id - 27];
            (&civic_atlas, Some(rect), rect.h / rect.w)
        } else {
            let t = &objects[if id >= SPRITE_PINE { id - 9 } else { id }];
            (t, None, t.height() / t.width())
        };
        let h = size * aspect;
        draw_texture_ex(
            tex,
            (p.x - size * 0.5).round(),
            (p.y - h).round(),
            tint,
            DrawTextureParams {
                source,
                dest_size: Some(vec2(size, h)),
                ..Default::default()
            },
        );
    };
    let font = load_ttf_font("/usr/share/fonts/truetype/noto/NotoSans-Regular.ttf")
        .await
        .ok();
    let text = |s: &str, x, y, size, color| {
        draw_text_ex(
            s,
            x,
            y,
            TextParams {
                font: font.as_ref(),
                font_size: size,
                color: c(color),
                ..Default::default()
            },
        );
    };
    let landscape = ground::bake();
    if std::env::args().any(|a| a == "--porters") {
        let people_sheet = Texture2D::from_file_with_format(
            include_bytes!("../assets/factions/magyar/people_sheet.png"),
            Some(ImageFormat::Png),
        );
        people_sheet.set_filter(FilterMode::Linear);
        porter_demo::run(&landscape, &people_sheet, sprite, text).await;
        return;
    }
    let preview = std::env::args().any(|a| a == "--preview");
    let people_sheet = matte_sheet();
    let terrain = ground::FogState::fully_visible();
    let checker = ground::bake_checker_tex();
    let mut volume = 0.25f32;
    let mut previous = volume;
    let mut soundscape = Soundscape::load(preview).await;
    let count = if std::env::args().any(|a| a == "--eight") {
        8
    } else {
        4
    };
    let mut watching = std::env::args().any(|a| a == "--observe");
    let mut view: Option<observer::View> = None;
    let mut world = if preview
        && !std::env::args().any(|a| {
            matches!(
                a.as_str(),
                "--start" | "--digging" | "--hammering" | "--stats"
            )
        }) {
        World::settlement()
    } else {
        World::play()
    };
    let mini_side = 2 * MINI_RADIUS + 1;
    let mut mini_buf = vec![0u8; mini_side * mini_side * 4];
    let mini_tex = Texture2D::from_rgba8(mini_side as u16, mini_side as u16, &mini_buf);
    mini_tex.set_filter(FilterMode::Nearest);
    let mut mini_sig = (usize::MAX, usize::MAX, usize::MAX);
    let mut falling_trees: Vec<FallingTree> = Vec::new();
    let mut victory_shown = false;
    let mut victory_open = false;
    let mut speed = 1;
    let mut pan = Vec2::ZERO;
    let mut z = 1.25f32;
    let mut selected: Option<usize> = None;
    let mut selected_soldiers: Vec<UnitId> = Vec::new();
    let mut drag_start: Option<Vec2> = None;
    let mut moving_field: Option<usize> = None;
    let mut build = 0;
    let mut tab: usize = 0;
    let mut focus: Option<IVec2> = None;
    let mut page = if std::env::args().any(|a| a == "--history") {
        3
    } else if std::env::args().any(|a| a == "--tools") {
        2
    } else if std::env::args().any(|a| a == "--goods") {
        1
    } else {
        0
    };
    let mut stats = page != 0 || std::env::args().any(|a| a == "--stats");
    const SIDE: f32 = 226.;
    let names = [
        "Raktár",
        "Gabonafarm",
        "Favágóház",
        "Erdészház",
        "Fűrészmalom",
        "Kőfejtő",
        "Kovácsműhely",
        "Pékség",
        "Őrtorony",
        "Vízmű",
        "Gabonamalom",
        "Halászkunyhó",
        "Disznófarm",
        "Mészáros",
        "Kih. raktár",
        "Geológus",
        "Szénégető",
        "Szénbánya",
        "Vasbánya",
        "Vasolvasztó",
        "Aranybánya",
        "Aranyolvasztó",
        "Fegyverkovács",
        "Kaszárnya",
        "Kis ház",
        "Középház",
        "Nagy ház",
        "Határőrház",
        "Vadászház",
        "Vásártér",
        "Révkikötő",
        "Szentély",
        "Ispotály",
    ];
    let tab_names = ["Alap", "Élelem", "Bánya", "Véd."];
    let tabs: [&[usize]; 4] = [
        &[2, 3, 4, 5, 24, 25, 26, 27],
        &[1, 9, 10, 7, 11, 12, 13, 28],
        &[15, 16, 17, 18, 19, 20, 21, 6],
        &[14, 8, 22, 23, 29, 30, 31, 32],
    ];
    let tab_rect = |t: usize| Rect::new(12. + t as f32 * 51., 272., 49., 22.);
    let buttons = |i: usize| {
        Rect::new(
            12. + (i % 2) as f32 * 104.,
            300. + (i / 2) as f32 * 47.,
            98.,
            43.,
        )
    };
    let toggle = Rect::new(12., 212., 202., 32.);
    let mini = Rect::new(12., 46., 202., 156.);

    let mut last = Vec2::ZERO;
    let mut warmup = 3;
    let is_key_pressed = |key| !preview && macroquad::input::is_key_pressed(key);
    let is_key_down = |key| !preview && macroquad::input::is_key_down(key);
    soundscape.start_loops(volume);
    let mill = ivec2(3, 1);
    let housing_preview = preview && std::env::args().any(|a| a == "--housing");
    let services_preview = preview && std::env::args().any(|a| a == "--civic");
    let rival_preview = preview && std::env::args().any(|a| a == "--rival");
    if watching {
        speed = 0;
    } else if rival_preview {
        for _ in 0..5000 {
            world.tick(0.1);
        }
        z = 0.98;
        pan = -project(world.enemy.base_pos.as_vec2() + vec2(-3., 1.));
        speed = 0;
    } else if services_preview {
        for (kind, x, y) in [
            (27, -6, -2),
            (28, -7, 4),
            (29, -2, 9),
            (30, 9, 0),
            (31, 6, -5),
            (32, 4, 2),
        ] {
            let goal = ivec2(x, y);
            world.trees.retain(|p| hex_dist(*p, goal) > 2);
            let p = world
                .terrain
                .keys()
                .copied()
                .filter(|p| world.can_place(*p, kind))
                .min_by_key(|p| (hex_dist2(*p, goal), p.x, p.y))
                .unwrap();
            world.place(p, kind);
            let s = world.sites.last_mut().unwrap();
            s.delivered = s.cost().total();
        }
        speed = 0;
        tab = 3;
        z = 1.0;
    } else if housing_preview {
        for (kind, x) in [(24, -7), (25, -2), (26, 3)] {
            let target = ivec2(x, 5);
            world.trees.retain(|p| hex_dist(*p, target) > 3);
            let p = world
                .terrain
                .keys()
                .copied()
                .filter(|p| world.can_place(*p, kind))
                .min_by_key(|p| (hex_dist2(*p, target), p.x, p.y))
                .unwrap();
            world.place(p, kind);
            let s = world.sites.last_mut().unwrap();
            s.delivered = s.cost().total();
        }
        for _ in 0..145 {
            world.tick(0.05);
        }
        z = 1.5;
        pan = vec2(0., -50.);
        speed = 0;
    } else if preview && std::env::args().any(|a| a == "--start") {
        speed = 0;
    } else if preview {
        world.place(mill, 4);
        let digging = std::env::args().any(|a| a == "--digging");
        let hammering = std::env::args().any(|a| a == "--hammering");
        let hauling = std::env::args().any(|a| a == "--hauling");

        if digging || hammering {
            z = 2.2;
            pan = -project(mill.as_vec2()) * 0.55;
        }
        for _ in 0..3400 {
            world.tick(0.05);
            let ready = if digging || hammering {
                world.workers.iter().any(|w| {
                    w.timer > 1. && matches!(w.job,Job::Dig(_) if digging)
                        || matches!(w.job,Job::Hammer(i) if hammering && world.sites[i].phase_progress()>0.72)
                })
            } else if hauling {
                world.workers.iter().any(|w| {
                    matches!(w.job, Job::Deliver(_))
                        && (1.55..2.2).contains(&hex_world(w.pos).length())
                })
            } else {
                world.boards >= 2
            };
            if ready {
                break;
            }
        }
        speed = 0;
    }
    let observe_button = Rect::new(162., 10., 51., 26.);
    let art = observer::Art {
        sprite: &sprite,
        text: &text,
        people: &people_sheet,
        checker: &checker,
        fog: &terrain,
        land: &landscape,
        names: &names,
    };
    loop {
        let mouse: Vec2 = mouse_position().into();
        let pressed = !preview && is_mouse_button_pressed(MouseButton::Left);
        if is_key_pressed(KeyCode::F9)
            || (!watching && pressed && observe_button.contains(mouse))
            || (watching
                && (is_key_pressed(KeyCode::Escape)
                    || pressed
                        && Rect::new(screen_width() - 127., screen_height() - 44., 115., 32.)
                            .contains(mouse)))
        {
            watching = !watching;
            next_frame().await;
            continue;
        }
        if watching {
            soundscape.tick_music(get_frame_time().min(0.05), volume);
            let viewer = view.get_or_insert_with(|| observer::View::new(count, preview));
            viewer.frame(&art, get_frame_time().min(0.1));
            if preview {
                if warmup == 0 {
                    get_screen_data().export_png("observer.png");
                    break;
                }
                warmup -= 1;
            }
            next_frame().await;
            continue;
        }
        if preview && !rival_preview && !std::env::args().any(|a| a == "--start") {
            focus = Some(if housing_preview || services_preview {
                world.sites.last().unwrap().pos
            } else {
                mill
            });
        }
        let dt = get_frame_time().min(0.05);
        let time = get_time() as f32;
        let (w, h) = (screen_width(), screen_height());
        let center = vec2((w + SIDE) / 2., h / 2. + 18.);
        let m: Vec2 = mouse_position().into();
        let click = !preview && is_mouse_button_pressed(MouseButton::Left);
        let cancel = !preview && is_mouse_button_pressed(MouseButton::Right);
        let logistics = Rect::new(12., 622., 202., 32.);
        let focused_kind = focus.and_then(|p| {
            if p == IVec2::ZERO {
                Some(0)
            } else {
                world
                    .sites
                    .iter()
                    .find(|s| s.kind != 0 && s.pos == p && s.is_built())
                    .map(|s| s.kind)
            }
        });
        let action = click && !stats && build == 0 && logistics.contains(m) && h >= 710.;
        if action && focused_kind == Some(0) {
            if world.boards >= UPGRADE_COST && world.available_boards() >= UPGRADE_COST {
                world.expand();
                soundscape.play_place(volume);
            } else {
                soundscape.play_cancel(volume);
            }
        }
        if action
            && focused_kind == Some(1)
            && let Some(p) = focus
            && let Some(si) = world.sites.iter().position(|s| s.pos == p && s.kind == 1)
        {
            moving_field = if moving_field == Some(si) {
                None
            } else {
                Some(si)
            };
            build = 0;
            selected = None;
            selected_soldiers.clear();
            soundscape.play_click(volume);
        }
        if action && focused_kind == Some(23) {
            world.recruit_mode = world.recruit_mode.next();
            soundscape.play_click(volume);
        }
        if action && !selected_soldiers.is_empty() && focused_kind.is_none() {
            let mut demob = false;
            for uid in selected_soldiers.drain(..) {
                demob |= world.demobilize_soldier(uid);
            }
            if demob {
                soundscape.play_click(volume);
            }
        }
        if is_key_pressed(KeyCode::P) {
            world.enemy.raids_enabled = !world.enemy.raids_enabled;
            soundscape.play_click(volume);
        }
        let controls = Rect::new(w - 279., 0., 151., 34.);
        if is_key_pressed(KeyCode::M) || click && controls.contains(m) && m.x < w - 171. {
            volume = if volume > 0. {
                previous = volume;
                0.
            } else {
                previous
            };
        }
        if click && controls.contains(m) && m.x >= w - 171. {
            volume = (volume + if m.x < w - 150. { -0.05 } else { 0.05 }).clamp(0., 1.);
            soundscape.play_click(volume);
        }
        if is_key_pressed(KeyCode::N) {
            soundscape.next_track(volume);
            soundscape.play_click(volume);
        }
        if is_key_pressed(KeyCode::R) {
            world = World::play();
            mini_sig = (usize::MAX, usize::MAX, usize::MAX);
            falling_trees.clear();
            victory_shown = false;
            victory_open = false;
            focus = None;
            stats = false;
            pan = Vec2::ZERO;
            selected = None;
            build = 0;
            z = 1.25;
            speed = 1;
            soundscape.play_click(volume);
        }
        if is_key_pressed(KeyCode::Space) {
            speed = if speed == 0 { 1 } else { 0 };
            soundscape.play_click(volume);
        }
        if is_key_pressed(KeyCode::Tab) {
            speed = if speed == 3 { 1 } else { 3 };
            soundscape.play_click(volume);
        }
        let snap = WorldSnap::capture(&world);
        let prev_trees_count = world.trees.len();
        let prev_cut_targets: Vec<(IVec2, f32)> = world
            .workers
            .iter()
            .filter_map(|a| {
                if let Job::Cut(tp) = a.job {
                    Some((tp, if flat(a.facing).x < 0. { -1. } else { 1. }))
                } else {
                    None
                }
            })
            .collect();
        let recruits = world.valley.recruits;
        for _ in 0..speed {
            world.tick(dt)
        }
        if world.valley.recruits != recruits {
            selected = None;
        }
        if world.trees.len() < prev_trees_count {
            for (tp, fdir) in prev_cut_targets {
                if !world.trees.contains(&tp) {
                    let r = hash(tp);
                    let id = if r.is_multiple_of(3) {
                        SPRITE_OAK
                    } else {
                        SPRITE_PINE
                    };
                    let sz = (if id == SPRITE_OAK { 77. } else { 54. }) + (r % 21) as f32;
                    falling_trees.push(FallingTree {
                        pos: tp,
                        id,
                        size: sz,
                        t: 0.,
                        dir: fdir,
                    });
                }
            }
        }
        for ft in &mut falling_trees {
            ft.t += dt * speed.max(1) as f32;
        }
        falling_trees.retain(|ft| ft.t < 0.9);
        if (world.rank().0 == 4 || !world.enemy.alive) && !victory_shown {
            victory_shown = true;
            victory_open = true;
        }
        selected_soldiers.retain(|uid| {
            world
                .soldiers
                .iter()
                .any(|s| s.id == *uid && s.faction == PLAYER)
        });
        let key = |k| is_key_down(k) as i32 as f32;
        pan += vec2(
            key(KeyCode::A) - key(KeyCode::D),
            key(KeyCode::W) - key(KeyCode::S),
        ) * dt
            * 520.
            / z;
        if is_mouse_button_down(MouseButton::Middle) {
            pan += (m - last) / z
        }
        last = m;
        if click && toggle.contains(m) || is_key_pressed(KeyCode::I) {
            stats = !stats;
            soundscape.play_click(volume);
        }
        if is_mouse_button_down(MouseButton::Left) && mini.contains(m) {
            pan = -project(mini_world((m - mini.point()) / mini.size()));
        }
        let old = z;
        z = (z * 1.12f32
            .powf(mouse_wheel().1.signum() * if mouse_wheel().1 == 0. { 0. } else { 1. }))
        .clamp(0.55, 3.);
        pan += (m - center) * (1. / z - 1. / old);
        let camera = unproject(-pan);
        let cam_tile = camera.clamp(Vec2::splat(-N as f32), Vec2::splat(N as f32));
        if cam_tile != camera {
            pan = -project(cam_tile);
        }
        soundscape.tick_music(dt, volume);
        soundscape.update_volumes(volume, cam_tile);
        if speed > 0 {
            soundscape.step_world(dt, volume, cam_tile, &snap, &world);
        }
        let screen = |p: Vec2| center + (pan + project(p)) * z;
        let pos = |p: IVec2| screen(p.as_vec2());
        let pick = hex_round(unproject((m - center) / z - pan));
        let field = m.x > SIDE && m.y > 36.;
        if click && stats {
            economy_hud::click(&mut world, &mut page, m, h);
        }
        if click && !stats {
            for t in 0..4 {
                if tab_rect(t).contains(m) {
                    tab = t;
                    soundscape.play_click(volume);
                }
            }
        }
        let active_tab = tabs[tab];
        for (i, k) in [
            KeyCode::Key1,
            KeyCode::Key2,
            KeyCode::Key3,
            KeyCode::Key4,
            KeyCode::Key5,
            KeyCode::Key6,
            KeyCode::Key7,
            KeyCode::Key8,
        ]
        .into_iter()
        .enumerate()
        {
            if let Some(&kind) = active_tab.get(i)
                && (is_key_pressed(k) || click && !stats && buttons(i).contains(m))
            {
                focus = None;
                stats = false;
                build = if build == kind { 0 } else { kind };
                selected = None;
                soundscape.play_click(volume);
            }
        }
        if is_key_pressed(KeyCode::Escape) {
            victory_open = false;
            stats = false;
            focus = None;
            build = 0;
            moving_field = None;
            selected = None;
            selected_soldiers.clear();
            soundscape.play_cancel(volume);
        }
        if cancel {
            if moving_field.is_some() {
                moving_field = None;
                soundscape.play_cancel(volume);
            } else if build > 0 {
                build = 0;
                soundscape.play_cancel(volume);
            } else if field && !selected_soldiers.is_empty() {
                let target_enemy = world
                    .soldiers
                    .iter()
                    .filter(|s| s.faction == ENEMY)
                    .min_by_key(|s| (screen(s.pos) - vec2(0., 10. * z)).distance(m) as u32)
                    .filter(|s| (screen(s.pos) - vec2(0., 10. * z)).distance(m) < 28. * z.max(0.8))
                    .map(|s| s.id);
                let goal = unproject((m - center) / z - pan)
                    .clamp(Vec2::splat(-N as f32), Vec2::splat(N as f32));
                world.command_soldiers(&selected_soldiers, goal, target_enemy);
                soundscape.play_order(volume);
            } else if field && let Some(i) = selected {
                world.command(i, pick);
                soundscape.play_order(volume);
            }
        }
        if is_key_pressed(KeyCode::G) {
            world.bless();
        }
        if !stats
            && build == 0
            && let Some(i) = world
                .sites
                .iter()
                .position(|s| s.kind != 0 && Some(s.pos) == focus)
        {
            if is_key_pressed(KeyCode::T) && field {
                world.mark_area(i, pick);
            }
            if is_key_pressed(KeyCode::Delete) {
                if world.dismantle(i) {
                    focus = None;
                    moving_field = None;
                } else {
                    soundscape.play_cancel(volume);
                }
            }
        }
        if !stats
            && build == 0
            && let Some(p) = focus
            && let Some(s) = world.sites.iter_mut().find(|s| s.kind != 0 && s.pos == p)
        {
            if s.kind == 14 && is_key_pressed(KeyCode::L) {
                s.store_only = match s.store_only {
                    None => Some(Good::Log),
                    Some(Good::Log) => Some(Good::Board),
                    Some(Good::Board) => Some(Good::Stone),
                    Some(Good::Stone) => Some(Good::Grain),
                    Some(Good::Grain) => Some(Good::Bread),
                    Some(Good::Bread) => Some(Good::Fish),
                    Some(Good::Fish) => Some(Good::Meat),
                    _ => None,
                };
            }
            if is_key_pressed(KeyCode::U) {
                s.paused = !s.paused;
            }
            if is_key_pressed(KeyCode::B) {
                s.priority = !s.priority;
            }
        }
        let placing = build > 0 || moving_field.is_some();
        if click
            && field
            && let Some(si) = moving_field
        {
            if world.move_field(si, pick) {
                moving_field = None;
                soundscape.play_place(volume);
            } else {
                soundscape.play_cancel(volume);
            }
        } else if click && field && build > 0 {
            if world.can_place(pick, build) {
                world.place(pick, build);
                focus = Some(pick);
                build = 0;
                soundscape.play_place(volume);
            } else {
                soundscape.play_cancel(volume);
            }
        }
        let feet = |a: &Worker| {
            let q = screen(a.pos);
            let offset = world
                .sites
                .iter()
                .map(|s| s.pos)
                .chain([IVec2::ZERO])
                .map(|p| (1. - hex_world(a.pos - p.as_vec2()).length() / 1.5).max(0.))
                .fold(0., f32::max);
            let side = match a.job {
                Job::Dig(_) => [-22., 22., -42., 42., -62., 62.][a.station.min(5)],
                Job::Hammer(_) => [22., -22., 42., -42., 62., -62.][a.station.min(5)],
                _ => 0.,
            };
            q + vec2(side, 16.) * z * offset
        };
        let wp = |a: &Worker| feet(a) - vec2(0., 12. * z);
        if click && field && !placing {
            drag_start = Some(m);
            focus = None;
            selected = None;
            selected_soldiers.clear();
            let clicked_soldier = world
                .soldiers
                .iter()
                .filter(|s| s.faction == PLAYER)
                .min_by_key(|s| (screen(s.pos) - vec2(0., 10. * z)).distance(m) as u32)
                .filter(|s| (screen(s.pos) - vec2(0., 10. * z)).distance(m) < 26. * z.max(0.8))
                .map(|s| s.id);
            if let Some(uid) = clicked_soldier {
                selected_soldiers.push(uid);
                stats = false;
                soundscape.play_click(volume);
            } else {
                selected = world
                    .workers
                    .iter()
                    .enumerate()
                    .filter(|(_, a)| !matches!(a.job, Job::Saw(site) if a.pos==world.sites[site].pos.as_vec2()))
                    .min_by_key(|(_, a)| wp(a).distance(m) as u32)
                    .filter(|(_, a)| wp(a).distance(m) < 24. * z.max(0.8))
                    .map(|(i, _)| i);
                if selected.is_some() {
                    soundscape.play_click(volume);
                } else {
                    focus = building_at(&world, m, z, pos);
                    if focus.is_some() {
                        stats = false;
                        soundscape.play_click(volume);
                    }
                }
            }
        }
        if !preview
            && is_mouse_button_released(MouseButton::Left)
            && let Some(start) = drag_start.take()
            && start.distance(m) > 12.
        {
            let x0 = start.x.min(m.x);
            let x1 = start.x.max(m.x);
            let y0 = start.y.min(m.y);
            let y1 = start.y.max(m.y);
            let boxed: Vec<UnitId> = world
                .soldiers
                .iter()
                .filter(|s| {
                    if s.faction != PLAYER {
                        return false;
                    }
                    let sp = screen(s.pos) - vec2(0., 10. * z);
                    sp.x >= x0 && sp.x <= x1 && sp.y >= y0 && sp.y <= y1
                })
                .map(|s| s.id)
                .collect();
            if !boxed.is_empty() {
                selected_soldiers = boxed;
                selected = None;
                focus = None;
                stats = false;
                soundscape.play_click(volume);
            }
        }
        clear_background(c(0x244038));
        terrain.draw_terrain(&landscape, screen, w, h);
        let mut tree_shakes: Vec<(IVec2, f32)> = Vec::new();
        let mut rock_shakes: Vec<(IVec2, f32)> = Vec::new();
        for a in &world.workers {
            if let Job::Cut(tp) = a.job
                && !a.moving
                && a.timer > 0.
            {
                let u = (a.timer * 1.9).fract();
                if (0.55..0.80).contains(&u) {
                    let s = ((u - 0.55) * 45.).sin() * 2.2 * (1. - (u - 0.55) / 0.25) * z;
                    tree_shakes.push((tp, s));
                }
            } else if let Job::Quarry(_, _, rp) = a.job
                && !a.moving
                && a.timer > 0.
            {
                let u = (a.timer * 1.75).fract();
                if (0.52..0.76).contains(&u) {
                    let s = ((u - 0.52) * 48.).sin() * 1.8 * (1. - (u - 0.52) / 0.24) * z;
                    rock_shakes.push((rp, s));
                }
            }
        }
        let mut scene: Vec<(f32, SceneItem)> = Vec::with_capacity(256);
        for x in -N..=N {
            for y in -N..=N {
                let p = ivec2(x, y);
                let q = pos(p);
                if q.x < -110. * z || q.x > w + 110. * z || q.y < -40. * z || q.y > h + 150. * z {
                    continue;
                }
                let r = hash(p);
                let (region, local) = world.rival_at(p).unwrap_or((&world, p));
                let t = region.terrain[&local];
                if t == 1 {
                    for j in 0..3 {
                        let n = r.rotate_left(4 * j);
                        let v = q + flat(vec2(
                            (n % 97) as f32 / 100. - 0.5,
                            ((n >> 9) % 97) as f32 / 100. - 0.5,
                        )) * z;
                        let d = v + vec2((time * 1.4 + n as u16 as f32).sin() * 4. * z, 0.);
                        draw_line(
                            d.x,
                            d.y,
                            d.x + 10. * z,
                            d.y,
                            1.4 * z,
                            Color::new(0.58, 0.88, 0.83, 0.65),
                        );
                    }
                } else if t == 8 {
                    // Rocky mountain ridge sits seamlessly on the baked ochre-rock hillside in ground::bake().
                    let peak_scale = 0.88 + (r % 4) as f32 * 0.10;
                    if (p.x + p.y).rem_euclid(2) == 0 {
                        scene.push((
                            q.y,
                            SceneItem::Sprite {
                                enemy: false,
                                id: SPRITE_ROCKS,
                                pos: q + vec2(0., 8. * z),
                                size: 62. * peak_scale,
                                alpha: 1.,
                                shadow: (20. * peak_scale, 8.5 * peak_scale),
                            },
                        ));
                    }
                    if let Some(dep) = region.deposits.get(&local)
                        && dep.prospected
                        && dep.amount > 0
                    {
                        let flag_col = match dep.ore {
                            Some(OreKind::Coal) => 0x26262a,
                            Some(OreKind::Iron) => 0xc86a3b,
                            Some(OreKind::Gold) => 0xf6c93b,
                            None => 0x999999,
                        };
                        let base = q + vec2(0., -10. * z);
                        draw_line(
                            base.x,
                            base.y,
                            base.x,
                            base.y - 18. * z,
                            2.0 * z,
                            c(0x3a2414),
                        );
                        draw_triangle(
                            base + vec2(0., -18. * z),
                            base + vec2(12. * z, -14. * z),
                            base + vec2(0., -10. * z),
                            c(flag_col),
                        );
                    }
                } else if t == 7 {
                    let rem = region
                        .stone_nodes
                        .get(&local)
                        .copied()
                        .unwrap_or(STONE_PER_ROCK);
                    let scale = 0.58 + 0.42 * (rem as f32 / STONE_PER_ROCK as f32);
                    let shake_x = rock_shakes
                        .iter()
                        .find(|(rp, _)| *rp == p)
                        .map_or(0., |(_, s)| *s);
                    scene.push((
                        q.y,
                        SceneItem::Sprite {
                            enemy: false,
                            id: SPRITE_ROCKS,
                            pos: q + vec2(shake_x, 10. * z),
                            size: 67. * scale,
                            alpha: 1.,
                            shadow: (20. * scale, 8.5 * scale),
                        },
                    ));
                } else if let Some(age) = region.saplings.get(&local) {
                    let id = if r.is_multiple_of(3) {
                        SPRITE_OAK
                    } else {
                        SPRITE_PINE
                    };
                    let full = if id == SPRITE_OAK { 77. } else { 54. } + (r % 21) as f32;
                    let sz = 18. + (full - 18.) * age / if region.measured { 180. } else { GROW };
                    draw_ellipse(q.x, q.y + 4. * z, 13. * z, 6. * z, 0., c(0x86592f));
                    scene.push((
                        q.y,
                        SceneItem::Sprite {
                            enemy: false,
                            id,
                            pos: q + vec2(0., 10. * z),
                            size: sz,
                            alpha: 1.,
                            shadow: (sz * 0.19, sz * 0.08),
                        },
                    ));
                } else if region.trees.contains(&local) {
                    let id = if r.is_multiple_of(3) {
                        SPRITE_OAK
                    } else {
                        SPRITE_PINE
                    };
                    let sz = (if id == SPRITE_OAK { 77. } else { 54. }) + (r % 21) as f32;
                    let shake_x = tree_shakes
                        .iter()
                        .find(|(tp, _)| *tp == p)
                        .map_or(0., |(_, s)| *s);
                    scene.push((
                        q.y,
                        SceneItem::Sprite {
                            enemy: false,
                            id,
                            pos: q + vec2(shake_x, 10. * z),
                            size: sz,
                            alpha: 1.,
                            shadow: (sz * 0.22, sz * 0.09),
                        },
                    ));
                }
            }
        }
        let depot = pos(IVec2::ZERO);
        draw_building_base(&checker, depot - vec2(0., 4. * z), 1.32, z);
        scene.push((
            depot.y,
            SceneItem::Sprite {
                enemy: false,
                id: 0,
                pos: depot + vec2(0., 10. * z),
                size: 124.,
                alpha: 1.,
                shadow: (0., 0.),
            },
        ));
        for pile in &world.piles {
            let mut q = pos(pile.pos);
            if let piles::Item::Kit(k) = pile.item
                && (pile.pos == IVec2::ZERO || world.sites.iter().any(|s| s.pos == pile.pos))
            {
                q += vec2(if k == Kit::Spade { -36. } else { 36. }, 26.) * z;
            }
            scene.push((q.y, SceneItem::Pile(q, *pile)));
        }
        if world.logs > 0 {
            let p = depot + vec2(-52., 15.) * z;
            scene.push((
                p.y,
                SceneItem::Logs {
                    pos: p,
                    n: world.logs,
                },
            ));
        }
        if world.boards > 0 {
            let p = depot + vec2(53., 15.) * z;
            scene.push((
                p.y,
                SceneItem::Boards {
                    pos: p,
                    n: world.boards,
                },
            ));
        }
        if world.food > 0 {
            let p = depot + vec2(0., 31.) * z;
            scene.push((
                p.y,
                SceneItem::Food {
                    pos: p,
                    n: world.food,
                },
            ));
        }
        if world.stone > 0 {
            let p = depot + vec2(-38., 28.) * z;
            scene.push((
                p.y,
                SceneItem::Stone {
                    pos: p,
                    n: world.stone,
                },
            ));
        }
        for (town, offset) in std::iter::once((&world, IVec2::ZERO))
            .chain(world.rival.iter().map(|r| (&r.town, r.origin)))
        {
            let enemy = offset != IVec2::ZERO;
            for s in town.sites.iter().filter(|s| s.kind != 0) {
                let q = pos(s.pos + offset);
                if let Some(land) = s.field {
                    for v in land {
                        let v = v + offset;
                        let b = pos(v);
                        // Warm soil bed with soft border and plowed furrows.
                        tile(v, screen, 1.02, Color::new(0.45, 0.30, 0.16, 0.55));
                        tile(v, screen, 0.94, c(0x885832));
                        for j in 0..5 {
                            let dx = (j as f32 - 2.) * 8.;
                            let dy = 14. - dx.abs() / 3.;
                            let a = b + vec2(dx, -dy) * z;
                            draw_line(a.x, a.y, a.x, a.y + 2. * dy * z, 3.2 * z, c(0x9e6a3b));
                            if s.is_built() && s.equipped {
                                for k in 0..5 {
                                    let t = (k as f32 + 0.5) / 5.;
                                    let base = a + vec2(0., 2. * dy) * t * z;
                                    let n = hash(v).rotate_left(j * 5 + k * 3);
                                    let sway = (time * 1.7 + (n % 31) as f32 * 0.2).sin() * 1.4;
                                    let tip = base + vec2(1. + sway, -6.5 - (n % 4) as f32) * z;
                                    draw_line(base.x, base.y, tip.x, tip.y, 1.7 * z, c(0x9c822b));
                                    draw_ellipse(
                                        tip.x,
                                        tip.y,
                                        1.6 * z,
                                        3.2 * z,
                                        16.,
                                        c(if n.is_multiple_of(3) {
                                            0xebbf50
                                        } else {
                                            0xd49b2c
                                        }),
                                    );
                                }
                            }
                        }
                    }
                }
                if s.is_built() {
                    if let Some(job) = s.pending.filter(|t| t.pickup.is_some()) {
                        let lp = q + vec2(34., 14.) * z;
                        let n = (s.batches.len() + 1) as u32;
                        let obj = match job.job.output_good() {
                            Some(Good::Log) => SceneItem::Logs { pos: lp, n },
                            Some(Good::Stone | Good::IronOre | Good::Coal | Good::GoldOre) => {
                                SceneItem::Stone { pos: lp, n }
                            }
                            Some(g) if g.is_edible() => SceneItem::Food { pos: lp, n },
                            _ => SceneItem::Crates(lp, n),
                        };
                        scene.push((lp.y, obj));
                    }
                    draw_building_base(&checker, q - vec2(0., 4. * z), 1.12, z);
                    scene.push((
                        q.y,
                        SceneItem::Sprite {
                            enemy,
                            id: s.kind,
                            pos: q + vec2(0., 10. * z),
                            size: match s.kind {
                                8 => 98.,
                                24 => 76.,
                                25 => 91.,
                                26 => 110.,
                                _ => 104.,
                            },
                            alpha: 1.,
                            shadow: (0., 0.),
                        },
                    ));
                    if s.kind == 4 {
                        if s.output > 0 {
                            let bp = q + vec2(35., 15.) * z;
                            scene.push((
                                bp.y,
                                SceneItem::Boards {
                                    pos: bp,
                                    n: s.output,
                                },
                            ));
                        }
                        if let Some(id) = s.staff
                            && matches!(town.workers[id].job, Job::Saw(_))
                        {
                            let lp = q + vec2(-35., 15.) * z;
                            scene.push((lp.y, SceneItem::Logs { pos: lp, n: 1 }));
                        }
                    }
                } else {
                    stocks::building_site(s, q, z);
                    if s.delivered > 0 {
                        let lp = q + vec2(-30., 14.) * z;
                        scene.push((
                            lp.y,
                            SceneItem::Logs {
                                pos: lp,
                                n: s.delivered,
                            },
                        ));
                    }
                }
            }
            if enemy {
                for (id, a) in town.workers.iter().enumerate() {
                    let mut q = screen(a.pos + offset.as_vec2());
                    if town.sites.iter().any(|s| s.pos == hex_round(a.pos))
                        || hex_round(a.pos) == IVec2::ZERO
                    {
                        q.y += 17. * z;
                    }
                    scene.push((q.y, SceneItem::RivalWorker(id, q)));
                }
            }
        }
        if let Some(p) = focus {
            if let Some(center) = world.sites.iter().find(|s| s.pos == p).and_then(|s| s.area) {
                draw_circle_lines(pos(center).x, pos(center).y, 14. * z, 2., GOLD);
                draw_line(pos(center).x, pos(center).y, pos(p).x, pos(p).y, 1.5, GOLD);
            }
            let q = pos(p);
            draw_ellipse_lines(q.x, q.y, 63. * z, 26. * z, 0., 3., c(0xffdf77));
        }
        for v in &world.valley.voyages {
            let q = screen(v.location());
            draw_ellipse(q.x, q.y, 15. * z, 6. * z, 0., c(0x592f18));
            draw_line(q.x, q.y, q.x, q.y - 24. * z, 2. * z, c(0x57391f));
            draw_triangle(
                q - vec2(0., 23.) * z,
                q - vec2(0., 6.) * z,
                q + vec2(13., -6.) * z,
                c(0xffdf96),
            );
        }
        for (i, a) in world.workers.iter().enumerate() {
            if matches!(a.job, Job::Saw(site) if a.pos==world.sites[site].pos.as_vec2()) {
                continue;
            }
            let q = feet(a);
            scene.push((q.y, SceneItem::Worker { id: i, feet: q }));
        }
        scene.sort_by(|a, b| a.0.total_cmp(&b.0));
        for (_, item) in &scene {
            match *item {
                SceneItem::Sprite {
                    enemy,
                    id,
                    pos: p,
                    size: sz,
                    alpha,
                    shadow: (rx, ry),
                } => {
                    if rx > 0. {
                        draw_shadow(&checker, p - vec2(0., 6. * z), rx, ry, z);
                    }
                    sprite(
                        id,
                        p,
                        sz * z,
                        if enemy {
                            Color::new(1., 0.66, 0.61, alpha)
                        } else {
                            Color::new(1., 1., 1., alpha)
                        },
                    );
                }
                SceneItem::Pile(p, stack) => {
                    draw_shadow(&checker, p, 18., 6., z);
                    stocks::pile(p, stack, z);
                }
                SceneItem::Crates(p, n) => {
                    for i in 0..n {
                        let b = p + vec2((i % 2) as f32 * 10., -((i / 2) as f32) * 9.) * z;
                        draw_rectangle(b.x, b.y - 10. * z, 10. * z, 10. * z, c(0xad6d34));
                        draw_rectangle_lines(
                            b.x,
                            b.y - 10. * z,
                            10. * z,
                            10. * z,
                            1.5 * z,
                            c(0x56301b),
                        );
                        draw_line(b.x, b.y, b.x + 9. * z, b.y - 9. * z, z, c(0xeeb96c));
                    }
                }
                SceneItem::Logs { pos: p, n } => stocks::logs(p, n, z),
                SceneItem::Boards { pos: p, n } => stocks::boards(p, n, z),
                SceneItem::Food { pos: p, n } => stocks::food(p, n, z),
                SceneItem::Stone { pos: p, n } => stocks::stone(p, n, z),
                SceneItem::RivalWorker(i, q) => {
                    let a = &world.rival.as_ref().unwrap().town.workers[i];
                    draw_worker(
                        &people_sheet,
                        a,
                        q,
                        z,
                        i,
                        Color::new(1., 0.63, 0.56, 1.),
                        Some(&checker),
                    );
                }
                SceneItem::Worker { id: i, feet: q } => {
                    let a = &world.workers[i];
                    if selected == Some(i) {
                        draw_ellipse_lines(q.x, q.y, 14. * z, 6. * z, 0., 2.2, c(0xffed86));
                        if let Some(v) = a.order {
                            let b = pos(v);
                            draw_circle_lines(b.x, b.y, 10., 2., WHITE)
                        }
                    }
                    draw_worker(&people_sheet, a, q, z, i, WHITE, Some(&checker));
                    if let Job::Plant(_, target) = a.job {
                        let v = pos(target);
                        draw_ellipse_lines(v.x, v.y, 15. * z, 7. * z, 0., 2., LIME);
                    }
                }
            }
        }
        // Falling trees animation (smooth tip-over + leafy dust puff on landing).
        for ft in &falling_trees {
            let q = pos(ft.pos) + vec2(0., 10. * z);
            let tex = &objects[ft.id - 3];
            let tw = ft.size * z;
            let th = tw * tex.height() / tex.width();
            let u = (ft.t / 0.62).clamp(0., 1.);
            let angle = ft.dir * (u * u) * 1.42;
            let fade = if ft.t > 0.62 {
                (1. - (ft.t - 0.62) / 0.28).clamp(0., 1.)
            } else {
                1.
            };
            draw_texture_ex(
                tex,
                q.x - tw * 0.5,
                q.y - th,
                Color::new(1., 1., 1., fade),
                DrawTextureParams {
                    dest_size: Some(vec2(tw, th)),
                    rotation: angle,
                    pivot: Some(q),
                    ..Default::default()
                },
            );
            if ft.t > 0.55 {
                let dt_land = ((ft.t - 0.55) / 0.35).clamp(0., 1.);
                let dust_pos = q + vec2(ft.dir * th * 0.55, -2. * z);
                draw_particles(dust_pos, ft.dir, dt_land, z, [0x4c7a34, 0x8a6b42], 14.);
            }
        }
        // Silhouette pass: settlers walking behind buildings stay smoothly visible as translucent ghosts.
        for (i, a) in world.workers.iter().enumerate() {
            if matches!(a.job, Job::Saw(site) if a.pos==world.sites[site].pos.as_vec2()) {
                continue;
            }
            let q = feet(a);
            if occluded_by_building(&world, q, z, pos) {
                let alpha = if selected == Some(i) { 0.72 } else { 0.44 };
                draw_ellipse_lines(
                    q.x,
                    q.y,
                    12. * z,
                    5. * z,
                    0.,
                    1.6,
                    Color::new(1., 0.92, 0.58, alpha + 0.15),
                );
                draw_worker(
                    &people_sheet,
                    a,
                    q,
                    z,
                    i,
                    Color::new(1., 0.97, 0.88, alpha),
                    None,
                );
            }
        }
        let badge = |q: Vec2, label: &str, color| {
            let width = label.chars().count() as f32 * 7.6 + 16.;
            let bx = q.x - width / 2.;
            let by = q.y - 16.;
            draw_rectangle(bx, by, width, 22., Color::new(0.08, 0.19, 0.16, 0.90));
            draw_rectangle_lines(bx, by, width, 22., 1., Color::new(0.68, 0.53, 0.29, 0.75));
            text(label, bx + 8., q.y, 14, color);
        };

        for pile in &world.piles {
            let p = pos(pile.pos);
            if (m - p).length() < 24. * z && field {
                badge(
                    p - vec2(0., 32. * z),
                    &format!("{} × {}", pile.item.name(), pile.count),
                    0xffdd94,
                );
            }
        }
        for s in world.sites.iter().filter(|s| s.kind != 0) {
            let q = pos(s.pos);
            if !s.is_built() {
                let label = match s.construction {
                    Some(Construction::Digging) => {
                        format!("Földmunka  {:.0}%", s.phase_progress() * 100.)
                    }
                    Some(Construction::Hammering) => {
                        format!("Építés  {:.0}%", s.phase_progress() * 100.)
                    }
                    Some(Construction::NeedsDigging) => "Ásósra vár".to_string(),
                    Some(Construction::Level) if s.delivered == s.cost().total() => {
                        "Építőre vár".to_string()
                    }
                    _ => format!("Anyag  {} / {}", s.delivered, s.cost().total()),
                };
                badge(q - vec2(0., 74. * z), &label, 0xffefd1);
                continue;
            }
            // Active building ambient animations (waterwheel, sawdust, forge embers, bakery & farmhouse smoke).
            if s.kind == 1 && s.equipped {
                draw_smoke(
                    q + vec2(4., -78.) * z,
                    time + s.pos.x as f32 * 0.3,
                    z,
                    false,
                );
            } else if s.kind == 4
                && let Some(id) = s.staff
                && let Job::Saw(_) = world.workers[id].job
            {
                // Rotating wooden waterwheel spokes + rising golden sawdust spray.
                let wc = q + vec2(-27., -19.) * z;
                let r = 13. * z;
                for spoke in 0..4 {
                    let ang = time * 3.8 + spoke as f32 * std::f32::consts::FRAC_PI_4;
                    let dv = vec2(ang.cos() * r * 0.72, ang.sin() * r);
                    draw_line(
                        wc.x - dv.x,
                        wc.y - dv.y,
                        wc.x + dv.x,
                        wc.y + dv.y,
                        1.8 * z,
                        c(0x4c2c16),
                    );
                }
                draw_particles(
                    q + vec2(3., -16.) * z,
                    1.,
                    (time * 2.2).fract(),
                    z,
                    [0xf5d287, 0xd49a4e],
                    11.,
                );
                draw_rectangle(q.x - 24. * z, q.y - 93. * z, 48. * z, 5. * z, c(0x51331b));
                draw_rectangle(
                    q.x - 24. * z,
                    q.y - 93. * z,
                    12. * z * world.workers[id].timer,
                    5. * z,
                    GOLD,
                );
            } else if s.kind == 6
                && let Some(id) = s.staff
                && let Job::Forge(_) = world.workers[id].job
            {
                let glow = 0.30 + (time * 9.0).sin().abs() * 0.25;
                draw_circle(
                    q.x - 10. * z,
                    q.y - 25. * z,
                    9. * z,
                    Color::new(1.0, 0.55, 0.14, glow),
                );
                draw_smoke(q + vec2(-18., -84.) * z, time * 1.4, z, true);
                draw_particles(
                    q + vec2(4., -14.) * z,
                    1.,
                    (time * 2.4).fract(),
                    z,
                    [0xffdf6b, 0xff7b29],
                    11.,
                );
                draw_rectangle(q.x - 24. * z, q.y - 93. * z, 48. * z, 5. * z, c(0x51331b));
                draw_rectangle(
                    q.x - 24. * z,
                    q.y - 93. * z,
                    (48. * world.workers[id].timer / if world.measured { 16. } else { 4.5 })
                        .min(48.)
                        * z,
                    5. * z,
                    c(0xff9b42),
                );
            } else if s.kind == 7
                && let Some(id) = s.staff
                && let Job::Bake(_) = world.workers[id].job
            {
                let glow = 0.28 + (time * 7.5).sin().abs() * 0.22;
                draw_circle(
                    q.x - 32. * z,
                    q.y - 24. * z,
                    8.5 * z,
                    Color::new(1.0, 0.58, 0.16, glow),
                );
                draw_smoke(q + vec2(-29., -68.) * z, time * 1.2, z, false);
                draw_rectangle(q.x - 24. * z, q.y - 93. * z, 48. * z, 5. * z, c(0x51331b));
                draw_rectangle(
                    q.x - 24. * z,
                    q.y - 93. * z,
                    (48. * world.workers[id].timer / if world.measured { 15. } else { 4.0 })
                        .min(48.)
                        * z,
                    5. * z,
                    GOLD,
                );
            }
            if s.arrived < s.capacity() {
                badge(
                    q - vec2(0., 126. * z),
                    &format!("Telepesek {}/{}", s.arrived, s.capacity()),
                    0xffdd94,
                );
            }
        }
        for (i, a) in world.workers.iter().enumerate() {
            if matches!(a.job, Job::Saw(site) if a.pos==world.sites[site].pos.as_vec2()) {
                continue;
            }
            let q = feet(a);
            let (label, badge_color) = {
                (
                    match a.job {
                        _ if a.order.is_some() => "Mozgás",
                        _ if a.pickup.is_some() => "Áruért megy",
                        Job::Explore(..) => "Határt jelöl",
                        Job::Hunt(..) => "Vadászik",
                        Job::Equip(_) => "Eszközért megy",
                        Job::Lodge(_, tool) => tool.name(),
                        _ if a.job.freight() => a.job.cargo_name().unwrap_or("Alapanyagért"),
                        Job::Nursery(..) => "Csemetéért",
                        Job::Plant(..) if a.timer > 0. => "Ültet",
                        Job::Plant(..) => "Erdész",
                        Job::Cut(_) if a.timer > 0. => "Fát vág",
                        Job::Cut(_) => "Favágó",
                        Job::Build(_) => "Anyagot visz",
                        Job::Dig(_) => "Ásós",
                        Job::Hammer(_) => "Kalapácsos",
                        Job::Enlist(_) => "Kaszárnyába tart",
                        Job::PickKit(Kit::Spade, _) => "Ásóért megy",
                        Job::PickKit(Kit::Hammer, _) => "Kalapácsért megy",
                        Job::Return => "Rönköt visz",
                        Job::Fetch(_) => "Építőanyagért",
                        Job::Idle if !a.porter() => a.profession.name(),
                        Job::Idle => "Szabad hordár",
                        Job::Farm(_) => "Földműves",
                        Job::GrainDelivery(_) => "Gabonát visz",
                        Job::Harvest(_) => "Betakarítás",

                        Job::MillFetch(_) | Job::Saw(_) => "Fűrészmester",
                        Job::Collect(_) => "Hordár",
                        Job::MillCarry(_) => "Rönköt visz",
                        Job::Deliver(_) => "Deszkát visz",
                        Job::Quarry(..) if a.timer > 0. => "Követ fejt",
                        Job::Quarry(..) => "Kőfejtő",
                        Job::StoneReturn => "Követ visz",
                        Job::SmithFetch(_) | Job::SmithCarry(_) => "Kovács",
                        Job::Forge(_) => "Kovácsol",
                        Job::ToolDeliver(..) => "Szerszámot visz",
                        Job::BakeFetch(_) | Job::BakeCarry(_) => "Pék",
                        Job::Bake(_) => "Kenyeret süt",
                        Job::BreadDeliver(_) => "Kenyeret visz",
                        Job::WaterDraw(..) => "Vizet merít",
                        Job::WaterDeliver(..) => "Vizet visz",
                        Job::GrainMillFetch(_) | Job::GrainMillCarry(_) => "Molnár",
                        Job::Grind(_) => "Őröl",
                        Job::FlourDeliver(_) => "Lisztet visz",
                        Job::Fish(..) => "Halászik",
                        Job::FishDeliver(..) => "Halat visz",
                        Job::PigFetch(_) | Job::PigCarry(_) | Job::RaisePig(_) => "Kondás",
                        Job::PigDeliver(_) => "Disznót visz",
                        Job::ButcherFetch(_) | Job::ButcherCarry(_) | Job::Butcher(_) => "Mészáros",
                        Job::MeatDeliver(_) => "Húst visz",
                        Job::HaulFetch(..) | Job::HaulDeliver(..) => "Hordár",
                        Job::Prospect(..) => "Geológus",
                        Job::CharcoalFetch(_) | Job::CharcoalCarry(_) | Job::BurnCharcoal(_) => {
                            "Szénégető"
                        }
                        Job::CoalDeliver(_) => "Szenet visz",
                        Job::MineWork(..) => "Bányász",
                        Job::MineDeliver(..) => "Ércet visz",
                        Job::SmeltFetch(..) | Job::SmeltCarry(..) | Job::Smelt(..) => "Kohász",
                        Job::BarDeliver(..) => "Fémrudat visz",
                        Job::WeaponFetch(..) | Job::WeaponCarry(..) | Job::ForgeWeapon(..) => {
                            "Fegyverkovács"
                        }
                        Job::WeaponDeliver(..) => "Fegyvert visz",
                        Job::Garrison(_) | Job::Patrol(..) => "Határőr",
                    },
                    0xb7f3b4,
                )
            };
            if selected == Some(i)
                || matches!(a.job, Job::Plant(..) | Job::Nursery(..))
                || wp(a).distance(m) < 20.
            {
                badge(q - vec2(0., 36. * z), label, badge_color)
            }
        }
        // Settlers IV stone boundary markers (Határkövek) with faction-colored caps.
        if world.territory_rules {
            for y in -N..=N {
                for x in -N..=N {
                    if (x + y).rem_euclid(2) != 0 {
                        continue;
                    }
                    let p = ivec2(x, y);
                    let Some(owner) = world.owner_at(p) else {
                        continue;
                    };
                    let q = pos(p);
                    if q.x < SIDE - 40. || q.x > w + 40. || q.y < 10. || q.y > h + 40. {
                        continue;
                    }
                    let is_edge = HEX_DIRS
                        .into_iter()
                        .any(|d| world.owner_at(p + d) != Some(owner));
                    if is_edge {
                        let cap = if owner == PLAYER {
                            c(0x3c84e8)
                        } else {
                            c(0xe04238)
                        };
                        draw_ellipse(
                            q.x + 2. * z,
                            q.y + 1.5 * z,
                            4.5 * z,
                            2.2 * z,
                            0.,
                            Color::new(0.05, 0.09, 0.03, 0.4),
                        );
                        draw_rectangle(q.x - 2.4 * z, q.y - 5.5 * z, 4.8 * z, 6.5 * z, c(0xa8a296));
                        draw_rectangle(q.x - 2.4 * z, q.y - 6.8 * z, 4.8 * z, 2.4 * z, cap);
                        draw_rectangle_lines(
                            q.x - 2.4 * z,
                            q.y - 6.8 * z,
                            4.8 * z,
                            7.8 * z,
                            1.0,
                            c(0x2a1f16),
                        );
                    }
                }
            }
        }
        // Enemy Base & Enemy Watchtowers (red tint when enemy-owned, blue when conquered!).
        if world.enemy.alive {
            let eq = pos(world.enemy.base_pos);
            draw_building_base(&checker, eq - vec2(0., 4. * z), 1.32, z);
            sprite(
                0,
                eq + vec2(0., 10. * z),
                120. * z,
                Color::new(1.0, 0.58, 0.54, 1.0),
            );
            let bw = 56. * z;
            let bh = 5. * z;
            let frac = (world.enemy.base_hp / world.enemy.base_max_hp).clamp(0., 1.);
            draw_rectangle(eq.x - bw * 0.5, eq.y - 78. * z, bw, bh, c(0x2a1414));
            draw_rectangle(eq.x - bw * 0.5, eq.y - 78. * z, bw * frac, bh, c(0xe8483c));
            badge(eq - vec2(0., 84. * z), "Ellenséges Vár", 0xff8a7a);
        }
        for t in &world.enemy.towers {
            let tq = pos(t.pos);
            draw_building_base(&checker, tq - vec2(0., 4. * z), 1.08, z);
            let tint = if t.owner == ENEMY {
                Color::new(1.0, 0.58, 0.54, 1.0)
            } else {
                Color::new(0.75, 0.9, 1.0, 1.0)
            };
            sprite(8, tq + vec2(0., 10. * z), 98. * z, tint);
            let bw = 40. * z;
            let bh = 4. * z;
            let frac = (t.hp / t.max_hp).clamp(0., 1.);
            draw_rectangle(tq.x - bw * 0.5, tq.y - 68. * z, bw, bh, c(0x221818));
            draw_rectangle(
                tq.x - bw * 0.5,
                tq.y - 68. * z,
                bw * frac,
                bh,
                c(if t.owner == ENEMY { 0xe8483c } else { 0x4ca6ff }),
            );
        }
        // Soldiers (Player = Blue, AI Enemy = Red) with weapon silhouette, selection ring & HP bar.
        for u in &world.soldiers {
            let sq = screen(u.pos);
            if sq.x < SIDE - 30. || sq.x > w + 30. || sq.y < 10. || sq.y > h + 30. {
                continue;
            }
            let sel = selected_soldiers.contains(&u.id);
            if sel {
                draw_ellipse_lines(sq.x, sq.y + 2. * z, 11. * z, 5.5 * z, 0., 1.8, LIME);
            }
            draw_shadow(&checker, sq + vec2(0., 2. * z), 6.5, 3.2, z);
            let arch = match (u.faction, u.kind) {
                (PLAYER, SoldierKind::Swordsman) => 6,
                (PLAYER, SoldierKind::Archer) => 7,
                (_, SoldierKind::Swordsman) => 8,
                (_, SoldierKind::Archer) => 9,
            };
            let sdir = flat(u.facing).normalize_or_zero();
            let frame = if u.moving {
                ((u.stride * 2.8) as usize) % 16
            } else if u.atk_cd > u.kind.cooldown() * 0.40 {
                16 + ((((u.kind.cooldown() - u.atk_cd) * 16.) as usize) % 8)
            } else {
                0
            };
            draw_rig_char(
                &people_sheet,
                (arch, frame),
                sdir,
                sq + vec2(0., 3. * z),
                31. * z,
                0.,
                WHITE,
            );
            let body = sq - vec2(0., 16. * z);
            // HP bar when damaged or selected
            if u.hp < u.max_hp || sel {
                let bw = 18. * z;
                let frac = (u.hp / u.max_hp).clamp(0., 1.);
                draw_rectangle(body.x - bw * 0.5, body.y - 16. * z, bw, 3. * z, c(0x1c1414));
                draw_rectangle(
                    body.x - bw * 0.5,
                    body.y - 16. * z,
                    bw * frac,
                    3. * z,
                    if u.faction == PLAYER { LIME } else { RED },
                );
            }
        }
        // Flying arrows!
        for ar in &world.arrows {
            let p0 = screen(ar.from) - vec2(0., 12. * z);
            let p1 = screen(ar.to) - vec2(0., 12. * z);
            let arc = (ar.t * std::f32::consts::PI).sin() * 24. * z;
            let cur = p0.lerp(p1, ar.t) - vec2(0., arc);
            let prev = p0.lerp(p1, (ar.t - 0.14).max(0.))
                - vec2(
                    0.,
                    ((ar.t - 0.14).max(0.) * std::f32::consts::PI).sin() * 24. * z,
                );
            draw_line(
                prev.x,
                prev.y,
                cur.x,
                cur.y,
                1.8 * z,
                if ar.faction == PLAYER {
                    c(0xfff0b0)
                } else {
                    c(0xff7864)
                },
            );
        }
        // Active RTS drag-selection box.
        if !preview
            && is_mouse_button_down(MouseButton::Left)
            && let Some(start) = drag_start
            && start.distance(m) > 12.
        {
            let x0 = start.x.min(m.x);
            let y0 = start.y.min(m.y);
            let bw = (m.x - start.x).abs();
            let bh = (m.y - start.y).abs();
            draw_rectangle(x0, y0, bw, bh, Color::new(0.25, 0.85, 0.35, 0.18));
            draw_rectangle_lines(x0, y0, bw, bh, 1.5, LIME);
        }
        if field && let Some(si) = moving_field {
            let valid = world.can_move_field(si, pick).is_some();
            let col = if valid {
                Color::new(0.45, 0.92, 0.35, 0.55)
            } else {
                Color::new(0.95, 0.25, 0.22, 0.55)
            };
            for v in [
                pick,
                pick + IVec2::X,
                pick + IVec2::Y,
                pick + IVec2::X + IVec2::Y,
            ] {
                tile(v, screen, 1., col);
            }
        }
        if field && build > 0 {
            let q = pos(pick);
            tile(
                pick,
                screen,
                1.,
                if world.can_place(pick, build) {
                    LIME
                } else {
                    RED
                },
            );
            if build == 1
                && let Some(land) = world.field_at(pick)
            {
                for v in land {
                    tile(v, screen, 1., Color::new(1., 0.78, 0.2, 0.6))
                }
            }
            sprite(build, q, 104. * z, Color::new(1., 1., 1., 0.6))
        }
        let gold = 0xf5c679;
        let ink = 0x182e28;
        let wood_frame = 0x45351e;
        let cream = 0xffefd1;
        // Settlers IV carved dark-oak & mossy-olive beveled sidebar + top bar!
        draw_rectangle(0., 0., SIDE, h, c(wood_frame));
        draw_rectangle(6., 6., SIDE - 12., h - 12., c(ink));
        draw_rectangle_lines(6., 6., SIDE - 12., h - 12., 1.8, c(0x8c6838));
        draw_rectangle(SIDE - 3., 0., 3., h, c(0x7a5630));
        draw_rectangle(SIDE - 1., 0., 1., h, c(0xb58d4e));
        draw_rectangle(SIDE, 0., w - SIDE, 34., c(wood_frame));
        draw_rectangle(SIDE, 3., w - SIDE, 28., c(ink));
        draw_rectangle(SIDE, 33., w - SIDE, 2., c(0x9a7540));
        text("FENYŐVÖLGY", 14., 29., 19, gold);
        draw_rectangle(
            162.,
            10.,
            51.,
            26.,
            c(if observe_button.contains(m) {
                0x78623c
            } else {
                0x345248
            }),
        );
        draw_rectangle_lines(162., 10., 51., 26., 1.5, c(gold));
        text("AI  F9", 170., 28., 14, cream);
        let free = economy_hud::free(&world);
        let assets = format!(
            "Rönk {}   Deszka {}   Kő {}   Étel {}",
            world.total_good(Good::Log),
            world.total_good(Good::Board),
            world.total_good(Good::Stone),
            world.total_edible_food()
        );
        text(&assets, SIDE + 10., 22., 13, cream);
        if w > 860. {
            text(
                &format!(
                    "Lakos {}    Hordár {} szabad · {} úton",
                    world.population(),
                    free,
                    economy_hud::carrying(&world)
                ),
                SIDE + 265.,
                22.,
                13,
                if free == 0 { gold } else { 0xb3e3b8 },
            );
        }
        if w > 1110. {
            text(
                &format!(
                    "Vas {}   Szén {}   Arany {}",
                    world.iron, world.coal, world.gold
                ),
                SIDE + 525.,
                22.,
                13,
                gold,
            );
        }
        if w > 1390. {
            text(
                &format!("N  {}", soundscape.current_track_title()),
                SIDE + 730.,
                22.,
                12,
                cream,
            );
        }
        if !world.workers.iter().any(Worker::porter) {
            text("Elfogytak a hordárok!", SIDE + 16., 112., 16, 0xff9770);
        }
        if world.valley.blessings > 0. {
            text(
                &format!("Áldás · {:.0} mp", world.valley.blessings),
                SIDE + 348.,
                64.,
                15,
                gold,
            );
        }
        // Settlement Rank & Goal Pill on the top-left of the map.
        let (rank_num, rank_name, rank_goal) = world.rank();
        let pill = Rect::new(SIDE + 12., 44., 328., 44.);
        draw_rectangle(
            pill.x,
            pill.y,
            pill.w,
            pill.h,
            Color::new(0.08, 0.17, 0.15, 0.88),
        );
        draw_rectangle_lines(pill.x, pill.y, pill.w, pill.h, 1.5, c(0xad8849));
        text(
            &format!("Rang: {} ({}/4)", rank_name, rank_num),
            pill.x + 10.,
            pill.y + 18.,
            14,
            gold,
        );
        text(rank_goal, pill.x + 10., pill.y + 36., 13, cream);
        if world.enemy.raid_warn > 0. {
            let warn = Rect::new(pill.x + pill.w + 12., 44., 230., 36.);
            draw_rectangle(
                warn.x,
                warn.y,
                warn.w,
                warn.h,
                Color::new(0.55, 0.12, 0.1, 0.92),
            );
            draw_rectangle_lines(warn.x, warn.y, warn.w, warn.h, 2., c(0xff9a76));
            text(
                &format!(
                    "PORTYA KÖZELEDIK! {} mp",
                    world.enemy.raid_warn.ceil() as i32
                ),
                warn.x + 12.,
                warn.y + 23.,
                14,
                0xfff0b0,
            );
        }
        text(
            &format!("{}×     {}%", speed, (z * 100.).round()),
            w - 105.,
            22.,
            15,
            gold,
        );
        draw_rectangle(controls.x, 4., controls.w, 26., c(0x29483f));
        text(
            &format!("M   Hang  {}%", (volume * 100.).round()),
            w - 272.,
            22.,
            14,
            cream,
        );
        text("-", w - 168., 23., 18, gold);
        text("+", w - 147., 23., 18, gold);
        let mp = |p: Vec2| mini.point() + mini_uv(p) * mini.size();
        let (trees, plants, rocks) = world.rival.as_ref().map_or((0, 0, 0), |r| {
            (
                r.town.trees.len(),
                r.town.saplings.len(),
                r.town.stone_nodes.len(),
            )
        });
        let cur_sig = (
            world.trees.len() + trees,
            world.saplings.len() + plants,
            world.stone_nodes.len() + rocks,
        );
        if cur_sig != mini_sig {
            bake_minimap(&world, &mut mini_buf, &mini_tex);
            mini_sig = cur_sig;
        }
        draw_texture_ex(
            &mini_tex,
            mini.x,
            mini.y,
            WHITE,
            DrawTextureParams {
                dest_size: Some(mini.size()),
                ..Default::default()
            },
        );
        for p in world.sites.iter().map(|s| s.pos).chain([IVec2::ZERO]) {
            let q = mp(p.as_vec2());
            draw_circle(
                q.x,
                q.y,
                3.,
                c(if focus == Some(p) { 0xffffff } else { 0xffb534 }),
            )
        }
        for a in &world.workers {
            let q = mp(a.pos);
            draw_circle(q.x, q.y, 1.3, WHITE)
        }
        if world.enemy.alive {
            if let Some(r) = &world.rival {
                for s in &r.town.sites {
                    let p = mp((s.pos + r.origin).as_vec2());
                    draw_circle(p.x, p.y, 2.4, if s.is_built() { RED } else { ORANGE });
                }
            }
            let eq = mp(world.enemy.base_pos.as_vec2());
            draw_circle(eq.x, eq.y, 3.6, RED);
        }
        for t in &world.enemy.towers {
            let tq = mp(t.pos.as_vec2());
            draw_circle(
                tq.x,
                tq.y,
                2.8,
                if t.owner == ENEMY { RED } else { c(0x4ca6ff) },
            );
        }
        for u in &world.soldiers {
            let uq = mp(u.pos);
            draw_circle(
                uq.x,
                uq.y,
                1.8,
                if u.faction == PLAYER {
                    c(0x4ca6ff)
                } else {
                    RED
                },
            );
        }
        let corners = [vec2(SIDE, 35.), vec2(w, 35.), vec2(w, h), vec2(SIDE, h)].map(|v| {
            mp(projection::direction((v - center) / z - pan))
                .clamp(mini.point(), mini.point() + mini.size())
        });
        for i in 0..4 {
            let a = corners[i];
            let b = corners[(i + 1) % 4];
            draw_line(a.x, a.y, b.x, b.y, 1.4, WHITE)
        }
        draw_rectangle_lines(mini.x, mini.y, mini.w, mini.h, 2., c(gold));
        draw_rectangle(
            toggle.x,
            toggle.y,
            toggle.w,
            toggle.h,
            c(if toggle.contains(m) {
                0x465942
            } else {
                0x29483f
            }),
        );
        text(
            if stats {
                "‹   Építkezés"
            } else {
                "Gazdaság"
            },
            23.,
            234.,
            17,
            cream,
        );
        text("[ I ]", 180., 233., 14, gold);
        if stats {
            economy_hud::draw(&world, page, m, h, text);
        } else {
            text("ÉPÍTKEZÉS", 14., 264., 14, gold);
            text(
                &format!("Szabad: {}", free),
                122.,
                264.,
                13,
                if world.rack.total() == 0 {
                    0xff9a76
                } else {
                    cream
                },
            );
            for (t, label) in tab_names.iter().enumerate() {
                let r = tab_rect(t);
                let active_t = tab == t || r.contains(m);
                draw_rectangle(
                    r.x,
                    r.y,
                    r.w,
                    r.h,
                    c(if tab == t {
                        0x516140
                    } else if active_t {
                        0x355046
                    } else {
                        0x1f3932
                    }),
                );
                draw_rectangle_lines(
                    r.x,
                    r.y,
                    r.w,
                    r.h,
                    1.2,
                    c(if tab == t { gold } else { 0x52705a }),
                );
                text(
                    label,
                    r.x + 5.,
                    r.y + 15.,
                    12,
                    if tab == t { gold } else { cream },
                );
            }
            let active_tab = tabs[tab];
            for (i, &kind) in active_tab.iter().enumerate() {
                let b = buttons(i);
                let active = build == kind || b.contains(m);
                draw_rectangle(
                    b.x,
                    b.y,
                    b.w,
                    b.h,
                    c(if active { 0x516140 } else { 0x25423a }),
                );
                draw_rectangle_lines(
                    b.x,
                    b.y,
                    b.w,
                    b.h,
                    1.5,
                    c(if active { gold } else { 0x52705a }),
                );
                sprite(kind, vec2(b.x + 22., b.y + 39.), 37., WHITE);
                text(&(i + 1).to_string(), b.x + 4., b.y + 12., 10, gold);
                let label = match kind {
                    2 => "Favágó",
                    3 => "Erdész",
                    4 => "Fűrész",
                    5 => "Kőfejtő",
                    6 => "Kovács",
                    10 => "Malom",
                    11 => "Halászat",
                    12 => "Ól",
                    14 => "Raktár",
                    16 => "Szénégető",
                    19 => "Vaskohó",
                    21 => "Aranykohó",
                    22 => "Fegyver",
                    25 => "Közepes",
                    27 => "Határőr",
                    28 => "Vadász",
                    30 => "Kikötő",
                    _ => names[kind],
                };
                text(
                    label,
                    b.x + 41.,
                    b.y + 25.,
                    if label.chars().count() > 8 { 10 } else { 12 },
                    cream,
                );
            }
            let hovered_build = active_tab
                .iter()
                .enumerate()
                .find(|&(i, _)| buttons(i).contains(m))
                .map(|(_, &kind)| kind);
            let preview_kind = hovered_build.or((build > 0).then_some(build));
            draw_line(12., 494., 214., 494., 1., c(0x937847));
            if let Some(k) = preview_kind {
                sprite(k, vec2(41., 556.), 50., WHITE);
                text(names[k], 76., 524., 17, gold);
                text(
                    if build == k {
                        "Elhelyezés"
                    } else {
                        "Építési terv"
                    },
                    76.,
                    542.,
                    13,
                    cream,
                );
                text(building_role(k), 14., 573., 13, 0xd8f0d0);
                text(
                    &format!("Ár: {}", format_cost(site_cost(k))),
                    14.,
                    592.,
                    13,
                    gold,
                );
                if let Some(t) = Tool::for_kind(k) {
                    text(
                        &format!("{} · {} készleten", t.name(), world.rack[t]),
                        14.,
                        610.,
                        13,
                        if world.rack[t] == 0 { 0xff9979 } else { cream },
                    );
                } else {
                    text(building_note(k), 14., 610., 13, cream);
                }
                if build > 0 {
                    text("Jobb kattintás   Mégse", 14., 630., 13, gold);
                }
            } else if focus.is_some() {
                let site_index = world
                    .sites
                    .iter()
                    .position(|s| s.kind != 0 && Some(s.pos) == focus);
                let site = site_index.map(|i| &world.sites[i]);
                let k = site.map_or(0, |s| s.kind);
                sprite(k, vec2(41., 556.), 50., WHITE);
                text(names[k], 76., 524., 17, gold);
                let mut status_color = cream;
                let mut line2 = String::new();
                let mut line3: Option<(String, u32)> = None;
                let status = if let Some(s) = site {
                    if !s.is_built() {
                        let has_lodge = world.sites.iter().any(|v| v.kind == 2 && v.is_built());
                        let cost = s.cost();
                        line2 = format!("Készültség: {} / {} anyag", s.delivered, cost.total());
                        line3 = Some((format!("Ár: {}", format_cost(cost)), gold));
                        if matches!(
                            s.construction,
                            Some(Construction::Digging | Construction::Hammering)
                        ) {
                            let need = s.durations
                                [usize::from(s.construction == Some(Construction::Hammering))];
                            line3 = Some((
                                format!(
                                    "{:.0}%    {:.0} / {:.0} mp munka",
                                    100. * s.phase_progress(),
                                    s.work_done,
                                    need
                                ),
                                gold,
                            ));
                        }
                        if let Some(stage) = s.construction {
                            match stage {
                                Construction::NeedsDigging => "Ásósra vár",
                                Construction::Digging => "Tereprendezés",
                                Construction::Level if s.delivered < cost.total() => {
                                    "Anyagszállítás"
                                }
                                Construction::Level => "Építőre vár",
                                Construction::Hammering => "Kalapácsos épít",
                            }
                        } else if world.available_logs() < cost.logs
                            || world.available_boards() < cost.boards
                            || world.available_stone() < cost.stone
                        {
                            status_color = 0xff9a76;
                            "Anyagra vár"
                        } else if s.builder.is_none()
                            && s.kind != 2
                            && !has_lodge
                            && world.available_logs() < cost.logs + COST
                        {
                            status_color = 0xff9a76;
                            "4 rönk favágóra"
                        } else {
                            "Épül"
                        }
                    } else if let Some((g, n)) = s.service_input() {
                        line2 = format!("{} · {} / {}", g.name(), s.stock.get(g), n);
                        line3 = Some((
                            format!(
                                "Hit {} · Kivitel {}",
                                world.valley.faith, world.valley.exports
                            ),
                            gold,
                        ));
                        if s.stock.get(g) >= n {
                            "Üzemel"
                        } else {
                            "Árura vár"
                        }
                    } else if k == 6 && !s.equipped {
                        "Kovácsra vár"
                    } else if let Some(t) = Tool::for_kind(k)
                        && k != 8
                        && (!s.equipped
                            || s.staff
                                .is_some_and(|id| matches!(world.workers[id].job, Job::Lodge(..))))
                    {
                        line2 = format!("{} · {} készleten", t.name(), world.rack[t]);
                        if s.staff.is_some() {
                            "Felszerelés úton"
                        } else if world.rack[t] == 0 {
                            status_color = 0xff9979;
                            line3 = Some((
                                if world
                                    .sites
                                    .iter()
                                    .any(|site| site.kind == 6 && site.is_built())
                                {
                                    "Gazdaság › Eszközök"
                                } else {
                                    "Építs kovácsműhelyt!"
                                }
                                .into(),
                                gold,
                            ));
                            "Hiányzó eszköz"
                        } else {
                            "Hordárra vár"
                        }
                    } else if let Some(job) = s.pending {
                        if job.pickup.is_some() {
                            line2 =
                                format!("Kész áru · {}", job.job.cargo_name().unwrap_or("Készlet"));
                            "Hordárra vár"
                        } else {
                            line2 = "Az alapanyag megérkezett".into();
                            "Szakemberre vár"
                        }
                    } else if let Some(id) = s.porter
                        && k != 4
                    {
                        line2 = format!(
                            "Átvétel · {}",
                            world.workers[id].job.cargo_name().unwrap_or("Áru")
                        );
                        "Hordár úton"
                    } else if let Some(id) = s.staff
                        && world.workers[id].job.freight()
                    {
                        line2 = format!(
                            "Hordár #{} · {}",
                            id + 1,
                            world.workers[id].job.cargo_name().unwrap_or("Felvétel")
                        );
                        "Alapanyag úton"
                    } else if s.capacity() > 0 {
                        line2 = format!("Megérkezett {} / {}", s.arrived, s.capacity());
                        line3 = Some(("Egyszeri betelepülés".into(), gold));
                        if s.arrived < s.capacity() {
                            "Érkeznek"
                        } else {
                            "Megtelt"
                        }
                    } else if k == 1 {
                        line2 = format!("Betakarítva {} gabona", s.harvests);
                        if s.staff.is_some() {
                            "Aratás"
                        } else if world.total_edible_food() >= world.food_cap() {
                            "Tele a raktár"
                        } else {
                            "Munkásra vár"
                        }
                    } else if k == 2 {
                        line2 = format!("Raktári rönk: {} / {}", world.logs, world.wood_cap());
                        line3 = Some((format!("Balta készleten: {}", world.rack[Tool::Axe]), gold));
                        if let Some(id) = s.staff {
                            match world.workers[id].job {
                                Job::Cut(_) => "Fát vág",
                                Job::Return => "Rönköt visz",
                                Job::Equip(_) => "Baltáért megy",
                                _ => "Fát keres",
                            }
                        } else {
                            "Várakozik"
                        }
                    } else if k == 3 {
                        line2 = format!(
                            "Csemete: {} · Fa: {}",
                            world.saplings.len(),
                            world.trees.len()
                        );
                        if !s.equipped {
                            line3 = Some(("Induláshoz 1 szerszám kell".into(), gold));
                        }
                        let i = world.sites.iter().position(|v| v.pos == s.pos).unwrap();
                        if world
                            .workers
                            .iter()
                            .any(|a| matches!(a.job, Job::Plant(j, _) if j == i))
                        {
                            "Csemetét ültet"
                        } else if world
                            .workers
                            .iter()
                            .any(|a| matches!(a.job, Job::Nursery(j, _) if j == i))
                        {
                            "Csemetéért megy"
                        } else {
                            "Várakozik"
                        }
                    } else if k == 4 {
                        line2 = format!("Kész deszka: {} / {}", s.output, MILL_CAP);
                        let haul_msg = if s.porter.is_some() {
                            "Hordár úton"
                        } else if !world.hauling {
                            "Szállítás szünetel"
                        } else if world.assigned_boards() >= world.wood_cap() {
                            "A raktár megtelt"
                        } else if s.output > 0 {
                            "Hordárra vár"
                        } else {
                            "Nincs kész deszka"
                        };
                        line3 = Some((haul_msg.into(), gold));
                        if s.output == MILL_CAP {
                            "Megtelt"
                        } else if let Some(id) = s.staff {
                            match world.workers[id].job {
                                Job::Saw(_) => "Fűrészel",
                                Job::MillCarry(_) => "Rönk érkezik",
                                _ => "Rönkért megy",
                            }
                        } else {
                            "Várakozik"
                        }
                    } else if k == 5 {
                        line2 = format!("Raktári kő: {} / {}", world.stone, world.wood_cap());
                        let rem_stone: u32 = world.stone_nodes.values().sum();
                        line3 = Some((
                            if !s.equipped {
                                "Induláshoz 1 szerszám kell".into()
                            } else {
                                format!(
                                    "Sziklákban: {} kő ({} db)",
                                    rem_stone,
                                    world.stone_nodes.len()
                                )
                            },
                            gold,
                        ));
                        if let Some(id) = s.staff {
                            let a = &world.workers[id];
                            match a.job {
                                Job::Quarry(..) if a.timer > 0. => "Követ fejt",
                                Job::Quarry(..) => "Sziklához megy",
                                Job::StoneReturn => "Követ visz",
                                _ => "Bányászik",
                            }
                        } else if world.stone_nodes.is_empty() {
                            status_color = 0xff9a76;
                            "Nincs több szikla"
                        } else if world.stone >= world.wood_cap() {
                            "Raktár megtelt"
                        } else {
                            "Várakozik"
                        }
                    } else if k == 6 {
                        line2 = format!("Szerszám: {} · Vas: {}", world.rack.total(), world.iron);
                        line3 = Some((
                            format!("Szén: {} · Kovácsolt: {}", world.coal, world.tools_forged),
                            gold,
                        ));
                        if let Some(id) = s.staff {
                            match world.workers[id].job {
                                Job::Forge(_) => "Kovácsol",
                                _ => "Anyagot hoz",
                            }
                        } else {
                            if world.iron == 0 || world.coal == 0 {
                                "Vas vagy szén kell"
                            } else {
                                "Készlet feltöltve"
                            }
                        }
                    } else if k == 7 {
                        line2 = format!(
                            "Sütött kenyér: {} · Liszt {}",
                            world.bread_baked, world.flour
                        );
                        line3 = Some((
                            if !s.equipped {
                                "Induláshoz 1 szerszám kell".into()
                            } else {
                                format!("Víz: {} · Kenyér: {}", world.water, world.bread)
                            },
                            gold,
                        ));
                        if let Some(id) = s.staff {
                            match world.workers[id].job {
                                Job::Bake(_) => "Kenyeret süt",
                                _ => "Anyagot hoz",
                            }
                        } else {
                            "1 liszt + 1 víz kell"
                        }
                    } else if k == 8 {
                        line2 = format!("Helyőrség: {} / 2 őr", s.garrison);
                        line3 = Some((
                            format!("Lándzsa készleten: {}", world.rack[Tool::Spear]),
                            gold,
                        ));
                        if s.garrison >= 2 {
                            "Teljes őrség"
                        } else if world.rack[Tool::Spear] == 0 {
                            status_color = 0xff9a76;
                            "Lándzsára vár"
                        } else {
                            "Őrt toboroz"
                        }
                    } else if k == 9 {
                        line2 = format!("Raktári víz: {}", world.total_good(Good::Water));
                        line3 = if !s.equipped {
                            Some(("Induláshoz 1 szerszám kell".into(), gold))
                        } else {
                            None
                        };
                        if s.staff.is_some() {
                            "Vizet merít"
                        } else {
                            "Várakozik"
                        }
                    } else if k == 10 {
                        line2 = format!("Liszt: {} · Gabona: {}", world.flour, world.food);
                        if let Some(id) = s.staff {
                            match world.workers[id].job {
                                Job::Grind(_) => "Őröl",
                                _ => "Gabonát hoz",
                            }
                        } else {
                            "1 gabona kell"
                        }
                    } else if k == 11 {
                        line2 = format!(
                            "Kifogott hal: {} · Raktár: {}",
                            world.fish_caught,
                            world.total_good(Good::Fish)
                        );
                        if s.staff.is_some() {
                            "Halászik"
                        } else {
                            "Várakozik"
                        }
                    } else if k == 12 {
                        line2 = format!("Disznó: {} · Víz: {}", world.pigs, world.water);
                        if let Some(id) = s.staff {
                            match world.workers[id].job {
                                Job::RaisePig(_) => "Nevel",
                                _ => "Takarmányt hoz",
                            }
                        } else {
                            "1 gabona + 1 víz kell"
                        }
                    } else if k == 13 {
                        line2 = format!(
                            "Hús: {} · Disznó: {}",
                            world.total_good(Good::Meat),
                            world.pigs
                        );
                        if let Some(id) = s.staff {
                            match world.workers[id].job {
                                Job::Butcher(_) => "Feldolgoz",
                                _ => "Disznót hoz",
                            }
                        } else {
                            "1 disznó kell"
                        }
                    } else if k == 14 {
                        let st = &s.stock;
                        line2 = format!(
                            "Étel {} · Fa {} · Kő {}",
                            st.edible_food(),
                            st.logs + st.boards,
                            st.stone
                        );
                        line3 = Some((
                            format!(
                                "Szén {} · Vas {} · Arany {}",
                                st.coal,
                                st.iron + st.iron_ore,
                                st.gold + st.gold_ore
                            ),
                            gold,
                        ));
                        "Helyi raktár"
                    } else if k == 15 {
                        let found = world.deposits.values().filter(|d| d.prospected).count();
                        line2 = format!("Felderített telér: {}", found);
                        if s.staff.is_some() {
                            "Hegyet vizsgál"
                        } else {
                            "Kész / várakozik"
                        }
                    } else if k == 16 {
                        line2 = format!(
                            "Szén: {} · Rönk: {}",
                            world.total_good(Good::Coal),
                            world.logs
                        );
                        if s.staff.is_some() {
                            "Szenet éget"
                        } else {
                            "2 rönk kell"
                        }
                    } else if matches!(k, 17 | 18 | 20) {
                        let (label, total, fav) = match k {
                            17 => ("Szén", world.total_good(Good::Coal), "Kenyér"),
                            18 => ("Vasérc", world.total_good(Good::IronOre), "Hús"),
                            _ => ("Aranyérc", world.total_good(Good::GoldOre), "Hal"),
                        };
                        line2 = format!("{}: {} · Kedvenc: {}", label, total, fav);
                        line3 = Some((
                            format!(
                                "Helyben {} étel · {} műszak",
                                s.stock.prepared_food(),
                                s.shifts
                            ),
                            gold,
                        ));
                        if s.staff.is_some() {
                            "Bányászik"
                        } else if s.stock.prepared_food() == 0 && s.shifts == 0 {
                            status_color = 0xff9a76;
                            "Kész ételre vár!"
                        } else {
                            "Várakozik"
                        }
                    } else if k == 19 {
                        line2 = format!("Vasrúd: {} · Vasérc: {}", world.iron, world.iron_ore);
                        line3 = Some((format!("Szén: {}", world.coal), gold));
                        if s.staff.is_some() {
                            "Vasat olvaszt"
                        } else {
                            "1 vasérc + 1 szén kell"
                        }
                    } else if k == 21 {
                        line2 = format!("Aranyrúd: {} · Érc: {}", world.gold, world.gold_ore);
                        line3 = Some((format!("Szén: {}", world.coal), gold));
                        if s.staff.is_some() {
                            "Aranyat olvaszt"
                        } else {
                            "1 aranyérc + 1 szén kell"
                        }
                    } else if k == 22 {
                        line2 = format!("Kard: {} · Íj: {}", world.swords, world.bows);
                        line3 = Some((format!("Vas: {} · Szén: {}", world.iron, world.coal), gold));
                        if s.staff.is_some() {
                            "Fegyvert kovácsol"
                        } else {
                            "Vas + szén/rönk kell"
                        }
                    } else if k == 23 {
                        let bonus = ((gold_damage_mult(world.total_good(Good::Gold)) - 1.) * 100.)
                            .round() as u32;
                        line2 = format!(
                            "Sereg: {}/{} · Arany +{bonus}%",
                            world.player_soldier_count(),
                            world.max_soldiers()
                        );
                        line3 =
                            Some((format!("Kard: {} · Íj: {}", world.swords, world.bows), gold));
                        if world.player_soldier_count() >= world.max_soldiers() {
                            "Sereg megtelt"
                        } else if world.swords + world.bows == 0 {
                            "Fegyverre vár"
                        } else {
                            "Toboroz"
                        }
                    } else {
                        "Elkészült"
                    }
                } else {
                    line2 = format!(
                        "Kő {} · Étel {} · Szerszám {}",
                        world.stone,
                        world.food,
                        world.rack.total()
                    );
                    line3 = Some((
                        format!(
                            "Balta {} · Ásó {} · Kalapács {}",
                            world.rack[Tool::Axe],
                            world.depot_kits[Kit::Spade as usize],
                            world.depot_kits[Kit::Hammer as usize]
                        ),
                        gold,
                    ));
                    "Központi raktár"
                };
                if let Some(i) = site_index
                    && line3.is_none()
                {
                    if let Some((id, worker)) = world
                        .workers
                        .iter()
                        .enumerate()
                        .find(|(_, a)| a.profession.workplace() == Some(i))
                    {
                        line3 = Some((format!("{} #{}", worker.profession.name(), id + 1), gold));
                    } else if world.sites[i].is_built() && !world.workers.iter().any(Worker::porter)
                    {
                        line3 = Some(("Új hordár kell · építs házat".into(), 0xff9979));
                    }
                }
                if let Some(s) = site {
                    let info = format!(
                        "U {} · B {}",
                        if s.paused { "Folytat" } else { "Szünet" },
                        if s.priority { "Normál" } else { "Elsőbbség" }
                    );
                    text(
                        &info,
                        14.,
                        664.,
                        13,
                        if s.priority || s.paused { gold } else { cream },
                    );
                    if s.paused {
                        text("Del · Bontás üres épületnél", 14., 682., 12, cream);
                    } else if s.kind == 14 {
                        text(
                            &format!("L · Fogad: {}", s.store_only.map_or("minden", Good::name)),
                            14.,
                            682.,
                            12,
                            cream,
                        );
                    } else if matches!(s.kind, 2 | 3 | 5 | 15 | 27 | 28) {
                        text("T · Munkaterület a kurzornál", 14., 682., 12, cream);
                    }
                    if let Some((a, b)) = match s.kind {
                        7 => Some((Good::Flour, Good::Water)),
                        19 => Some((Good::IronOre, Good::Coal)),
                        21 => Some((Good::GoldOre, Good::Coal)),
                        _ => None,
                    } {
                        line3 = Some((
                            format!(
                                "Helyben · {} {} · {} {}",
                                a.name(),
                                s.stock.get(a),
                                b.name(),
                                s.stock.get(b)
                            ),
                            gold,
                        ));
                    }
                    if s.pending.is_some_and(|b| b.pickup.is_some()) {
                        line2 = format!("Kész áru · {} adag", 1 + s.batches.len());
                    }
                }
                text(
                    if site.is_some_and(|s| s.paused) {
                        "Szünetel"
                    } else {
                        status
                    },
                    76.,
                    542.,
                    13,
                    status_color,
                );
                if let Some(t) = Tool::for_kind(k)
                    && h >= 720.
                    && !matches!(k, 1 | 8)
                {
                    text(
                        &format!(
                            "{}  ·  {}",
                            t.name(),
                            if site.is_some_and(|s| s.equipped) {
                                "kiosztva"
                            } else {
                                "szükséges"
                            }
                        ),
                        14.,
                        637.,
                        13,
                        gold,
                    );
                }
                if k == 0 {
                    text(
                        &format!(
                            "Rönk {}/{} · Deszka {}/{}",
                            world.logs,
                            world.wood_cap(),
                            world.boards,
                            world.wood_cap()
                        ),
                        14.,
                        573.,
                        13,
                        cream,
                    );
                } else {
                    text(building_role(k), 14., 573., 13, 0xd8f0d0);
                }
                if !line2.is_empty() {
                    text(&line2, 14., 592., 13, cream);
                }
                if let Some((msg, col)) = line3 {
                    text(&msg, 14., 610., 13, col);
                }
                if matches!(focused_kind, Some(0 | 1 | 23)) && h >= 710. {
                    let disabled = k == 0 && world.boards < UPGRADE_COST;
                    draw_rectangle(
                        logistics.x,
                        logistics.y,
                        logistics.w,
                        logistics.h,
                        c(if disabled { 0x25423a } else { 0x496044 }),
                    );
                    let caption = if k == 0 {
                        "Bővítés · 16 deszka".to_string()
                    } else if k == 1 {
                        if moving_field.is_some() {
                            "Szántó: kattints (Jobb: mégse)".to_string()
                        } else {
                            "Szántó áthelyezése".to_string()
                        }
                    } else {
                        format!("Mód: {}", world.recruit_mode.label())
                    };
                    text(
                        &caption,
                        19.,
                        643.,
                        if k == 1 && moving_field.is_some() {
                            12
                        } else {
                            15
                        },
                        if disabled { 0x97aaa1 } else { cream },
                    )
                }
            } else if !selected_soldiers.is_empty() {
                let count = selected_soldiers.len();
                let bonus =
                    ((gold_damage_mult(world.total_good(Good::Gold)) - 1.) * 100.).round() as u32;
                if count == 1
                    && let Some(u) = world.soldiers.iter().find(|u| u.id == selected_soldiers[0])
                {
                    text(
                        &format!("{} · {}. szint", u.kind.label(), 1 + (u.strikes / 6).min(2)),
                        14.,
                        516.,
                        17,
                        gold,
                    );
                    text(
                        &format!("Életerő: {:.0} / {:.0}", u.hp, u.max_hp),
                        14.,
                        540.,
                        14,
                        cream,
                    );
                    text(
                        &format!(
                            "Sebzés: {:.0} (Arany +{bonus}%)",
                            u.kind.base_damage()
                                * u.skill()
                                * if world.valley.blessings > 0. {
                                    1.15
                                } else {
                                    1.
                                }
                                * gold_damage_mult(world.total_good(Good::Gold))
                        ),
                        14.,
                        560.,
                        13,
                        0xd8f0d0,
                    );
                } else {
                    let sw = selected_soldiers
                        .iter()
                        .filter(|&&uid| {
                            world
                                .soldiers
                                .iter()
                                .any(|u| u.id == uid && u.kind == SoldierKind::Swordsman)
                        })
                        .count();
                    let ar = count - sw;
                    text(&format!("Csapat ({count} katona)"), 14., 516., 17, gold);
                    text(&format!("Kardos: {sw} · Íjász: {ar}"), 14., 540., 14, cream);
                    text(
                        &format!("Arany harci bónusz: +{bonus}%"),
                        14.,
                        560.,
                        13,
                        0xd8f0d0,
                    );
                }
                text("Jobb kattintás: Mozgás / Támadás", 14., 584., 13, gold);
                text(
                    if world.enemy.raids_enabled {
                        "Portyák [P]: BE"
                    } else {
                        "Portyák [P]: KI"
                    },
                    14.,
                    604.,
                    13,
                    cream,
                );
                if h >= 710. {
                    draw_rectangle(
                        logistics.x,
                        logistics.y,
                        logistics.w,
                        logistics.h,
                        c(0x613832),
                    );
                    text("Leszerelés (fegyver vissza)", 16., 643., 13, cream);
                }
            } else if let Some(i) = selected {
                let a = &world.workers[i];
                text(
                    &format!("{} #{}", a.profession.name(), i + 1),
                    14.,
                    514.,
                    19,
                    gold,
                );
                text(
                    if a.porter() {
                        "Szállítás"
                    } else {
                        "Szakmunka"
                    },
                    14.,
                    537.,
                    14,
                    cream,
                );
                if let Some(site) = a.profession.workplace() {
                    text(
                        &format!(
                            "Munkahely · {}",
                            if world.sites[site].kind == 0 {
                                "új helyre vár"
                            } else {
                                names[world.sites[site].kind]
                            }
                        ),
                        14.,
                        565.,
                        13,
                        gold,
                    );
                }
                if let Some(reason) = world.pause_reason(i) {
                    text(reason, 14., 604., 14, gold);
                } else {
                    let active = match a.job {
                        _ if a.pickup.is_some() => "Hordár · áruért megy",
                        _ if a.job.freight() => a.job.cargo_name().unwrap_or("Alapanyagért megy"),
                        Job::Explore(..) => "Határt jelöl",
                        Job::Hunt(..) => "Vadászik",
                        Job::Equip(_) => "Eszközért megy",
                        Job::Lodge(_, tool) => tool.name(),
                        Job::Farm(_) | Job::Harvest(_) => "Munka: Földművelés",
                        Job::GrainDelivery(_) => "Munka: Gabonaszállítás",
                        Job::Cut(_) | Job::Return => "Munka: Fakitermelés",
                        Job::Nursery(..) | Job::Plant(..) => "Munka: Erdészet",
                        Job::MillFetch(_) | Job::MillCarry(_) | Job::Saw(_) => "Munka: Fűrészmalom",
                        Job::Collect(_) | Job::Deliver(_) => "Munka: Deszkaszállítás",
                        Job::Fetch(_) | Job::Build(_) => "Hordár · építőanyag",
                        Job::Dig(_) => "Ásós · tereprendezés",
                        Job::Hammer(_) => "Építő · kalapács",
                        Job::Enlist(_) => "Kaszárnyába tart",
                        Job::PickKit(..) => "Szerszámért megy",
                        Job::Quarry(..) | Job::StoneReturn => "Munka: Kőfejtés",
                        Job::SmithFetch(_)
                        | Job::SmithCarry(_)
                        | Job::Forge(_)
                        | Job::ToolDeliver(..) => "Munka: Kovácsműhely",
                        Job::BakeFetch(_)
                        | Job::BakeCarry(_)
                        | Job::Bake(_)
                        | Job::BreadDeliver(_) => "Munka: Pékség",
                        Job::WaterDraw(..) | Job::WaterDeliver(..) => "Munka: Vízmű",
                        Job::GrainMillFetch(_)
                        | Job::GrainMillCarry(_)
                        | Job::Grind(_)
                        | Job::FlourDeliver(_) => "Munka: Gabonamalom",
                        Job::Fish(..) | Job::FishDeliver(..) => "Munka: Halász",
                        Job::PigFetch(_)
                        | Job::PigCarry(_)
                        | Job::RaisePig(_)
                        | Job::PigDeliver(_) => "Munka: Disznófarm",
                        Job::ButcherFetch(_)
                        | Job::ButcherCarry(_)
                        | Job::Butcher(_)
                        | Job::MeatDeliver(_) => "Munka: Mészáros",
                        Job::HaulFetch(..) | Job::HaulDeliver(..) => "Munka: Raktár-hordár",
                        Job::Prospect(..) => "Munka: Geológus",
                        Job::CharcoalFetch(_)
                        | Job::CharcoalCarry(_)
                        | Job::BurnCharcoal(_)
                        | Job::CoalDeliver(_) => "Munka: Szénégető",
                        Job::MineWork(..) | Job::MineDeliver(..) => "Munka: Bányász",
                        Job::SmeltFetch(..)
                        | Job::SmeltCarry(..)
                        | Job::Smelt(..)
                        | Job::BarDeliver(..) => "Munka: Olvasztó",
                        Job::WeaponFetch(..)
                        | Job::WeaponCarry(..)
                        | Job::ForgeWeapon(..)
                        | Job::WeaponDeliver(..) => "Munka: Fegyverkovács",
                        Job::Garrison(_) | Job::Patrol(..) => "Munka: Határőr",
                        Job::Idle if !a.porter() => a.profession.name(),
                        Job::Idle => "Szabad hordár",
                    };
                    text(active, 14., 604., 14, 0xb7f3b4);
                }
                text("Jobb kattintás   Mozgás", 14., 628., 14, cream)
            } else {
                text("MUNKAMEGOSZTÁS", 14., 518., 14, gold);
                text(
                    &format!(
                        "Hordár   {} szabad · {} úton",
                        free,
                        economy_hud::carrying(&world)
                    ),
                    14.,
                    542.,
                    14,
                    cream,
                );
                for (k, kit) in [Kit::Spade, Kit::Hammer].into_iter().enumerate() {
                    let r = Rect::new(12., 552. + 31. * k as f32, 202., 28.);
                    let equipped = world
                        .workers
                        .iter()
                        .filter(|a| a.profession == Profession::Crew(kit))
                        .count();
                    text(
                        if k == 0 { "Ásós" } else { "Kalapácsos" },
                        14.,
                        r.y + 19.,
                        12,
                        cream,
                    );
                    text(
                        &format!("{equipped}/{}", world.crew_count(kit)),
                        78.,
                        r.y + 19.,
                        13,
                        gold,
                    );
                    for (i, d) in [-5, -1, 1, 5].into_iter().enumerate() {
                        let x = 107. + 27. * i as f32;
                        let hit = Rect::new(x, r.y, 25., r.h).contains(m);
                        draw_rectangle(x, r.y, 25., r.h, c(if hit { 0x736039 } else { 0x334f42 }));
                        draw_rectangle_lines(x, r.y, 25., r.h, 1., c(0x9d804d));
                        text(&format!("{d:+}"), x + 4., r.y + 19., 14, cream);
                        if hit && click {
                            world.change_crew(kit, d);
                        }
                    }
                }
                text("F9   AI megfigyelése", 14., 636., 13, gold);
            }
        }
        if h > 725. {
            draw_rectangle(12., h - 55., 202., 39., c(0x203932));
            text(
                &format!(
                    "Telepesek   {}   ·   Érkezik   {}",
                    world.population(),
                    world.incoming()
                ),
                19.,
                h - 38.,
                13,
                gold,
            );
            text("Alap   5 / 6 / 7   Lakóházak", 19., h - 22., 12, cream);
        }
        if victory_open {
            let box_w = 420.;
            let box_h = 165.;
            let vx = (w + SIDE - box_w) * 0.5;
            let vy = (h - box_h) * 0.42;
            draw_rectangle(vx, vy, box_w, box_h, Color::new(0.08, 0.17, 0.14, 0.96));
            draw_rectangle_lines(vx, vy, box_w, box_h, 3., c(gold));
            text("GYŐZELEM · VÁRURADALOM!", vx + 58., vy + 46., 24, gold);
            text(
                "Virágzó kárpáti települést építettél teljes gazdasággal.",
                vx + 26.,
                vy + 82.,
                15,
                cream,
            );
            let btn = Rect::new(vx + 115., vy + 106., 190., 36.);
            draw_rectangle(
                btn.x,
                btn.y,
                btn.w,
                btn.h,
                c(if btn.contains(m) { 0x5c754d } else { 0x496044 }),
            );
            draw_rectangle_lines(btn.x, btn.y, btn.w, btn.h, 2., c(gold));
            text("Továbbjátszás [Esc]", btn.x + 24., btn.y + 24., 15, gold);
            if click && btn.contains(m) {
                victory_open = false;
                soundscape.play_click(volume);
            }
        }
        if preview {
            if warmup > 0 {
                warmup -= 1;
                next_frame().await;
                continue;
            }
            get_screen_data().export_png(if stats { "stats.png" } else { "preview.png" });
            break;
        }
        next_frame().await
    }
}

fn draw_particles(origin: Vec2, face: f32, t: f32, z: f32, colors: [u32; 2], spread: f32) {
    let alpha = (1. - t).clamp(0., 1.);
    for k in 0..4usize {
        let vx = (k as f32 - 1.3) * 0.45 * spread + face * 0.35 * spread;
        let vy = -spread * (0.65 + (k % 2) as f32 * 0.32);
        let px = origin.x + vx * t * z;
        let py = origin.y + (vy * t + spread * 1.45 * t * t) * z;
        let base = c(colors[k % 2]);
        let col = Color::new(base.r, base.g, base.b, alpha);
        let r = (1.9 - t * 0.6) * z;
        draw_circle(px, py, r.max(0.8), col);
    }
}

fn draw_sapling(p: Vec2, z: f32) {
    draw_line(p.x, p.y + 4. * z, p.x, p.y - 2. * z, 1.6 * z, c(0x6b3b1e));
    draw_triangle(
        p + vec2(-3.8, -1.) * z,
        p + vec2(3.8, -1.) * z,
        p + vec2(0., -6.5) * z,
        c(0x2f6b3c),
    );
    draw_triangle(
        p + vec2(-2.9, -4.5) * z,
        p + vec2(2.9, -4.5) * z,
        p + vec2(0., -9.5) * z,
        c(0x4d8c46),
    );
}

// Draw 8-direction 3D-pre-rendered Settlers-style settler sprites with smooth walk & work cycles.
fn draw_worker(
    people_sheet: &Texture2D,
    a: &Worker,
    q: Vec2,
    z: f32,
    id: usize,
    tint: Color,
    checker: Option<&Texture2D>,
) {
    let dir = flat(a.facing).normalize_or_zero();
    let face = if dir.x < 0. { -1. } else { 1. };
    let phase = if a.moving { a.stride } else { 0. };
    let bounce = if a.moving {
        phase.sin().abs() * 1.5
    } else {
        0.
    };
    let working = !a.moving && a.timer > 0.;
    let mut work_bob = 0.0f32;
    let mut work_tilt = 0.0f32;
    let mut work_lean_x = 0.0f32;
    let mut work_squash = 0.0f32;

    if working {
        match a.job {
            Job::Farm(_) if id.is_multiple_of(2) => {
                // Male farmer: heavy rhythmic hoeing (wind-up -> strike -> pull).
                let u = (a.timer * 1.65).fract();
                if u < 0.45 {
                    let t = u / 0.45;
                    work_tilt = -0.14 * t;
                    work_bob = 1.5 * t;
                    work_lean_x = -0.8 * t;
                } else if u < 0.65 {
                    let t = (u - 0.45) / 0.20;
                    work_tilt = -0.14 + 0.36 * t;
                    work_bob = 1.5 - 2.1 * t;
                    work_lean_x = -0.8 + 3.0 * t;
                    work_squash = 0.05 * t;
                } else {
                    let t = (u - 0.65) / 0.35;
                    work_tilt = 0.22 * (1. - t);
                    work_bob = -0.6 * (1. - t);
                    work_lean_x = 2.2 * (1. - t);
                    work_squash = 0.05 * (1. - t);
                }
            }
            Job::Farm(_) => {
                // Female farmer: lighter, quicker bowing/sowing & hand-hoe motion.
                let u = (a.timer * 1.85).fract();
                let bow = if (0.25..0.75).contains(&u) {
                    ((u - 0.25) / 0.50 * std::f32::consts::PI).sin()
                } else {
                    0.
                };
                work_tilt = 0.18 * bow;
                work_bob = -1.8 * bow;
                work_lean_x = 1.5 * bow;
                work_squash = 0.04 * bow;
            }
            Job::Cut(_) => {
                // Woodcutter: wind-up -> snappy axe chop -> recover.
                let u = (a.timer * 1.9).fract();
                if u < 0.48 {
                    let t = u / 0.48;
                    work_tilt = -0.18 * t;
                    work_bob = 1.0 * t;
                    work_lean_x = -1.2 * t;
                } else if u < 0.64 {
                    let t = (u - 0.48) / 0.16;
                    work_tilt = -0.18 + 0.42 * t;
                    work_bob = 1.0 - 1.8 * t;
                    work_lean_x = -1.2 + 3.8 * t;
                    work_squash = 0.06 * t;
                } else {
                    let t = (u - 0.64) / 0.36;
                    work_tilt = 0.24 * (1. - t);
                    work_bob = -0.8 * (1. - t);
                    work_lean_x = 2.6 * (1. - t);
                    work_squash = 0.06 * (1. - t);
                }
            }
            Job::Hammer(_) => {
                // Builder: fast carpenter mallet hammering.
                let u = (a.timer * 2.6).fract();
                if u < 0.42 {
                    let t = u / 0.42;
                    work_tilt = -0.12 * t;
                    work_bob = 0.7 * t;
                } else if u < 0.60 {
                    let t = (u - 0.42) / 0.18;
                    work_tilt = -0.12 + 0.32 * t;
                    work_bob = 0.7 - 1.3 * t;
                    work_lean_x = 2.0 * t;
                    work_squash = 0.04 * t;
                } else {
                    let t = (u - 0.60) / 0.40;
                    work_tilt = 0.20 * (1. - t);
                    work_bob = -0.6 * (1. - t);
                    work_lean_x = 2.0 * (1. - t);
                }
            }
            Job::Plant(_, _) => {
                // Forester: 3-phase planting (dig hole -> lower sapling -> pat soil mound).
                let p_prog = (a.timer / 1.6).clamp(0., 1.);
                if p_prog < 0.42 {
                    let u = (p_prog / 0.42 * 2.0).fract();
                    if u < 0.45 {
                        let t = u / 0.45;
                        work_tilt = -0.10 * t;
                        work_bob = 0.6 * t;
                    } else {
                        let t = (u - 0.45) / 0.55;
                        work_tilt = 0.18 * (1. - (t - 0.5).abs() * 2.).max(0.);
                        work_bob = -1.6 * (1. - (t - 0.5).abs() * 2.).max(0.);
                        work_lean_x = 1.4 * t;
                    }
                } else if p_prog < 0.75 {
                    work_tilt = 0.22;
                    work_bob = -2.2;
                    work_lean_x = 1.8;
                } else {
                    let u = ((p_prog - 0.75) / 0.25 * 2.0).fract();
                    let pat = (u * std::f32::consts::PI).sin();
                    work_tilt = 0.16 * pat;
                    work_bob = -1.6 * pat;
                    work_lean_x = 1.0 * pat;
                }
            }
            Job::Quarry(..) => {
                // Quarry miner: overhead pickaxe strike into rock.
                let u = (a.timer * 1.75).fract();
                if u < 0.48 {
                    let t = u / 0.48;
                    work_tilt = -0.18 * t;
                    work_bob = 1.1 * t;
                    work_lean_x = -t;
                } else if u < 0.64 {
                    let t = (u - 0.48) / 0.16;
                    work_tilt = -0.18 + 0.40 * t;
                    work_bob = 1.1 - 1.9 * t;
                    work_lean_x = -1.0 + 3.4 * t;
                    work_squash = 0.05 * t;
                } else {
                    let t = (u - 0.64) / 0.36;
                    work_tilt = 0.22 * (1. - t);
                    work_bob = -0.8 * (1. - t);
                    work_lean_x = 2.4 * (1. - t);
                }
            }
            Job::Forge(_) => {
                // Blacksmith hammering rhythmically at anvil.
                let u = (a.timer * 2.2).fract();
                if u < 0.45 {
                    let t = u / 0.45;
                    work_tilt = -0.14 * t;
                    work_bob = 0.9 * t;
                } else if u < 0.62 {
                    let t = (u - 0.45) / 0.17;
                    work_tilt = -0.14 + 0.34 * t;
                    work_bob = 0.9 - 1.5 * t;
                    work_lean_x = 1.8 * t;
                } else {
                    let t = (u - 0.62) / 0.38;
                    work_tilt = 0.20 * (1. - t);
                    work_bob = -0.6 * (1. - t);
                    work_lean_x = 1.8 * (1. - t);
                }
            }
            Job::Bake(_) => {
                let u = (a.timer * 1.4).fract();
                let lean = (u * std::f32::consts::TAU).sin().abs();
                work_tilt = 0.14 * lean;
                work_lean_x = 1.4 * lean;
            }
            Job::Equip(_) | Job::Nursery(..) | Job::Collect(_) => {
                // Crisp quick stoop when picking up tools, saplings, or boards.
                let stoop = (a.timer * 5.0).sin().abs();
                work_tilt = 0.18 * stoop;
                work_bob = -1.8 * stoop;
            }
            Job::Patrol(..) => {
                work_tilt = 0.;
            }
            _ => {
                work_bob = (a.timer * 6.0).sin().abs() * 1.2;
                work_tilt = (a.timer * 6.0).sin() * 0.08;
            }
        }
    }

    let squash = if a.moving {
        phase.sin().abs() * 0.03
    } else {
        work_squash
    };
    if let Some(tex) = checker {
        draw_shadow(
            tex,
            q + vec2(0., 1. * z),
            7.2 - bounce * 0.3,
            2.9 - bounce * 0.1,
            z,
        );
    }
    let arch = match a.profession {
        Profession::Porter => 5,
        Profession::Crew(_) => 4,
        Profession::Specialist { kind, .. } => match kind {
            2 => 2,
            3 => 3,
            8 => 6,
            1 | 7 | 9..=13 => usize::from(!id.is_multiple_of(2)),
            _ => 4,
        },
    };

    let anim_frame = if a.moving {
        ((a.stride * 16. / std::f32::consts::TAU) as usize) % 16
    } else if working {
        16 + (((a.timer * 12.0) as usize) % 8)
    } else {
        0
    };
    let base_h = 30. * z;
    let h = base_h * (1. - squash);
    let foot_y = q.y + 3.0 * z - work_bob * z;
    let draw_x = q.x + work_lean_x * face * z;
    draw_rig_char(
        people_sheet,
        (arch, anim_frame),
        dir,
        vec2(draw_x, foot_y),
        h,
        if a.moving { 0. } else { work_tilt * face * 0.5 },
        tint,
    );
    if checker.is_none() {
        return;
    }

    if working {
        match a.job {
            Job::Farm(_) if id.is_multiple_of(2) => {
                // Shaded iron hoe swinging overhead to ground + earth clods on impact.
                let u = (a.timer * 1.65).fract();
                let swing = if u < 0.45 {
                    -(u / 0.45)
                } else if u < 0.65 {
                    -1. + 2. * ((u - 0.45) / 0.20)
                } else {
                    1. - (u - 0.65) / 0.35
                };
                let hands = q + vec2(face * (3. + work_lean_x * 0.4), -14. - work_bob * 0.4) * z;
                let angle = -0.35 - swing * 0.85;
                let tip = hands + vec2(face * angle.cos() * 14., -angle.sin() * 14.) * z;
                draw_line(hands.x, hands.y, tip.x, tip.y, 2.1 * z, c(0x6b3b1e));
                let blade = tip + vec2(face * 1.5, 4.5) * z;
                draw_line(tip.x, tip.y, blade.x, blade.y, 3.0 * z, c(0x556268));
                draw_line(
                    tip.x - face * 0.4 * z,
                    tip.y,
                    blade.x - face * 0.4 * z,
                    blade.y,
                    1.2 * z,
                    c(0x96a4aa),
                );
                if (0.54..0.92).contains(&u) {
                    let strike = q + vec2(face * 13., -1.) * z;
                    let t = (u - 0.54) / 0.38;
                    draw_particles(strike, face, t, z, [0x6c4322, 0x9c6b3d], 10.);
                }
            }
            Job::Farm(_) => {
                // Female farmer hand-rake/sickle-hoe sweep + scattered seeds/soil flecks.
                let u = (a.timer * 1.85).fract();
                let sweep = ((u - 0.25) * std::f32::consts::TAU).sin() * 3.5;
                let hands = q + vec2(face * (4. + work_lean_x * 0.4), -11. - work_bob * 0.4) * z;
                let tip = q + vec2(face * (9.5 + sweep * 0.6), -3.5) * z;
                draw_line(hands.x, hands.y, tip.x, tip.y, 1.8 * z, c(0x7a4826));
                draw_line(
                    tip.x,
                    tip.y,
                    tip.x + face * 3.5 * z,
                    tip.y + 1.8 * z,
                    2.1 * z,
                    c(0x8c9aa0),
                );
                if (0.40..0.90).contains(&u) {
                    let origin = q + vec2(face * 9., -4.) * z;
                    let t = (u - 0.40) / 0.50;
                    draw_particles(origin, face, t, z, [0xe6c15a, 0x8a5b32], 8.5);
                }
            }
            Job::Cut(_) => {
                // Swinging steel axe + subtle downswing arc + flying wood chips.
                let u = (a.timer * 1.9).fract();
                let swing = if u < 0.48 {
                    -(u / 0.48)
                } else if u < 0.64 {
                    -1. + 2. * ((u - 0.48) / 0.16)
                } else {
                    1. - (u - 0.64) / 0.36
                };
                let hands = q + vec2(face * (2.5 + work_lean_x * 0.4), -15.) * z;
                let angle = 0.25 - swing * 0.95;
                let tip = hands + vec2(face * angle.cos() * 14., -angle.sin() * 14.) * z;
                draw_line(hands.x, hands.y, tip.x, tip.y, 2.2 * z, c(0x68381a));
                // Axe head
                let head_b = tip + vec2(face * 2.5, -3.5) * z;
                let head_c = tip + vec2(face * 3.0, 2.8) * z;
                draw_triangle(tip, head_b, head_c, c(0xcfdbe2));
                draw_line(head_b.x, head_b.y, head_c.x, head_c.y, 1.3 * z, c(0x5a6870));
                if (0.48..0.62).contains(&u) {
                    let arc_a = hands + vec2(face * 7., -17.) * z;
                    let arc_b = q + vec2(face * 13., -11.) * z;
                    draw_line(
                        arc_a.x,
                        arc_a.y,
                        arc_b.x,
                        arc_b.y,
                        1.6 * z,
                        Color::new(1., 1., 1., 0.45),
                    );
                }
                if (0.55..0.95).contains(&u) {
                    let impact = q + vec2(face * 13., -11.) * z;
                    let t = (u - 0.55) / 0.40;
                    draw_particles(impact, face, t, z, [0xf0c784, 0xc68847], 11.5);
                }
            }
            Job::Hammer(_) => {
                // Carpenter mallet hammering + golden sawdust pops.
                let u = (a.timer * 2.6).fract();
                let swing = if u < 0.42 {
                    -(u / 0.42)
                } else if u < 0.60 {
                    -1. + 2. * ((u - 0.42) / 0.18)
                } else {
                    1. - (u - 0.60) / 0.40
                };
                let hands = q + vec2(face * (2.5 + work_lean_x * 0.4), -13.) * z;
                let angle = 0.2 - swing * 0.9;
                let tip = hands + vec2(face * angle.cos() * 11., -angle.sin() * 11.) * z;
                draw_line(hands.x, hands.y, tip.x, tip.y, 2.0 * z, c(0x6e3d1e));
                // Heavy wooden mallet head
                draw_rectangle(
                    tip.x - 3.6 * z,
                    tip.y - 2.6 * z,
                    7.2 * z,
                    5.2 * z,
                    c(0xa66b38),
                );
                draw_rectangle_lines(
                    tip.x - 3.6 * z,
                    tip.y - 2.6 * z,
                    7.2 * z,
                    5.2 * z,
                    1.0,
                    c(0x5c3418),
                );
                if (0.52..0.92).contains(&u) {
                    let impact = q + vec2(face * 11., -10.) * z;
                    let t = (u - 0.52) / 0.40;
                    draw_particles(impact, face, t, z, [0xf6d58e, 0xd49a52], 9.0);
                }
            }
            Job::Plant(_, _) => {
                // 3-phase planting animation: 1) dig hole with spade, 2) lower sapling, 3) pat soil.
                let p_prog = (a.timer / 1.6).clamp(0., 1.);
                let spot = q + vec2(face * 9., 0.5) * z;
                if p_prog < 0.42 {
                    let dig_t = p_prog / 0.42;
                    let u = (dig_t * 2.0).fract();
                    draw_ellipse(
                        spot.x,
                        spot.y,
                        (3. + 4.5 * dig_t) * z,
                        (1.5 + 2.0 * dig_t) * z,
                        0.,
                        c(0x4a2e16),
                    );
                    let thrust = if u < 0.45 {
                        -(u / 0.45) * 4.
                    } else {
                        ((u - 0.45) / 0.55) * 3.5 - 2.
                    };
                    let top = q + vec2(face * (5. + thrust * 0.4), -13. - thrust) * z;
                    let blade = spot + vec2(0., -1.5 + thrust * 0.5) * z;
                    draw_line(top.x, top.y, blade.x, blade.y, 2.0 * z, c(0x6b3b1e));
                    draw_triangle(
                        blade + vec2(-2.2, -3.2) * z,
                        blade + vec2(2.2, -3.2) * z,
                        blade + vec2(0., 1.8) * z,
                        c(0x7c8a90),
                    );
                    if u >= 0.45 {
                        let t = (u - 0.45) / 0.55;
                        draw_particles(spot, face, t, z, [0x5c381a, 0x8a5b32], 8.5);
                    }
                } else if p_prog < 0.75 {
                    draw_ellipse(spot.x, spot.y, 7.5 * z, 3.5 * z, 0., c(0x4a2e16));
                    let drop = (1. - (p_prog - 0.42) / 0.33).max(0.) * 7.;
                    draw_sapling(spot + vec2(0., -4. - drop) * z, z);
                } else {
                    let t = (p_prog - 0.75) / 0.25;
                    draw_ellipse(spot.x, spot.y, 7.5 * z, 3.4 * z, 0., c(0x764b25));
                    draw_sapling(spot + vec2(0., -4.) * z, z);
                    draw_particles(spot, face, t, z, [0x6c4322, 0x9c6b3d], 6.5);
                }
            }
            Job::Quarry(..) => {
                // Overhead pickaxe swing + grey stone chips.
                let u = (a.timer * 1.75).fract();
                let swing = if u < 0.48 {
                    -(u / 0.48)
                } else if u < 0.64 {
                    -1. + 2. * ((u - 0.48) / 0.16)
                } else {
                    1. - (u - 0.64) / 0.36
                };
                let hands = q + vec2(face * (2.5 + work_lean_x * 0.4), -15.) * z;
                let angle = 0.28 - swing * 0.95;
                let tip = hands + vec2(face * angle.cos() * 14., -angle.sin() * 14.) * z;
                draw_line(hands.x, hands.y, tip.x, tip.y, 2.0 * z, c(0x6b3b1e));
                // Curved iron pickaxe head
                draw_line(
                    tip.x - face * 3.5 * z,
                    tip.y - 3.5 * z,
                    tip.x + face * 4.5 * z,
                    tip.y + 3.2 * z,
                    2.4 * z,
                    c(0x98a6ad),
                );
                if (0.54..0.94).contains(&u) {
                    let impact = q + vec2(face * 13., -9.) * z;
                    let t = (u - 0.54) / 0.40;
                    draw_particles(impact, face, t, z, [0xb0b8bc, 0x6e767a], 11.5);
                }
            }
            Job::Forge(_) => {
                // Blacksmith hammer strike + orange-gold anvil sparks.
                let u = (a.timer * 2.2).fract();
                let swing = if u < 0.45 {
                    -(u / 0.45)
                } else if u < 0.62 {
                    -1. + 2. * ((u - 0.45) / 0.17)
                } else {
                    1. - (u - 0.62) / 0.38
                };
                let hands = q + vec2(face * (2.5 + work_lean_x * 0.4), -14.) * z;
                let angle = 0.2 - swing * 0.85;
                let tip = hands + vec2(face * angle.cos() * 11., -angle.sin() * 11.) * z;
                draw_line(hands.x, hands.y, tip.x, tip.y, 1.9 * z, c(0x5c3418));
                draw_rectangle(tip.x - 3. * z, tip.y - 2. * z, 6. * z, 4. * z, c(0x7c868c));
                if (0.55..0.95).contains(&u) {
                    let impact = q + vec2(face * 10., -10.) * z;
                    let t = (u - 0.55) / 0.40;
                    draw_particles(impact, face, t, z, [0xffe066, 0xff7b29], 10.5);
                }
            }
            Job::Equip(_) | Job::Nursery(..) | Job::Collect(_) => {
                // Brief floating pickup sparkle.
                let pop_y = q.y - (26. + (a.timer * 10.).min(8.)) * z;
                draw_circle(q.x, pop_y, 2.2 * z, Color::new(1., 0.90, 0.50, 0.75));
            }
            _ => (),
        }
    }

    if let Profession::Crew(kit) = a.profession {
        let hand = q + vec2(face * 4., -13. - bounce) * z;
        match kit {
            Kit::Spade => {
                let lift = if working {
                    (a.timer * std::f32::consts::TAU).cos() * 4.
                } else {
                    5.
                };
                let blade = q + vec2(face * 10., -5. - lift) * z;
                let top = hand + (hand - blade) * 0.7;
                draw_line(top.x, top.y, blade.x, blade.y, 2. * z, c(0x754622));
                draw_rectangle(
                    blade.x - 3. * z,
                    blade.y - 2. * z,
                    6. * z,
                    4. * z,
                    c(0xb7c5c6),
                );
                draw_triangle(
                    blade + vec2(-3., 2.) * z,
                    blade + vec2(3., 2.) * z,
                    blade + vec2(0., 4.) * z,
                    c(0x687a80),
                );
                if working && lift < 0. {
                    draw_particles(blade, face, a.timer.fract(), z, [0x80502b, 0xb68748], 9.);
                }
            }
            Kit::Hammer if !working => {
                let head = hand + vec2(face * 5., -8.) * z;
                draw_line(hand.x, hand.y, head.x, head.y, 2. * z, c(0x724521));
                draw_rectangle(
                    head.x - 4. * z,
                    head.y - 2. * z,
                    8. * z,
                    4. * z,
                    c(0xa76b39),
                );
            }
            _ => (),
        }
    }

    // Watchtower Guard spear & burgundy-gold round shield.
    if matches!(a.job, Job::Garrison(_) | Job::Patrol(..)) {
        let sx = q.x + face * 7.5 * z;
        draw_line(sx, q.y - 1. * z, sx, q.y - 31. * z, 2.0 * z, c(0x6b3b1e));
        draw_triangle(
            vec2(sx - 2.2 * z, q.y - 30. * z),
            vec2(sx + 2.2 * z, q.y - 30. * z),
            vec2(sx, q.y - 37. * z),
            c(0xd8e2e8),
        );
        let sh = q + vec2(-face * 5.5, -13. - bounce) * z;
        draw_circle(sh.x, sh.y, 5.2 * z, c(0x9e2a2b));
        draw_circle_lines(sh.x, sh.y, 5.2 * z, 1.5, c(0xe0a838));
        draw_circle(sh.x, sh.y, 1.6 * z, c(0xe0a838));
    }

    if !working {
        match a.job {
            Job::Harvest(_) | Job::GrainDelivery(_) if a.pickup.is_none() => {
                let p = q + vec2(face * 5., -12. - bounce) * z;
                draw_ellipse(p.x, p.y, 4.2 * z, 5.2 * z, 0., c(0xa66328));
                for d in -1..=1 {
                    let head = p + vec2(d as f32 * 2.1, -5.5) * z;
                    draw_ellipse(
                        head.x,
                        head.y,
                        1.4 * z,
                        3.4 * z,
                        d as f32 * 12.,
                        c(if d == 0 { 0xf0c954 } else { 0xd89f2c }),
                    );
                }
            }
            Job::Plant(_, _) => {
                let p = q + vec2(face * 6., -12. - bounce) * z;
                draw_sapling(p, z);
            }
            Job::Cut(_) | Job::Lodge(_, Tool::Axe) => {
                let a = q + vec2(face * 5.5, -8. - bounce) * z;
                let b = q + vec2(face * 8.5, -18. - bounce) * z;
                draw_line(a.x, a.y, b.x, b.y, 1.9 * z, c(0x68381a));
                draw_triangle(
                    b,
                    b + vec2(face * 3.0, -1.8) * z,
                    b + vec2(face * 2.6, 3.0) * z,
                    c(0xcfdbe2),
                );
            }
            _ => (),
        }
    }

    if a.pickup.is_some() {
        return;
    }
    if let Job::Lodge(_, tool) = a.job
        && tool != Tool::Axe
    {
        let p = q + vec2(face * 6., -13. - bounce) * z;
        let steel = c(0xcfdbe2);
        let wood = c(0x64371a);
        let line = |x: f32, y: f32, u: f32, v: f32, w: f32, col| {
            draw_line(
                p.x + x * z * face,
                p.y + y * z,
                p.x + u * z * face,
                p.y + v * z,
                w * z,
                col,
            )
        };
        match tool {
            Tool::Millstone => {
                draw_circle(p.x, p.y, 5. * z, c(0x827767));
                draw_circle(p.x, p.y, 1.6 * z, wood);
            }
            Tool::Bucket => {
                draw_rectangle(p.x - 4. * z, p.y - 3. * z, 8. * z, 8. * z, wood);
                line(-4., -2., 4., -2., 1.5, steel);
            }
            Tool::Saw | Tool::Knife => {
                line(-5., 3., 5., -4., 3., steel);
                line(-6., 4., -3., 2., 3., wood);
            }
            _ => {
                line(-2., 6., 2., -7., 2., wood);
                match tool {
                    Tool::Spear | Tool::Rod => line(2., -7., 3., -11., 2., steel),
                    Tool::Scythe => {
                        line(2., -7., 9., -5., 2., steel);
                        line(9., -5., 12., -2., 1., steel);
                    }
                    Tool::Pick | Tool::Rake => line(-3., -8., 7., -5., 2., steel),
                    _ => line(-1., -8., 5., -6., 3., steel),
                }
            }
        }
    } else if matches!(a.job, Job::Deliver(_))
        || matches!(a.job, Job::Build(_))
            && (a.moving || a.timer <= 0.)
            && a.carry_mat == Some(Mat::Board)
    {
        stocks::boards(q - vec2(0., 11. * z), 2, z * 0.55);
    } else if matches!(a.job, Job::StoneReturn)
        || matches!(a.job, Job::Build(_))
            && (a.moving || a.timer <= 0.)
            && a.carry_mat == Some(Mat::Stone)
    {
        stocks::stone(q + vec2(face * 4., -12. - bounce) * z, 1, z * 0.75);
    } else if matches!(a.job, Job::BreadDeliver(_)) {
        stocks::food(q + vec2(face * 4., -12. - bounce) * z, 2, z * 0.65);
    } else if matches!(a.job, Job::ToolDeliver(..)) {
        let p = q + vec2(face * 5., -13. - bounce) * z;
        draw_line(
            p.x - 4. * z,
            p.y + 3. * z,
            p.x + 4. * z,
            p.y - 4. * z,
            2.2 * z,
            c(0x6b3b1e),
        );
        draw_rectangle(p.x + 1. * z, p.y - 6. * z, 5. * z, 3.5 * z, c(0xcfdbe2));
    } else if matches!(
        a.job,
        Job::Return | Job::MillCarry(_) | Job::CharcoalCarry(_)
    ) || matches!(a.job, Job::Build(_))
        && (a.moving || a.timer <= 0.)
        && a.carry_mat != Some(Mat::Board)
        && a.carry_mat != Some(Mat::Stone)
    {
        let p = q + vec2(face * 3., -13. - bounce) * z;
        draw_line(
            p.x - 8. * z,
            p.y + 2.2 * z,
            p.x + 8. * z,
            p.y - 2.2 * z,
            4.5 * z,
            c(0x5a3014),
        );
        draw_line(
            p.x - 8. * z,
            p.y + 1.8 * z,
            p.x + 8. * z,
            p.y - 2.6 * z,
            2.6 * z,
            c(0xa06435),
        );
        draw_circle(p.x - 8. * z, p.y + 2.2 * z, 2.1 * z, c(0xe5b16f));
    } else if a.job.cargo_name().is_some() && !matches!(a.job, Job::GrainDelivery(_)) {
        let p = q + vec2(face * 5., -12. - bounce) * z;
        draw_rectangle(p.x - 5. * z, p.y - 4. * z, 10. * z, 8. * z, c(0x482510));
        draw_rectangle(p.x - 4. * z, p.y - 3. * z, 8. * z, 6. * z, c(0xab5d25));
        draw_line(
            p.x - 4. * z,
            p.y + 3. * z,
            p.x + 4. * z,
            p.y - 3. * z,
            1.6 * z,
            c(0xeab668),
        );
    }
}
