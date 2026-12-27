use crate::ground::{ELEV_PX, HEX_H, HEX_W, elev_at};
use macroquad::prelude::*;

pub fn flat(p: Vec2) -> Vec2 {
    vec2((p.x + p.y * 0.5) * HEX_W, p.y * HEX_H)
}

pub fn direction(p: Vec2) -> Vec2 {
    let r = p.y / HEX_H;
    vec2(p.x / HEX_W - r * 0.5, r)
}

// Interpolate the same two triangles per cell as draw_terrain. A worker
// between vertices then stands on the rendered surface, even on a ridge.
pub fn project(p: Vec2) -> Vec2 {
    let mut origin = p.floor();
    let mut f = p - origin;
    let mut sign = 1.;
    if f.x + f.y > 1. {
        origin += Vec2::ONE;
        f = Vec2::ONE - f;
        sign = -1.;
    }
    let mut h = elev_at(origin) * (1. - f.x - f.y);
    if f.x > 0. {
        h += f.x * elev_at(origin + Vec2::X * sign);
    }
    if f.y > 0. {
        h += f.y * elev_at(origin + Vec2::Y * sign);
    }
    flat(p) - Vec2::Y * (h * ELEV_PX)
}

pub fn unproject(pixel: Vec2) -> Vec2 {
    // At fixed screen x the height-adjusted row coordinate is monotonic.
    let p = direction(pixel);
    if project(p).y == pixel.y {
        return p;
    }
    let mut lo = -4.;
    let mut hi = 4.;
    let axis = vec2(-0.5, 1.);
    for _ in 0..20 {
        let mid = (lo + hi) * 0.5;
        if project(p + axis * mid).y < pixel.y {
            lo = mid
        } else {
            hi = mid
        }
    }
    p + axis * ((lo + hi) * 0.5)
}

#[test]
fn terrain_round_trip() {
    use crate::sim::{N, hex_round};
    for r in -N..=N {
        for q in -N..=N {
            let cell = ivec2(q, r);
            for offset in [
                Vec2::ZERO,
                vec2(0.26, 0.369),
                vec2(0.26, 0.371),
                vec2(-0.15, -0.45),
            ] {
                let p = cell.as_vec2() + offset;
                let hit = unproject(project(p));
                assert!(hit.distance(p) < 0.001, "{p:?} -> {hit:?}");
                assert_eq!(hex_round(hit), hex_round(p));
            }
        }
    }
}
