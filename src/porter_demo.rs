use super::*;

// Two parallel lanes along the axial q direction. Stagger the return trip
// slightly in depth so loaded and empty workers can pass each other.
fn sample(distance: f32, lane: usize) -> Worker {
    let phase = distance.rem_euclid(16.);
    let loaded = phase < 8.;
    let along = 4. - (phase - 8.).abs();
    let turn = ((along.abs() - 3.4) / 0.6).max(0.) * std::f32::consts::FRAC_PI_2;
    let x = along.clamp(-3.4, 3.4) + along.signum() * 0.4 * turn.sin();
    let r = lane as f32 * 2. - 0.5 + turn.cos() * if loaded { 0.4 } else { -0.4 };
    let mut worker = Worker::new(vec2(x - r * 0.5, r));
    worker.job = if loaded {
        Job::Deliver(0)
    } else {
        Job::Collect(0)
    };
    // draw_worker expects facing in the axial basis.
    worker.facing = projection::direction(vec2(
        if loaded { turn.cos() } else { -turn.cos() },
        -along.signum() * turn.sin(),
    ));
    worker.moving = true;
    worker.stride = distance * std::f32::consts::TAU;
    worker
}

pub async fn run(
    ground_tex: &Texture2D,
    original: &Texture2D,
    sprite: impl Fn(usize, Vec2, f32, Color),
    text: impl Fn(&str, f32, f32, u16, u32),
) {
    let matte = matte_sheet();
    let checker = ground::bake_checker_tex();
    let mut fog = ground::FogState::new();
    fog.update(&World::village());
    let mut zoom = 1.5_f32;
    let mut mode = 0;
    let mut paused = false;
    let mut distance = 1.;
    let capture = std::env::args().any(|a| a == "--capture");
    let mut warmup = 3;
    loop {
        if is_key_pressed(KeyCode::Escape) {
            break;
        }
        if is_key_pressed(KeyCode::Tab) {
            mode = (mode + 1) % 3;
        }
        if is_key_pressed(KeyCode::Space) {
            paused = !paused;
        }
        let wheel = mouse_wheel().1;
        if wheel != 0. {
            zoom = (zoom * 1.15_f32.powf(wheel.signum())).clamp(0.65, 5.);
        }
        if is_key_pressed(KeyCode::Key1) {
            zoom = 1.;
        }
        if !paused && !capture {
            distance = (distance + get_frame_time().min(0.05) * 1.6) % 16.;
        }
        let (w, h) = (screen_width(), screen_height());
        let project = |p: Vec2| vec2(w * 0.5, h * 0.54) + zoom * projection::project(p);
        clear_background(c(0x243322));
        fog.draw_terrain(ground_tex, project, w, h);
        for (x, id) in [(-4.6, 4), (4.6, 0)] {
            let p = project(vec2(x, -1.));
            draw_building_base(&checker, p, 1., zoom);
            sprite(id, p, 118. * zoom, WHITE);
        }
        for lane in 0..2 {
            let updated = mode == 2 || (mode == 0 && lane == 1);
            let sheet = if updated { &matte } else { original };
            let mut workers = [0., 4., 8., 12.].map(|offset| sample(distance + offset, lane));
            workers.sort_by(|a, b| project(a.pos).y.total_cmp(&project(b.pos).y));
            for worker in workers {
                draw_worker(
                    sheet,
                    &worker,
                    project(worker.pos),
                    zoom,
                    0,
                    WHITE,
                    Some(&checker),
                );
            }
        }
        draw_rectangle(0., 0., w, 76., c(0x17221e));
        let label = [
            "Fent az eredeti, lent a matt",
            "Mindkét sor eredeti",
            "Mindkét sor matt",
        ][mode];
        text(
            &format!("Hordárok   /   {label}   /   {zoom:.2}×"),
            20.,
            30.,
            22,
            0xffdb94,
        );
        let action = if paused { "folytatás" } else { "szünet" };
        text(
            &format!(
                "Tab   váltás      Görgő   nagyítás      1   alapméret      Szóköz   {action}      Esc   kilépés"
            ),
            20.,
            59.,
            16,
            0xe6ebdf,
        );
        if capture {
            if warmup == 0 {
                get_screen_data().export_png("porter-game.png");
                break;
            }
            warmup -= 1;
        }
        next_frame().await;
    }
}

#[test]
fn turns_keep_porters_on_track() {
    for end in [8., 16.] {
        let before = sample(end - 0.001, 0);
        let after = sample(end + 0.001, 0);
        assert!(before.pos.distance(after.pos) < 0.01);
        assert!(before.facing.dot(after.facing) > 0.);
        assert_ne!(
            matches!(before.job, Job::Deliver(_)),
            matches!(after.job, Job::Deliver(_))
        );
    }
}
