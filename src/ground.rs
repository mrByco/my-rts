// Ready-to-wire 3D hex-triangle mesh, Fog-of-War, and 50% checkerboard shadow helpers for `src/main.rs`.
#![allow(dead_code)]

use crate::combat::PLAYER;
use crate::sim::{N, World, hash, hex_dist2, hex_world};
use macroquad::prelude::*;

pub const HEX_W: f32 = 48.0;
pub const HEX_H: f32 = 24.0;
pub const ELEV_PX: f32 = 8.5;

const SIDE_LEN: usize = (2 * N + 1) as usize;
const SPAN_WX: f32 = 98.0; // wx = q + 0.5*r in [-48..48], +1 margin each side
const SPAN_R: f32 = 66.0; // r in [-32..32], +1 margin each side
const PX_PER_WX: i32 = 24;
const PX_PER_R: i32 = 12;

fn rand(x: i32, y: i32) -> f32 {
    let mut t = (x as u32)
        .wrapping_mul(374761393)
        .wrapping_add((y as u32).wrapping_mul(668265263));
    t = (t ^ (t >> 13)).wrapping_mul(1274126177);
    (t ^ (t >> 16)) as f32 / u32::MAX as f32 - 0.5
}

fn noise(x: f32, y: f32) -> f32 {
    let i = x.floor() as i32;
    let j = y.floor() as i32;
    let u = x - i as f32;
    let v = y - j as f32;
    let u = u * u * (3. - 2. * u);
    let v = v * v * (3. - 2. * v);
    let a = rand(i, j) * (1. - u) + rand(i + 1, j) * u;
    let b = rand(i, j + 1) * (1. - u) + rand(i + 1, j + 1) * u;
    a + (b - a) * v
}

/// Smooth 3D terrain elevation at axial hex coordinate `p = (q, r)`.
pub fn elev_at(p: Vec2) -> f32 {
    let hw = hex_world(p);
    let hills = noise(hw.x * 0.14, hw.y * 0.14) * 2.1
        + noise(hw.x * 0.30 + 5.7, hw.y * 0.30 - 3.1) * 0.9
        + noise(hw.x * 0.68 - 2.1, hw.y * 0.68 + 4.4) * 0.28;
    // Keep central Depot yard flat and level.
    let depot_flat = ((hw.length() - 2.2) / 3.0).clamp(0., 1.);
    let mut h = hills * depot_flat;

    // Gentle creek riverbed depression.
    let wx = p.x + 0.5 * p.y;
    let bank = (wx - 11. - (p.y * 0.28).sin() * 2.5).abs();
    if bank < 2.5 {
        let dip = (1. - bank / 2.5).clamp(0., 1.);
        h -= dip * dip * 0.95;
    }

    // Raised Settlers IV mountain ridges at NW (-9, -8) and East (18, 6).
    let nw_c = hex_world(vec2(-9., -8.));
    let east_c = hex_world(vec2(18., 6.));
    let d_nw = hw.distance(nw_c);
    let d_east = hw.distance(east_c);
    let mtn_nw = (1. - d_nw / 5.4).clamp(0., 1.).powi(2) * 4.5;
    let mtn_east = (1. - d_east / 5.8).clamp(0., 1.).powi(2) * 4.9;
    h + mtn_nw + mtn_east
}

#[inline]
fn vertex_uv(qf: f32, rf: f32) -> Vec2 {
    let wx = qf + 0.5 * rf;
    vec2((wx + SPAN_WX * 0.5) / SPAN_WX, (rf + SPAN_R * 0.5) / SPAN_R)
}

#[inline]
fn blend_px(pixels: &mut [u8], w: i32, h: i32, x: i32, y: i32, rgb: [f32; 3], alpha: f32) {
    if x < 0 || y < 0 || x >= w || y >= h || alpha <= 0. {
        return;
    }
    let k = ((y * w + x) * 4) as usize;
    let a = alpha.clamp(0., 1.);
    for c in 0..3 {
        pixels[k + c] = (pixels[k + c] as f32 * (1. - a) + rgb[c] * a).clamp(0., 255.) as u8;
    }
    pixels[k + 3] = 255;
}

fn draw_s4_shrub(pixels: &mut [u8], w: i32, h: i32, cx: i32, cy: i32, seed: u32, big: bool) {
    let rx = if big { 5 } else { 3 };
    let ry = if big { 4 } else { 2 };
    // Iconic Settlers IV 50% checkerboard dithered cast shadow to bottom-right!
    for dy in -ry..=ry {
        for dx in -rx..=rx + 2 {
            let sx = cx + dx + 3;
            let sy = cy + dy + 2;
            if ((sx + sy) & 1) == 0 {
                let nx = dx as f32 / (rx as f32 + 1.5);
                let ny = dy as f32 / (ry as f32 + 0.8);
                if nx * nx + ny * ny <= 1.0 {
                    blend_px(pixels, w, h, sx, sy, [6., 10., 3.], 0.72);
                }
            }
        }
    }
    // Crisp dark-emerald & sunlit chartreuse leaf clusters matching snap_zoom1.png.
    for dy in -ry - 1..=ry {
        for dx in -rx..=rx {
            let nx = dx as f32 / (rx as f32 + 0.5);
            let ny = dy as f32 / (ry as f32 + 0.7);
            let g = rand(cx + dx + (seed as i32 & 63), cy + dy);
            if nx * nx + ny * ny + g * 0.42 <= 0.95 {
                let lit = (-dx as f32 * 0.16 - dy as f32 * 0.24 + g * 0.55).clamp(-0.6, 0.85);
                let col = if lit > 0.32 {
                    [116., 178., 34.]
                } else if lit > -0.10 {
                    [52., 128., 28.]
                } else {
                    [20., 68., 18.]
                };
                blend_px(pixels, w, h, cx + dx, cy + dy, col, 0.94);
            }
        }
    }
}

/// Bake the high-detail Settlers IV hex-projected albedo surface texture.
/// Lit/shaded hillside gradients and Fog-of-War are applied dynamically via Gouraud vertex colors on the 3D hex-triangle mesh!
pub fn bake() -> Texture2D {
    let w = SPAN_WX as i32 * PX_PER_WX;
    let h = SPAN_R as i32 * PX_PER_R;
    let mut pixels = vec![0u8; (w * h * 4) as usize];

    let nw_c = hex_world(vec2(-9., -8.));
    let east_c = hex_world(vec2(18., 6.));

    for j in 0..h {
        let rf = (j as f32 + 0.5) / PX_PER_R as f32 - SPAN_R * 0.5;
        for i in 0..w {
            let wx = (i as f32 + 0.5) / PX_PER_WX as f32 - SPAN_WX * 0.5;
            let qf = wx - 0.5 * rf;
            let hw = vec2(wx, rf * 0.866_025_4);

            let grain = rand(i, j);
            let blade = rand(i / 2, j) * 0.55 + rand(i, j / 2) * 0.45;
            let fine = noise(wx * 6.8, rf * 6.8);
            let moss = noise(wx * 1.65, rf * 1.65);
            let wide = noise(wx * 0.42 + 3.1, rf * 0.42 - 1.9);
            let fuzz = grain * 0.08 + fine * 0.20 + moss * 0.30;

            // Authentic Settlers IV warm olive-chartreuse grass palette (very low blue channel + crisp micro-blade grain!).
            let patch = (wide * 1.35 + moss * 0.85).clamp(-0.8, 0.8);
            let base_olive = vec3(124., 144., 22.);
            let sunlit_chartreuse = vec3(166., 180., 30.);
            let deep_moss = vec3(74., 108., 16.);
            let mut grass = if patch >= 0. {
                base_olive.lerp(sunlit_chartreuse, patch)
            } else {
                base_olive.lerp(deep_moss, (-patch * 0.95).min(1.))
            };
            let stipple = grain * 21. + blade * 13. + fine * 19.;
            grass += vec3(stipple * 1.05, stipple * 1.0, stipple * 0.28);

            // Subtle worn Settlers IV ochre dirt paths radiating along hex axes near town center.
            let hex_r = hw.length();
            let hex_yard = ((2.75 - (hex_r + fuzz * 0.65)) * 2.2).clamp(0., 1.);
            let dirt_clod = if grain > 0.24 {
                vec3(198., 154., 76.)
            } else if grain < -0.26 {
                vec3(106., 72., 28.)
            } else {
                vec3(168., 124., 54.) + Vec3::splat(fine * 26. + moss * 18.)
            };
            let mut rgb = grass.lerp(dirt_clod, hex_yard);

            // Settlers IV grey-ochre rocky mountain slopes on NW & East ridges.
            let bank = (wx - 11. - (rf * 0.28).sin() * 2.5).abs() + fuzz * 0.85;
            let d_nw = hw.distance(nw_c) + moss * 0.65 + fine * 0.32;
            let d_east = hw.distance(east_c) + moss * 0.65 + fine * 0.32;
            let mtn_blend = ((4.5 - d_nw).max(4.8 - d_east) * 1.15).clamp(0., 1.);
            if mtn_blend > 0. && bank > 1.85 {
                let rock = if grain > 0.25 {
                    vec3(184., 178., 166.)
                } else if grain < -0.27 {
                    vec3(78., 68., 56.)
                } else {
                    vec3(142., 128., 106.) + Vec3::splat(fine * 36. + wide * 22.)
                };
                rgb = rgb.lerp(rock, mtn_blend);
            }

            // Sparkling Settlers IV creek / river with mossy stone banks and wooden plank bridges.
            let crossing_center = (rf / 14.).round() * 14.;
            let crossing = (rf - crossing_center).abs();
            if bank < 2.15 {
                let deep = vec3(32., 132., 178.);
                let shallow = vec3(98., 204., 228.);
                let water = deep.lerp(shallow, (bank / 1.45).clamp(0., 1.))
                    + Vec3::splat(fine * 20. + grain * 12.);
                let foam = vec3(220., 246., 250.);
                let water_foam = if (1.22..1.48).contains(&bank) {
                    water.lerp(foam, ((bank - 1.22) * 4.8).clamp(0., 0.78))
                } else {
                    water
                };
                let shore = vec3(148., 132., 82.) + Vec3::splat(stipple * 0.55);
                let river = water_foam.lerp(shore, ((bank - 1.42) * 6.2).clamp(0., 1.));
                rgb = river.lerp(rgb, ((bank - 1.72) * 2.5).clamp(0., 1.));

                let on_river = (wx - 11. - (rf * 0.28).sin() * 2.5).abs() < 1.75;
                if on_river
                    && (0.48..0.68).contains(&crossing)
                    && rf > crossing_center
                    && ((i + j) & 1) == 0
                {
                    rgb *= 0.42;
                }
                if on_river && crossing < 0.48 {
                    let plank_phase = (wx * 4.5).rem_euclid(1.);
                    let wood_grain = fine * 16. + grain * 10.;
                    let mut wood = vec3(178., 132., 74.) + Vec3::splat(wood_grain);
                    if plank_phase < 0.14 {
                        wood *= 0.55;
                    } else if plank_phase > 0.86 {
                        wood += Vec3::splat(16.);
                    }
                    if crossing > 0.38 {
                        let post = (wx * 1.2).rem_euclid(1.) < 0.22;
                        wood = if post {
                            vec3(104., 66., 30.)
                        } else {
                            vec3(132., 88., 44.)
                        };
                    }
                    rgb = wood;
                }
            }

            // Fade outside valid axial map [-N..N] smoothly.
            let out = (qf.abs().max(rf.abs()) - N as f32).max(0.);
            if out > 0.8 {
                continue;
            }
            let edge_a = (1. - out / 0.8).clamp(0., 1.);
            let k = ((j * w + i) * 4) as usize;
            pixels[k..k + 4].copy_from_slice(&[
                (rgb.x * edge_a).clamp(0., 255.) as u8,
                (rgb.y * edge_a).clamp(0., 255.) as u8,
                (rgb.z * edge_a).clamp(0., 255.) as u8,
                255,
            ]);
        }
    }

    // Stamp authentic Settlers IV wild dark-emerald bushes & meadow tufts with 50% checkerboard dithered shadows!
    for tx in -N + 1..=N - 1 {
        for ty in -N + 1..=N - 1 {
            let p = ivec2(tx, ty);
            if hex_dist2(p, IVec2::ZERO) <= 12 {
                continue;
            }
            let wx = tx as f32 + 0.5 * ty as f32;
            let bank = (wx - 11. - (ty as f32 * 0.28).sin() * 2.5).abs();
            if bank < 2.2 || hex_dist2(p, ivec2(-9, -8)) <= 22 || hex_dist2(p, ivec2(18, 6)) <= 25 {
                continue;
            }
            let r = hash(p);
            let uv = vertex_uv(tx as f32, ty as f32);
            let cx = (uv.x * w as f32).round() as i32;
            let cy = (uv.y * h as f32).round() as i32;
            if r.is_multiple_of(11) {
                let ox = ((r >> 4) % 13) as i32 - 6;
                let oy = ((r >> 9) % 7) as i32 - 3;
                draw_s4_shrub(&mut pixels, w, h, cx + ox, cy + oy, r, r.is_multiple_of(22));
            }
        }
    }

    let tex = Texture2D::from_rgba8(w as u16, h as u16, &pixels);
    tex.set_filter(FilterMode::Nearest);
    tex
}

/// 512x512 1px screen-aligned 50% checkerboard dither texture (classic Blue Byte shadow blitter).
pub fn bake_checker_tex() -> Texture2D {
    let side = 512usize;
    let mut px = vec![0u8; side * side * 4];
    for y in 0..side {
        for x in 0..side {
            if ((x + y) & 1) == 0 {
                let k = (y * side + x) * 4;
                px[k..k + 4].copy_from_slice(&[8, 12, 4, 255]);
            }
        }
    }
    let tex = Texture2D::from_rgba8(side as u16, side as u16, &px);
    tex.set_filter(FilterMode::Nearest);
    tex
}

/// Draw an arbitrary convex screen-space polygon filled with an exact 1x1 screen-pixel 50% checkerboard dither!
/// Because `base_x` and `base_y` are snapped to even screen integers, overlapping shadows share the exact global phase `(x + y) & 1 == 0` and never double-darken!
pub fn draw_dither_poly(checker: &Texture2D, pts: &[Vec2]) {
    if pts.len() < 3 {
        return;
    }
    let mut cx = 0.0f32;
    let mut cy = 0.0f32;
    for p in pts {
        cx += p.x;
        cy += p.y;
    }
    cx /= pts.len() as f32;
    cy /= pts.len() as f32;
    let base_x = ((cx - 256.0).floor() as i32 & !1) as f32;
    let base_y = ((cy - 256.0).floor() as i32 & !1) as f32;

    let mut vertices = Vec::with_capacity(pts.len() + 1);
    let uv_of = |p: Vec2| {
        vec2(
            ((p.x - base_x) / 512.0).clamp(0.002, 0.998),
            ((p.y - base_y) / 512.0).clamp(0.002, 0.998),
        )
    };
    let c_pt = vec2(cx, cy);
    vertices.push(Vertex::new2(c_pt.extend(0.), uv_of(c_pt), WHITE));
    for &p in pts {
        vertices.push(Vertex::new2(p.extend(0.), uv_of(p), WHITE));
    }
    let mut indices = Vec::with_capacity(pts.len() * 3);
    for i in 0..pts.len() {
        let a = (i + 1) as u16;
        let b = ((i + 1) % pts.len() + 1) as u16;
        indices.extend_from_slice(&[0, a, b]);
    }
    draw_mesh(&Mesh {
        vertices,
        indices,
        texture: Some(checker.clone()),
    });
}

/// Draw a screen-space ellipse filled with an exact 1x1 screen-pixel 50% checkerboard dither.
pub fn draw_dither_ellipse(checker: &Texture2D, center: Vec2, rx: f32, ry: f32) {
    if rx < 1.0 || ry < 1.0 {
        return;
    }
    let mut pts = [Vec2::ZERO; 12];
    for (i, slot) in pts.iter_mut().enumerate() {
        let a = (i as f32 / 12.0) * std::f32::consts::TAU;
        *slot = vec2(center.x + a.cos() * rx, center.y + a.sin() * ry);
    }
    draw_dither_poly(checker, &pts);
}

/// Hexagonal zig-zag golden-ochre flattened earth yard sprite (drawn under every building like snap_zoom1.png).
pub fn bake_hex_dirt_tex() -> Texture2D {
    let (w, h) = (96i32, 64i32);
    let mut px = vec![0u8; (w * h * 4) as usize];
    for y in 0..h {
        let ny = (y as f32 - h as f32 * 0.5) / (h as f32 * 0.44);
        for x in 0..w {
            let nx = (x as f32 - w as f32 * 0.5) / (w as f32 * 0.45);
            // Pointy-top foreshortened hexagonal norm matching our 6-sided axial hex cell!
            let hex_d = nx.abs().max(nx.abs() * 0.5 + ny.abs() * 0.88);
            let g = rand(x + 31, y + 17);
            let f = noise(x as f32 * 0.22, y as f32 * 0.22);
            let edge = hex_d + f * 0.22 + g * 0.09;
            if edge > 1.04 {
                continue;
            }
            let alpha = ((1.04 - edge) * 4.5).clamp(0., 1.);
            let rgb = if g > 0.24 {
                [202u8, 158, 78]
            } else if g < -0.25 {
                [98, 66, 26]
            } else {
                let d = (f * 34. + g * 18.) as i32;
                [
                    (166 + d).clamp(0, 255) as u8,
                    (120 + d * 3 / 4).clamp(0, 255) as u8,
                    (50 + d / 2).clamp(0, 255) as u8,
                ]
            };
            let k = ((y * w + x) * 4) as usize;
            px[k..k + 4].copy_from_slice(&[rgb[0], rgb[1], rgb[2], (alpha * 242.) as u8]);
        }
    }
    let tex = Texture2D::from_rgba8(w as u16, h as u16, &px);
    tex.set_filter(FilterMode::Nearest);
    tex
}

/// Mottled mossy olive-green carved stone panel texture matching Settlers IV's sidebar (`snap_ui.png`).
pub fn bake_sidebar_stone_tex() -> Texture2D {
    let (w, h) = (128i32, 128i32);
    let mut px = vec![0u8; (w * h * 4) as usize];
    for y in 0..h {
        for x in 0..w {
            let g = rand(x + 91, y + 47);
            let f = noise(x as f32 * 0.14, y as f32 * 0.14);
            let m = noise(x as f32 * 0.05 + 4.2, y as f32 * 0.05 - 1.7);
            let v = f * 18. + m * 22. + g * 10.;
            let r = (66. + v * 0.85).clamp(28., 108.) as u8;
            let gr = (79. + v * 0.95).clamp(36., 122.) as u8;
            let b = (41. + v * 0.55).clamp(18., 72.) as u8;
            let k = ((y * w + x) * 4) as usize;
            px[k..k + 4].copy_from_slice(&[r, gr, b, 255]);
        }
    }
    let tex = Texture2D::from_rgba8(w as u16, h as u16, &px);
    tex.set_filter(FilterMode::Nearest);
    tex
}

/// Tracks Settlers IV-style explored shroud & live vision, and renders the 3D Gouraud-shaded hex-triangle terrain mesh.
pub struct FogState {
    explored: Vec<f32>,
    visible: Vec<f32>,
    sun: Vec<f32>,
}

impl FogState {
    pub fn new() -> Self {
        let len = SIDE_LEN * SIDE_LEN;
        let mut sun = vec![1.0f32; len];
        for r in -N..=N {
            for q in -N..=N {
                let idx = (r + N) as usize * SIDE_LEN + (q + N) as usize;
                let eps = 0.65;
                let qf = q as f32;
                let rf = r as f32;
                let dh_q = elev_at(vec2(qf + eps, rf)) - elev_at(vec2(qf - eps, rf));
                let dh_r = elev_at(vec2(qf, rf + eps)) - elev_at(vec2(qf, rf - eps));
                // NW top-left sunlight -> SE slopes brighten, NW slopes shade into rich emerald.
                let slope_lit = 0.83 + (dh_q * 0.16 + dh_r * 0.22);
                // Smooth outer 3-hex vignette to pitch-black #050703 background like snap000000.jpg.
                let rim = ((N - q.abs().max(r.abs())) as f32 / 3.0).clamp(0., 1.);
                sun[idx] = slope_lit.clamp(0.52, 1.0) * rim;
            }
        }
        Self {
            explored: vec![0.24; len],
            visible: vec![0.24; len],
            sun,
        }
    }

    #[inline]
    fn idx(p: IVec2) -> Option<usize> {
        if p.x.abs() <= N && p.y.abs() <= N {
            Some((p.y + N) as usize * SIDE_LEN + (p.x + N) as usize)
        } else {
            None
        }
    }

    pub fn vis_at(&self, p: IVec2) -> f32 {
        Self::idx(p).map_or(0.0, |i| self.visible[i])
    }

    fn stamp(&mut self, center: IVec2, full_r: i32, fade_r: i32) {
        let r_max = fade_r;
        let full_r2 = full_r * full_r;
        let fade_r2 = fade_r * fade_r;
        for dr in -r_max..=r_max {
            let py = center.y + dr;
            if py.abs() > N {
                continue;
            }
            for dq in -r_max..=r_max {
                let px = center.x + dq;
                if px.abs() > N {
                    continue;
                }
                let d2 = dq * dq + dq * dr + dr * dr;
                if d2 > fade_r2 {
                    continue;
                }
                let v = if d2 <= full_r2 {
                    1.0
                } else {
                    let d = (d2 as f32).sqrt();
                    let t = ((fade_r as f32 - d) / (fade_r - full_r).max(1) as f32).clamp(0., 1.);
                    0.24 + 0.76 * t * t * (3. - 2. * t)
                };
                let i = (py + N) as usize * SIDE_LEN + (px + N) as usize;
                if v > self.visible[i] {
                    self.visible[i] = v;
                }
                if v > self.explored[i] {
                    self.explored[i] = self.explored[i].max(0.54 * v);
                }
            }
        }
    }

    // Normal play retains the existing unrestricted visibility rules.
    pub fn fully_visible() -> Self {
        let mut terrain = Self::new();
        terrain.visible.fill(1.);
        terrain
    }

    pub fn update(&mut self, world: &World) {
        for (v, &e) in self.visible.iter_mut().zip(self.explored.iter()) {
            *v = e;
        }
        // Central Depot & starting valley vision
        self.stamp(IVec2::ZERO, 17, 22);
        for s in &world.sites {
            let (r0, r1) = if !s.is_built() {
                (7, 11)
            } else if s.kind == 8 && s.garrison > 0 {
                (14, 18)
            } else {
                (10, 14)
            };
            self.stamp(s.pos, r0, r1);
        }
        for t in &world.enemy.towers {
            if t.owner == PLAYER {
                self.stamp(t.pos, 14, 18);
            }
        }
        for w in &world.workers {
            self.stamp(crate::sim::hex_round(w.pos), 6, 9);
        }
        for u in &world.soldiers {
            if u.faction == PLAYER {
                self.stamp(crate::sim::hex_round(u.pos), 8, 12);
            }
        }
    }

    /// Render the 64x64 hex grid as 16 chunks of 16x16 cells (each 289 vertices, 1,536 indices — safely below Macroquad's batch limit).
    /// Each cell `(q, r)` splits into two equilateral hex triangles `[(q,r), (q+1,r), (q,r+1)]` and `[(q+1,r), (q+1,r+1), (q,r+1)]`!
    pub fn draw_terrain(
        &self,
        tex: &Texture2D,
        screen_elev: impl Fn(Vec2) -> Vec2,
        view_w: f32,
        view_h: f32,
    ) {
        const CHUNK: i32 = 16;
        let v_side = (CHUNK + 1) as usize;
        let mut vertices = Vec::with_capacity(v_side * v_side);
        let mut indices = Vec::with_capacity((CHUNK * CHUNK * 6) as usize);
        for dr in 0..CHUNK as usize {
            for dq in 0..CHUNK as usize {
                let i00 = (dr * v_side + dq) as u16;
                let i10 = i00 + 1;
                let i01 = i00 + v_side as u16;
                let i11 = i01 + 1;
                // Diagonal (q+1, r) -- (q, r+1) forms the 3 equilateral 60° Settlers IV triangle edges!
                indices.extend_from_slice(&[i00, i10, i01, i10, i11, i01]);
            }
        }

        for cr in (-N..N).step_by(CHUNK as usize) {
            for cq in (-N..N).step_by(CHUNK as usize) {
                // Quick chunk bounding-box frustum cull
                let c0 = screen_elev(vec2(cq as f32, cr as f32));
                let c1 = screen_elev(vec2((cq + CHUNK) as f32, cr as f32));
                let c2 = screen_elev(vec2(cq as f32, (cr + CHUNK) as f32));
                let c3 = screen_elev(vec2((cq + CHUNK) as f32, (cr + CHUNK) as f32));
                let min_x = c0.x.min(c1.x).min(c2.x).min(c3.x);
                let max_x = c0.x.max(c1.x).max(c2.x).max(c3.x);
                let min_y = c0.y.min(c1.y).min(c2.y).min(c3.y) - 60.0;
                let max_y = c0.y.max(c1.y).max(c2.y).max(c3.y) + 60.0;
                if max_x < 0.0 || min_x > view_w || max_y < 0.0 || min_y > view_h {
                    continue;
                }

                vertices.clear();
                for dr in 0..=CHUNK {
                    let r = cr + dr;
                    for dq in 0..=CHUNK {
                        let q = cq + dq;
                        let qf = q as f32;
                        let rf = r as f32;
                        let pos = screen_elev(vec2(qf, rf));
                        let uv = vertex_uv(qf, rf);
                        let gi = (r + N) as usize * SIDE_LEN + (q + N) as usize;
                        let shade = (self.sun[gi] * self.visible[gi]).clamp(0., 1.);
                        let b = (shade * 255.0) as u8;
                        // Slight cool-olive tint in deep fog shroud like Settlers IV
                        let col = Color::from_rgba(b, b, (shade * shade * 245.0) as u8, 255);
                        vertices.push(Vertex::new2(pos.extend(0.), uv, col));
                    }
                }
                draw_mesh(&Mesh {
                    vertices: vertices.clone(),
                    indices: indices.clone(),
                    texture: Some(tex.clone()),
                });
            }
        }
    }
}
