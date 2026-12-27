use std::f32::consts::TAU;

pub const MUSIC_RATE: u32 = 22_050;

pub struct MusicTrack {
    pub title: &'static str,
    pub duration: f32,
    pub samples: Vec<f32>,
}

struct Rng(u32);
impl Rng {
    fn next(&mut self) -> f32 {
        self.0 = self.0.wrapping_mul(1664525).wrapping_add(1013904223);
        (self.0 >> 8) as f32 / ((1u32 << 24) as f32) * 2. - 1.
    }
}

#[inline]
fn midi(note: i32) -> f32 {
    440.0 * 2.0f32.powf((note - 69) as f32 / 12.0)
}

#[inline]
fn add_sample(buf: &mut [f32], idx: usize, v: f32) {
    if let Some(s) = buf.get_mut(idx) {
        *s += v;
    }
}

fn soft_limit(buf: &mut [f32], peak_target: f32) {
    let mut peak = 0.0f32;
    for &s in buf.iter() {
        peak = peak.max(s.abs());
    }
    if peak < 1e-4 {
        return;
    }
    let scale = (peak_target / peak).min(1.6);
    for s in buf.iter_mut() {
        *s = (*s * scale).tanh() * 0.92;
    }
    // Gentle 40 ms fade-in and 250 ms fade-out to avoid clicks.
    let fi = (MUSIC_RATE as f32 * 0.04) as usize;
    let fo = (MUSIC_RATE as f32 * 0.25) as usize;
    let n = buf.len();
    for (i, s) in buf.iter_mut().enumerate().take(fi.min(n)) {
        *s *= i as f32 / fi as f32;
    }
    for i in 0..fo.min(n) {
        buf[n - 1 - i] *= i as f32 / fo as f32;
    }
}

/// Deep Carpathian frame drum (`dob`).
fn hit_dob(buf: &mut [f32], start: f32, gain: f32, pitch_hi: f32, pitch_lo: f32) {
    let i0 = (start * MUSIC_RATE as f32) as usize;
    let len = (0.28 * MUSIC_RATE as f32) as usize;
    let mut phase = 0.0f32;
    let mut rng = Rng(17 + i0 as u32);
    for k in 0..len {
        let t = k as f32 / MUSIC_RATE as f32;
        let freq = pitch_lo + (pitch_hi - pitch_lo) * (-t * 24.).exp();
        phase += TAU * freq / MUSIC_RATE as f32;
        let body = phase.sin() * (-t * 11.5).exp();
        let slap = rng.next() * (-t * 85.).exp() * 0.16;
        add_sample(buf, i0 + k, (body + slap) * gain);
    }
}

/// Crisp wooden rim slap / hand drum edge.
fn hit_rim(buf: &mut [f32], start: f32, gain: f32) {
    let i0 = (start * MUSIC_RATE as f32) as usize;
    let len = (0.09 * MUSIC_RATE as f32) as usize;
    let mut rng = Rng(59 + i0 as u32);
    let mut lp = 0.0f32;
    for k in 0..len {
        let t = k as f32 / MUSIC_RATE as f32;
        lp += (rng.next() - lp) * 0.42;
        let click = (TAU * 520. * t).sin() * (-t * 62.).exp() * 0.55;
        let skin = lp * (-t * 48.).exp() * 0.6;
        add_sample(buf, i0 + k, (click + skin) * gain);
    }
}

/// Subtle shaker / tambourine pulse.
fn hit_shaker(buf: &mut [f32], start: f32, gain: f32) {
    let i0 = (start * MUSIC_RATE as f32) as usize;
    let len = (0.065 * MUSIC_RATE as f32) as usize;
    let mut rng = Rng(91 + i0 as u32);
    let mut prev = 0.0f32;
    for k in 0..len {
        let t = k as f32 / MUSIC_RATE as f32;
        let raw = rng.next();
        let hp = raw - prev * 0.72;
        prev = raw;
        let env = (t / 0.006).min(1.) * (-t * 48.).exp();
        add_sample(buf, i0 + k, hp * env * gain);
    }
}

/// Warm plucked `koboz` / `citera` string.
fn pluck_koboz(buf: &mut [f32], start: f32, note: i32, dur: f32, gain: f32, bright: f32) {
    let i0 = (start * MUSIC_RATE as f32) as usize;
    let len = (dur * MUSIC_RATE as f32) as usize;
    let f = midi(note);
    let mut rng = Rng(137 + i0 as u32);
    for k in 0..len {
        let t = k as f32 / MUSIC_RATE as f32;
        let atk = (t / 0.004).min(1.);
        let env = atk * (-t * 5.2).exp();
        let h2 = (-t * (11.5 - bright * 4.)).exp();
        let h3 = (-t * (18. - bright * 5.)).exp();
        let s = (TAU * f * t).sin() * 0.62
            + (TAU * f * 2. * t).sin() * (0.28 + bright * 0.14) * h2
            + (TAU * f * 3. * t).sin() * (0.12 + bright * 0.12) * h3
            + (TAU * f * 4. * t).sin() * 0.05 * (-t * 24.).exp();
        let pick = rng.next() * (-t * 140.).exp() * (0.09 + bright * 0.08);
        add_sample(buf, i0 + k, (s * env + pick) * gain);
    }
}

/// Strummed koboz chord (slight upward roll across strings).
fn strum_koboz(buf: &mut [f32], start: f32, notes: &[i32], dur: f32, gain: f32) {
    for (j, &n) in notes.iter().enumerate() {
        pluck_koboz(buf, start + j as f32 * 0.014, n, dur, gain * 0.65, 0.35);
    }
}

/// Breathy `tilinkó` / wooden folk flute.
fn play_flute(buf: &mut [f32], start: f32, note: i32, dur: f32, gain: f32) {
    let i0 = (start * MUSIC_RATE as f32) as usize;
    let len = (dur * MUSIC_RATE as f32) as usize;
    let f = midi(note);
    let mut rng = Rng(211 + i0 as u32);
    let mut lp = 0.0f32;
    let mut phase = 0.0f32;
    for k in 0..len {
        let t = k as f32 / MUSIC_RATE as f32;
        let atk = (t / 0.032).min(1.);
        let rel = ((dur - t) / 0.055).clamp(0., 1.);
        let vib = if t > 0.09 {
            (TAU * 5.2 * t).sin() * 0.0055 * ((t - 0.09) / 0.12).min(1.)
        } else {
            0.
        };
        phase += TAU * f * (1. + vib) / MUSIC_RATE as f32;
        lp += (rng.next() - lp) * 0.28;
        let tone = phase.sin() * 0.72 + (phase * 2.).sin() * 0.19 + (phase * 3.).sin() * 0.05;
        let breath = lp * (0.04 + 0.06 * (-t * 18.).exp());
        add_sample(buf, i0 + k, (tone + breath) * atk * rel * gain);
    }
}

/// Woody-brassy `tárogató` / hunting horn call.
fn play_horn(buf: &mut [f32], start: f32, note: i32, dur: f32, gain: f32) {
    let i0 = (start * MUSIC_RATE as f32) as usize;
    let len = (dur * MUSIC_RATE as f32) as usize;
    let f = midi(note);
    let mut phase = 0.0f32;
    for k in 0..len {
        let t = k as f32 / MUSIC_RATE as f32;
        let atk = (t / 0.055).min(1.);
        let rel = ((dur - t) / 0.09).clamp(0., 1.);
        let vib = (TAU * 4.5 * t).sin() * 0.004 * (t / 0.18).min(1.);
        phase += TAU * f * (1. + vib) / MUSIC_RATE as f32;
        let warm = (phase.sin() * 0.52
            + (phase * 2.).sin() * 0.30
            + (phase * 3.).sin() * 0.17
            + (phase * 4.).sin() * 0.08 * (-t * 4.).exp())
            * (0.85 + 0.15 * (-t * 6.).exp());
        add_sample(buf, i0 + k, warm * atk * rel * gain);
    }
}

/// Track 0 – "Völgyi tánc" (lively Carpathian dance, 114 BPM, ~34 s).
fn build_volgyi_tanc() -> MusicTrack {
    let bpm = 114.0f32;
    let beat = 60.0 / bpm;
    let bars = 16; // 64 beats ≈ 33.7 s
    let duration = bars as f32 * 4.0 * beat + 0.8;
    let mut buf = vec![0.0f32; (duration * MUSIC_RATE as f32) as usize];

    // D Dorian chord progression (bars 0..16).
    let chords: [&[i32]; 4] = [
        &[50, 57, 62, 65], // Dm
        &[48, 55, 60, 64], // C
        &[46, 53, 58, 62], // Bb / G
        &[45, 52, 57, 61], // A
    ];
    let prog = [0, 0, 1, 0, 2, 1, 0, 3, 0, 1, 0, 2, 0, 1, 3, 0];

    for (bar, &ci) in prog.iter().enumerate() {
        let bt = bar as f32 * 4.0 * beat;
        // Driving syncopated Hungarian frame drum pattern.
        hit_dob(&mut buf, bt, 0.34, 140., 56.);
        hit_rim(&mut buf, bt + beat * 1.0, 0.17);
        hit_dob(&mut buf, bt + beat * 1.5, 0.19, 130., 62.);
        hit_dob(&mut buf, bt + beat * 2.0, 0.30, 138., 54.);
        hit_rim(&mut buf, bt + beat * 3.0, 0.19);
        if bar % 2 == 1 {
            hit_rim(&mut buf, bt + beat * 3.5, 0.12);
        }
        for s in 0..8 {
            hit_shaker(
                &mut buf,
                bt + s as f32 * 0.5 * beat,
                if s % 2 == 0 { 0.045 } else { 0.028 },
            );
        }
        // Bouncy koboz bass + chord chop.
        let ch = chords[ci];
        pluck_koboz(&mut buf, bt, ch[0], beat * 0.9, 0.24, 0.2);
        strum_koboz(&mut buf, bt + beat * 0.5, &ch[1..], beat * 0.55, 0.11);
        pluck_koboz(&mut buf, bt + beat * 1.0, ch[1], beat * 0.6, 0.16, 0.25);
        strum_koboz(&mut buf, bt + beat * 1.5, &ch[1..], beat * 0.5, 0.12);
        pluck_koboz(&mut buf, bt + beat * 2.0, ch[0], beat * 0.9, 0.22, 0.2);
        strum_koboz(&mut buf, bt + beat * 2.5, &ch[1..], beat * 0.55, 0.12);
        strum_koboz(&mut buf, bt + beat * 3.0, &ch[1..], beat * 0.45, 0.11);
        if bar % 4 == 3 {
            pluck_koboz(&mut buf, bt + beat * 3.5, ch[0] + 7, beat * 0.5, 0.16, 0.4);
        }
    }

    // Playful tilinkó flute melody: (beat_offset, midi_note, duration_in_beats).
    let melody_a: &[(f32, i32, f32)] = &[
        (0.0, 62, 1.0),
        (1.0, 65, 0.5),
        (1.5, 67, 0.5),
        (2.0, 69, 1.5),
        (3.5, 67, 0.5),
        (4.0, 65, 1.0),
        (5.0, 64, 0.5),
        (5.5, 62, 0.5),
        (6.0, 60, 1.0),
        (7.0, 62, 1.0),
        (8.0, 67, 1.0),
        (9.0, 69, 0.5),
        (9.5, 72, 0.5),
        (10.0, 74, 1.5),
        (11.5, 72, 0.5),
        (12.0, 69, 1.0),
        (13.0, 67, 0.5),
        (13.5, 65, 0.5),
        (14.0, 64, 1.0),
        (15.0, 62, 1.0),
    ];
    let melody_b: &[(f32, i32, f32)] = &[
        (0.0, 74, 1.0),
        (1.0, 72, 0.5),
        (1.5, 69, 0.5),
        (2.0, 72, 1.0),
        (3.0, 67, 1.0),
        (4.0, 69, 0.5),
        (4.5, 70, 0.5),
        (5.0, 69, 1.0),
        (6.0, 65, 1.0),
        (7.0, 64, 1.0),
        (8.0, 65, 0.5),
        (8.5, 67, 0.5),
        (9.0, 69, 1.0),
        (10.0, 72, 0.5),
        (10.5, 74, 0.5),
        (11.0, 76, 1.0),
        (12.0, 74, 1.5),
        (13.5, 69, 0.5),
        (14.0, 67, 0.5),
        (14.5, 65, 0.5),
        (15.0, 64, 1.0),
    ];
    // Bars 0..4: A, 4..8: A' (with horn doubling accent), 8..12: B, 12..16: A resolving.
    for &(o, n, d) in melody_a {
        play_flute(&mut buf, (o + 0.) * beat, n, d * beat * 0.94, 0.19);
        play_flute(&mut buf, (o + 16.) * beat, n, d * beat * 0.94, 0.21);
        play_flute(&mut buf, (o + 48.) * beat, n, d * beat * 0.94, 0.20);
        if o == 0.0 || o == 8.0 {
            play_horn(&mut buf, (o + 16.) * beat, n - 12, d * beat * 1.4, 0.10);
        }
    }
    for &(o, n, d) in melody_b {
        play_flute(&mut buf, (o + 32.) * beat, n, d * beat * 0.94, 0.22);
    }
    // Closing unison cadence.
    play_horn(&mut buf, 60.0 * beat, 50, beat * 3.5, 0.14);
    play_flute(&mut buf, 60.0 * beat, 62, beat * 3.5, 0.18);

    soft_limit(&mut buf, 0.85);
    MusicTrack {
        title: "Völgyi tánc",
        duration,
        samples: buf,
    }
}

/// Track 1 – "Ácsok és fafaragók" (industrious Settlers IV march, 104 BPM, ~37 s).
fn build_acsok_indulasa() -> MusicTrack {
    let bpm = 104.0f32;
    let beat = 60.0 / bpm;
    let bars = 16;
    let duration = bars as f32 * 4.0 * beat + 0.9;
    let mut buf = vec![0.0f32; (duration * MUSIC_RATE as f32) as usize];

    // G Dorian / heroic woodworker march.
    let bass_line: [i32; 16] = [
        43, 43, 41, 41, 46, 48, 43, 38, 43, 46, 48, 48, 45, 43, 41, 43,
    ];
    for (bar, &b) in bass_line.iter().enumerate() {
        let bt = bar as f32 * 4.0 * beat;
        // Steady marching dob + wooden block pulse.
        hit_dob(&mut buf, bt, 0.34, 128., 50.);
        hit_dob(&mut buf, bt + beat * 2.0, 0.28, 124., 52.);
        hit_rim(&mut buf, bt + beat * 1.0, 0.20);
        hit_rim(&mut buf, bt + beat * 3.0, 0.20);
        hit_rim(&mut buf, bt + beat * 3.5, 0.11);
        for s in 0..4 {
            hit_shaker(&mut buf, bt + s as f32 * beat + beat * 0.5, 0.042);
        }
        // Plucked bass ostinato.
        pluck_koboz(&mut buf, bt, b, beat * 0.85, 0.25, 0.18);
        pluck_koboz(&mut buf, bt + beat * 1.0, b + 7, beat * 0.65, 0.18, 0.28);
        pluck_koboz(&mut buf, bt + beat * 1.5, b + 12, beat * 0.5, 0.14, 0.35);
        pluck_koboz(&mut buf, bt + beat * 2.0, b, beat * 0.85, 0.23, 0.18);
        pluck_koboz(&mut buf, bt + beat * 3.0, b + 7, beat * 0.7, 0.19, 0.32);
    }

    // Call-and-response horn & flute theme.
    let horn_phrase: &[(f32, i32, f32)] = &[
        (0.0, 55, 1.0),
        (1.0, 58, 0.5),
        (1.5, 62, 0.5),
        (2.0, 62, 1.5),
        (3.5, 60, 0.5),
        (4.0, 58, 1.0),
        (5.0, 55, 1.0),
        (6.0, 57, 2.0),
        (16.0, 62, 1.0),
        (17.0, 65, 0.5),
        (17.5, 67, 0.5),
        (18.0, 67, 1.5),
        (19.5, 65, 0.5),
        (20.0, 62, 1.0),
        (21.0, 60, 1.0),
        (22.0, 55, 2.0),
        (48.0, 55, 1.0),
        (49.0, 58, 0.5),
        (49.5, 62, 0.5),
        (50.0, 65, 1.0),
        (51.0, 67, 1.0),
        (52.0, 62, 2.0),
        (54.0, 55, 2.0),
    ];
    for &(o, n, d) in horn_phrase {
        play_horn(&mut buf, o * beat, n, d * beat * 0.96, 0.15);
    }

    let flute_reply: &[(f32, i32, f32)] = &[
        (8.0, 67, 0.5),
        (8.5, 70, 0.5),
        (9.0, 74, 1.0),
        (10.0, 72, 0.5),
        (10.5, 70, 0.5),
        (11.0, 67, 1.0),
        (12.0, 70, 0.5),
        (12.5, 67, 0.5),
        (13.0, 65, 1.0),
        (14.0, 62, 1.5),
        (24.0, 70, 0.5),
        (24.5, 72, 0.5),
        (25.0, 74, 1.0),
        (26.0, 77, 1.0),
        (27.0, 74, 1.0),
        (28.0, 72, 0.5),
        (28.5, 70, 0.5),
        (29.0, 69, 1.0),
        (30.0, 67, 2.0),
        // Middle koboz+flute dance break (bars 8..12)
        (32.0, 74, 0.5),
        (32.5, 72, 0.5),
        (33.0, 70, 0.5),
        (33.5, 67, 0.5),
        (34.0, 69, 1.0),
        (35.0, 70, 1.0),
        (36.0, 72, 0.5),
        (36.5, 70, 0.5),
        (37.0, 69, 0.5),
        (37.5, 65, 0.5),
        (38.0, 67, 2.0),
        (40.0, 74, 0.5),
        (40.5, 77, 0.5),
        (41.0, 79, 1.0),
        (42.0, 77, 0.5),
        (42.5, 74, 0.5),
        (43.0, 72, 1.0),
        (44.0, 70, 1.0),
        (45.0, 69, 1.0),
        (46.0, 67, 2.0),
        // Final cadence echo
        (56.0, 67, 1.0),
        (57.0, 70, 0.5),
        (57.5, 74, 0.5),
        (58.0, 70, 1.0),
        (59.0, 67, 3.0),
    ];
    for &(o, n, d) in flute_reply {
        play_flute(&mut buf, o * beat, n, d * beat * 0.94, 0.19);
    }

    soft_limit(&mut buf, 0.84);
    MusicTrack {
        title: "Ácsok és fafaragók",
        duration,
        samples: buf,
    }
}

/// Track 2 – "Kárpáti szellő" (lyrical citera/flute interlude, 88 BPM, ~33 s).
fn build_karpati_szello() -> MusicTrack {
    let bpm = 88.0f32;
    let beat = 60.0 / bpm;
    let bars = 12;
    let duration = bars as f32 * 4.0 * beat + 1.0;
    let mut buf = vec![0.0f32; (duration * MUSIC_RATE as f32) as usize];

    let arps: [&[i32]; 6] = [
        &[52, 59, 64, 67], // Em
        &[50, 57, 62, 66], // D
        &[48, 55, 60, 64], // C
        &[47, 54, 59, 62], // Bm
        &[45, 52, 57, 60], // Am
        &[47, 54, 59, 63], // B
    ];
    let prog = [0, 1, 2, 0, 4, 3, 2, 5, 0, 1, 2, 0];
    for (bar, &ci) in prog.iter().enumerate() {
        let bt = bar as f32 * 4.0 * beat;
        let a = arps[ci];
        hit_dob(&mut buf, bt, 0.22, 118., 48.);
        if bar % 2 == 1 {
            hit_rim(&mut buf, bt + beat * 2.5, 0.11);
        }
        // Flowing 8th-note citera/koboz arpeggio.
        let pat = [0, 1, 2, 3, 2, 1, 2, 3];
        for (s, &idx) in pat.iter().enumerate() {
            pluck_koboz(
                &mut buf,
                bt + s as f32 * 0.5 * beat,
                a[idx],
                beat * 1.15,
                if s == 0 { 0.20 } else { 0.13 },
                0.55,
            );
        }
    }

    let mel: &[(f32, i32, f32)] = &[
        (0.0, 64, 1.5),
        (1.5, 67, 0.5),
        (2.0, 71, 2.0),
        (4.0, 69, 1.0),
        (5.0, 67, 0.5),
        (5.5, 66, 0.5),
        (6.0, 62, 2.0),
        (8.0, 64, 1.5),
        (9.5, 62, 0.5),
        (10.0, 60, 1.5),
        (11.5, 64, 0.5),
        (12.0, 67, 3.5),
        (16.0, 72, 1.5),
        (17.5, 71, 0.5),
        (18.0, 69, 1.5),
        (19.5, 67, 0.5),
        (20.0, 66, 1.5),
        (21.5, 62, 0.5),
        (22.0, 59, 2.0),
        (24.0, 64, 1.0),
        (25.0, 67, 1.0),
        (26.0, 72, 1.5),
        (27.5, 71, 0.5),
        (28.0, 71, 2.0),
        (30.0, 66, 2.0),
        (32.0, 71, 1.5),
        (33.5, 74, 0.5),
        (34.0, 76, 2.0),
        (36.0, 74, 1.5),
        (37.5, 71, 0.5),
        (38.0, 69, 2.0),
        (40.0, 67, 1.5),
        (41.5, 64, 0.5),
        (42.0, 66, 1.5),
        (43.5, 67, 0.5),
        (44.0, 64, 3.8),
    ];
    for &(o, n, d) in mel {
        play_flute(&mut buf, o * beat, n, d * beat * 0.96, 0.21);
    }

    soft_limit(&mut buf, 0.80);
    MusicTrack {
        title: "Kárpáti szellő",
        duration,
        samples: buf,
    }
}

pub fn build_soundtrack() -> Vec<MusicTrack> {
    vec![
        build_volgyi_tanc(),
        build_acsok_indulasa(),
        build_karpati_szello(),
    ]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn soundtrack_tracks_are_distinct_valid_and_audible() {
        let tracks = build_soundtrack();
        assert_eq!(tracks.len(), 3);
        for tr in &tracks {
            assert!(!tr.samples.is_empty());
            assert!(tr.duration > 20.0);
            assert!(tr.samples.iter().all(|s| s.is_finite()));
            let peak = tr.samples.iter().fold(0.0f32, |m, s| m.max(s.abs()));
            assert!(peak > 0.2, "track {} too quiet: {peak}", tr.title);
        }
        assert_ne!(tracks[0].title, tracks[1].title);
        assert_ne!(tracks[1].title, tracks[2].title);
    }
}
