// Fixed display slots. A full stack represents the remainder of a larger inventory.
use crate::c;
use macroquad::prelude::*;

pub fn logs(p: Vec2, n: u32, z: f32) {
    let shown = n.min(10);
    const OFFSETS: [(f32, f32); 10] = [
        (-16., 0.),
        (-8., 0.),
        (0., 0.),
        (8., 0.),
        (-12., -6.),
        (-4., -6.),
        (4., -6.),
        (-8., -12.),
        (0., -12.),
        (-4., -18.),
    ];
    for &(ox, oy) in &OFFSETS[..shown as usize] {
        let b = p + vec2(ox, oy) * z;
        let end = b + vec2(15., -7.5) * z;
        draw_line(b.x, b.y, end.x, end.y, 7.6 * z, c(0x512910));
        draw_line(b.x, b.y, end.x, end.y, 4.8 * z, c(0x996036));
        draw_circle(b.x, b.y, 3.8 * z, c(0x623411));
        draw_circle(b.x, b.y, 2.8 * z, c(0xe4ac67));
        draw_circle(b.x, b.y, 1.2 * z, c(0xb57541))
    }
}
pub fn boards(p: Vec2, n: u32, z: f32) {
    for i in 0..n.min(8) {
        let b = p - vec2(12., i as f32 * 3.5) * z;
        draw_line(b.x, b.y, b.x + 25. * z, b.y - 10. * z, 5. * z, c(0x77431b));
        draw_line(
            b.x,
            b.y - 1. * z,
            b.x + 25. * z,
            b.y - 11. * z,
            3. * z,
            c(0xf8c878),
        )
    }
}
pub fn food(p: Vec2, n: u32, z: f32) {
    for i in 0..n.min(4) {
        let b = p + vec2(
            (i % 2) as f32 * 14. - 7. + (i / 2) as f32 * 4.,
            (i / 2) as f32 * 7. - 5.,
        ) * z;
        draw_ellipse(b.x, b.y, 7. * z, 6. * z, 0., c(0x764421));
        for j in 0..3 {
            draw_ellipse_lines(
                b.x,
                b.y - j as f32 * 2. * z,
                6. * z,
                3. * z,
                0.,
                1.4 * z,
                c(0xdc9853),
            )
        }
        draw_ellipse(b.x, b.y - 5. * z, 6. * z, 3. * z, 0., c(0xffdb73));
        for j in -1..=1 {
            draw_circle(
                b.x + j as f32 * 3. * z,
                b.y - 7. * z,
                2. * z,
                c(if j == 0 { 0x9ca935 } else { 0xbf4023 }),
            )
        }
    }
}

pub fn stone(p: Vec2, n: u32, z: f32) {
    let shown = n.min(8);
    const OFFSETS: [(f32, f32); 8] = [
        (-15., 0.),
        (-5., 0.),
        (5., 0.),
        (15., 0.),
        (-10., -6.),
        (0., -6.),
        (10., -6.),
        (0., -12.),
    ];
    for &(ox, oy) in &OFFSETS[..shown as usize] {
        let b = p + vec2(ox, oy) * z;
        draw_rectangle(b.x - 5. * z, b.y - 4. * z, 10. * z, 6. * z, c(0x63696d));
        draw_rectangle(b.x - 4. * z, b.y - 4. * z, 8. * z, 3. * z, c(0xa5adb2));
        draw_rectangle_lines(b.x - 5. * z, b.y - 4. * z, 10. * z, 6. * z, 1., c(0x363b3f));
    }
}

pub fn pile(p: Vec2, stack: crate::piles::Pile, z: f32) {
    use crate::{
        piles::Item,
        sim::{Kit, Mat, Tool},
    };
    match stack.item {
        Item::Material(Mat::Log) => logs(p, stack.count, z),
        Item::Material(Mat::Board) => boards(p, stack.count, z),
        Item::Material(Mat::Stone) => stone(p, stack.count, z),
        item => {
            for i in 0..stack.count.min(6) {
                let b = p + vec2(-13. + (i % 3) as f32 * 6., 5. - (i / 3) as f32 * 6.) * z;
                let tip = b + vec2(23., -10.) * z;
                let bar =
                    |a: Vec2, b: Vec2, r: f32, col| draw_line(a.x, a.y, b.x, b.y, r * z, c(col));
                let blade = |a: Vec2, b: Vec2, d: Vec2| {
                    let [a, b, d] = [a, b, d].map(|v| tip + v * z);
                    draw_triangle(a, b, d, c(0x465465));
                    bar(a, b, 1.5, 0x26303b);
                    bar(b, d, 2., 0xfff0cc);
                    bar(d, a, 1., 0x9caec0);
                };
                bar(b + Vec2::Y * 2. * z, tip + Vec2::Y * 2. * z, 6., 0x36351a);
                bar(b, tip, 4., 0x472510);
                bar(b - Vec2::Y * z, tip - Vec2::Y * z, 1.6, 0xf5b755);
                match item {
                    Item::Kit(Kit::Spade) => {
                        blade(vec2(-2., -3.), vec2(8., -6.), vec2(10., 0.));
                        blade(vec2(-2., -3.), vec2(10., 0.), vec2(2., 3.));
                        bar(b - vec2(2., 3.) * z, b + vec2(2., 3.) * z, 2., 0xffc880);
                    }
                    Item::Tool(Tool::Axe) => blade(vec2(-3., -4.), vec2(9., 3.), vec2(0., 6.)),
                    Item::Tool(Tool::Pick) => blade(vec2(-5., -7.), vec2(6., 6.), vec2(-2., 2.)),
                    Item::Tool(Tool::Scythe) => blade(Vec2::ZERO, vec2(-8., -5.), vec2(-18., -3.)),
                    Item::Tool(Tool::Saw) => blade(vec2(-20., 6.), vec2(0., -4.), vec2(1., 1.)),
                    _ => {
                        let a = tip - vec2(3., 5.) * z;
                        let d = tip + vec2(3., 5.) * z;
                        bar(a, d, 8., 0x252328);
                        bar(a, d, 5., 0x727d89);
                        bar(a - Vec2::X * z, d - Vec2::X * z, 1.5, 0xffedc4);
                    }
                }
            }
        }
    }
}

pub fn building_site(s: &crate::sim::Site, p: Vec2, z: f32) {
    use crate::sim::Construction::*;
    let f = s.phase_progress();
    let level = match s.construction {
        Some(Digging) => f,
        Some(Level | Hammering) => 1.,
        _ => 0.,
    };
    let frame = if s.construction == Some(Hammering) {
        f
    } else {
        0.
    };
    let line = |a: Vec2, b: Vec2, width, col| {
        let a = p + a * z;
        let b = p + b * z;
        draw_line(a.x, a.y, b.x, b.y, width * z, c(col));
    };
    for i in 0..13 {
        let d = vec2(3., 1.5) * i as f32;
        let a = vec2(-36., 0.) + d;
        let b = vec2(0., -18.) + d;
        let dug = (i as f32) < level * 13.;
        line(a, b, 4., if dug { 0x916138 } else { 0x59492a });
        line(a, b, 1.2, if dug { 0xc28b52 } else { 0x9a7848 });
    }
    let corners = [vec2(-35., 0.), vec2(0., -17.), vec2(35., 0.), vec2(0., 17.)];
    let h = Vec2::Y * (7. + 29. * (frame * 1.6).min(1.));
    for (i, &a) in corners.iter().enumerate() {
        let b = corners[(i + 1) % 4];
        line(a, b, if level == 1. { 4. } else { 1. }, 0x392215);
        line(a - Vec2::Y, b - Vec2::Y, 1.2, 0xecc17a);
        line(a, a - h, 4., 0x3e2418);
        line(a - Vec2::X, a - h - Vec2::X, 1.5, 0xf1b967);
        if frame > 0.22 {
            line(a - h, b - h, 3., 0x68401d);
            line(a, b - h, 2., 0xc48e45);
        }
        if frame > 0.65 {
            line(a - h, vec2(0., -58.), 3., 0x663217);
        }
    }
    if frame > 0.75 {
        draw_triangle(
            p + (corners[0] - h) * z,
            p + (corners[3] - h) * z,
            p - Vec2::Y * 58. * z,
            c(0xad4b28),
        );
    }
    draw_rectangle(p.x - 22. * z, p.y + 22. * z, 44. * z, 4. * z, c(0x211d14));
    draw_rectangle(
        p.x - 21. * z,
        p.y + 23. * z,
        42. * z * f,
        2. * z,
        c(if frame > 0. { 0x91e2ba } else { 0xffcd6c }),
    );
}
