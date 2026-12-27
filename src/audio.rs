use crate::music::{MUSIC_RATE, build_soundtrack};
use crate::sim::{Job, World};
use macroquad::audio::*;
use macroquad::prelude::*;
use std::f32::consts::TAU;

const RATE: u32 = 22_050;
const TRACK_PAUSE: f32 = 3.5;

fn encode_wav(samples: &[f32], sample_rate: u32) -> Vec<u8> {
    let data_bytes = (samples.len() * 2) as u32;
    let mut out = Vec::with_capacity(44 + data_bytes as usize);
    out.extend_from_slice(b"RIFF");
    out.extend_from_slice(&(36 + data_bytes).to_le_bytes());
    out.extend_from_slice(b"WAVEfmt ");
    out.extend_from_slice(&16u32.to_le_bytes());
    out.extend_from_slice(&1u16.to_le_bytes()); // PCM
    out.extend_from_slice(&1u16.to_le_bytes()); // mono
    out.extend_from_slice(&sample_rate.to_le_bytes());
    out.extend_from_slice(&(sample_rate * 2).to_le_bytes());
    out.extend_from_slice(&2u16.to_le_bytes());
    out.extend_from_slice(&16u16.to_le_bytes());
    out.extend_from_slice(b"data");
    out.extend_from_slice(&data_bytes.to_le_bytes());
    for &s in samples {
        let v = (s.clamp(-1., 1.) * i16::MAX as f32) as i16;
        out.extend_from_slice(&v.to_le_bytes());
    }
    out
}

struct Rng(u32);
impl Rng {
    fn next(&mut self) -> f32 {
        self.0 = self.0.wrapping_mul(1664525).wrapping_add(1013904223);
        (self.0 >> 8) as f32 / ((1u32 << 24) as f32) * 2. - 1.
    }
}

fn synth_ui_click() -> Vec<f32> {
    let n = (RATE as f32 * 0.055) as usize;
    let mut rng = Rng(11);
    (0..n)
        .map(|i| {
            let t = i as f32 / RATE as f32;
            let env = (-t * 78.).exp();
            let body = (TAU * (740. - t * 2400.) * t).sin() * 0.55;
            let click = rng.next() * (-t * 220.).exp() * 0.35;
            (body + click) * env * 0.45
        })
        .collect()
}

fn synth_place() -> Vec<f32> {
    let n = (RATE as f32 * 0.18) as usize;
    let mut rng = Rng(29);
    let mut lp = 0.;
    (0..n)
        .map(|i| {
            let t = i as f32 / RATE as f32;
            lp += (rng.next() - lp) * 0.18;
            let thud = (TAU * (150. - t * 260.).max(70.) * t).sin() * (-t * 22.).exp();
            let knock = (TAU * 420. * t).sin() * (-t * 48.).exp() * 0.45;
            let wood = lp * (-t * 36.).exp() * 0.45;
            (thud * 0.7 + knock + wood) * 0.65
        })
        .collect()
}

fn synth_cancel() -> Vec<f32> {
    let n = (RATE as f32 * 0.11) as usize;
    (0..n)
        .map(|i| {
            let t = i as f32 / RATE as f32;
            let env = (-t * 34.).exp();
            let f = 250. - t * 480.;
            ((TAU * f * t).sin() * 0.65 + (TAU * f * 1.9 * t).sin() * 0.2) * env * 0.42
        })
        .collect()
}

fn synth_order() -> Vec<f32> {
    let n = (RATE as f32 * 0.13) as usize;
    let mut rng = Rng(53);
    let mut lp = 0.;
    (0..n)
        .map(|i| {
            let t = i as f32 / RATE as f32;
            lp += (rng.next() - lp) * 0.25;
            let a = (TAU * 520. * t).sin() * (-t * 55.).exp();
            let t2 = (t - 0.045).max(0.);
            let b = if t > 0.045 {
                (TAU * 660. * t2).sin() * (-t2 * 52.).exp()
            } else {
                0.
            };
            (a * 0.35 + b * 0.4 + lp * (-t * 45.).exp() * 0.2) * 0.42
        })
        .collect()
}

fn synth_chop() -> Vec<f32> {
    let n = (RATE as f32 * 0.16) as usize;
    let mut rng = Rng(71);
    let mut lp = 0.;
    (0..n)
        .map(|i| {
            let t = i as f32 / RATE as f32;
            lp += (rng.next() - lp) * 0.32;
            let hollow = (TAU * (210. - t * 300.).max(95.) * t).sin() * (-t * 28.).exp();
            let snap = (TAU * 980. * t).sin() * (-t * 95.).exp() * 0.3;
            let bark = lp * (-t * 42.).exp() * 0.7;
            (hollow * 0.65 + snap + bark) * 0.62
        })
        .collect()
}

fn synth_tree_fall() -> Vec<f32> {
    let n = (RATE as f32 * 0.46) as usize;
    let mut rng = Rng(97);
    let mut lp = 0.;
    (0..n)
        .map(|i| {
            let t = i as f32 / RATE as f32;
            lp += (rng.next() - lp) * 0.12;
            let rustle = lp * (t / 0.22).min(1.) * (-(t - 0.12).max(0.) * 6.5).exp() * 0.65;
            let thump_t = (t - 0.22).max(0.);
            let thump = if t > 0.22 {
                (TAU * (82. - thump_t * 90.).max(42.) * thump_t).sin()
                    * (-thump_t * 14.).exp()
                    * 0.65
            } else {
                0.
            };
            (rustle + thump) * 0.65
        })
        .collect()
}

fn synth_saw() -> Vec<f32> {
    let n = (RATE as f32 * 0.34) as usize;
    let mut rng = Rng(131);
    let mut prev = 0.;
    let mut lp = 0.;
    (0..n)
        .map(|i| {
            let t = i as f32 / RATE as f32;
            let raw = rng.next();
            let hp = raw - prev * 0.65;
            prev = raw;
            lp += (hp - lp) * 0.28;
            let stroke = (TAU * 3.0 * t).sin().abs().powf(0.7);
            let env = (t / 0.03).min(1.) * ((0.34 - t) / 0.05).clamp(0., 1.);
            let bite = (TAU * 310. * t).sin() * 0.12;
            (lp * 0.5 + bite) * stroke * env * 0.45
        })
        .collect()
}

fn synth_hammer() -> Vec<f32> {
    let n = (RATE as f32 * 0.12) as usize;
    let mut rng = Rng(157);
    (0..n)
        .map(|i| {
            let t = i as f32 / RATE as f32;
            let tap = (TAU * 520. * t).sin() * (-t * 48.).exp() * 0.55
                + (TAU * 1180. * t).sin() * (-t * 85.).exp() * 0.3;
            let knock = rng.next() * (-t * 160.).exp() * 0.3;
            (tap + knock) * 0.5
        })
        .collect()
}

fn synth_harvest() -> Vec<f32> {
    let n = (RATE as f32 * 0.19) as usize;
    let mut rng = Rng(181);
    let mut prev = 0.;
    (0..n)
        .map(|i| {
            let t = i as f32 / RATE as f32;
            let raw = rng.next();
            let swish = raw - prev * 0.55;
            prev = raw;
            let env = (t / 0.04).min(1.) * (-(t - 0.04).max(0.) * 16.).exp();
            swish * env * 0.32
        })
        .collect()
}

fn synth_chord(freqs: &[f32], dur: f32, step: f32) -> Vec<f32> {
    let n = (RATE as f32 * dur) as usize;
    (0..n)
        .map(|i| {
            let t = i as f32 / RATE as f32;
            let mut sum = 0.;
            for (idx, &f) in freqs.iter().enumerate() {
                let start = idx as f32 * step;
                if t >= start {
                    let lt = t - start;
                    let atk = (lt / 0.008).min(1.);
                    let env = atk * (-lt * 4.2).exp();
                    let note = (TAU * f * lt).sin() * 0.65
                        + (TAU * f * 2. * lt).sin() * 0.22 * (-lt * 7.).exp()
                        + (TAU * f * 3. * lt).sin() * 0.08 * (-lt * 11.).exp();
                    sum += note * env;
                }
            }
            (sum * 0.28).clamp(-0.9, 0.9)
        })
        .collect()
}

fn synth_hungry_cue() -> Vec<f32> {
    let n = (RATE as f32 * 0.24) as usize;
    (0..n)
        .map(|i| {
            let t = i as f32 / RATE as f32;
            let a = (TAU * 392. * t).sin() * (-t * 16.).exp();
            let t2 = (t - 0.09).max(0.);
            let b = if t > 0.09 {
                (TAU * 330. * t2).sin() * (-t2 * 14.).exp()
            } else {
                0.
            };
            (a * 0.4 + b * 0.45) * 0.42
        })
        .collect()
}

fn synth_pickaxe() -> Vec<f32> {
    let n = (RATE as f32 * 0.17) as usize;
    let mut rng = Rng(401);
    (0..n)
        .map(|i| {
            let t = i as f32 / RATE as f32;
            let clink = (TAU * 1950. * t).sin() * (-t * 36.).exp() * 0.42
                + (TAU * 3120. * t).sin() * (-t * 58.).exp() * 0.25;
            let grit = rng.next() * (-t * 52.).exp() * 0.38;
            (clink + grit) * 0.55
        })
        .collect()
}

fn synth_anvil() -> Vec<f32> {
    let n = (RATE as f32 * 0.32) as usize;
    (0..n)
        .map(|i| {
            let t = i as f32 / RATE as f32;
            let ring = (TAU * 1320. * t).sin() * (-t * 11.).exp() * 0.48
                + (TAU * 2180. * t).sin() * (-t * 16.).exp() * 0.30
                + (TAU * 3560. * t).sin() * (-t * 28.).exp() * 0.16;
            ring * 0.55
        })
        .collect()
}

fn synth_fanfare() -> Vec<f32> {
    synth_chord(&[293.66, 369.99, 440.0, 587.33, 739.99, 880.0], 1.35, 0.085)
}

fn synth_ambience_loop() -> Vec<f32> {
    let secs = 10.0f32;
    let n = (RATE as f32 * secs) as usize;
    let mut rng = Rng(233);
    let mut b0 = 0.0f32;
    let mut b1 = 0.0f32;
    let mut out = vec![0.0f32; n];

    // Gentle woodland breeze + distant birdsong chirps on a seamless loop.
    let chirps: &[(f32, f32, f32)] = &[
        (1.4, 2450., 0.16),
        (1.62, 2720., 0.14),
        (4.8, 2180., 0.18),
        (5.05, 2560., 0.15),
        (7.7, 2900., 0.13),
        (7.88, 2600., 0.15),
    ];

    for (i, slot) in out.iter_mut().enumerate() {
        let t = i as f32 / RATE as f32;
        let white = rng.next();
        b0 += (white - b0) * 0.035;
        b1 += (b0 - b1) * 0.045;
        let sway = 0.65 + 0.35 * (TAU * t / secs).sin();
        let mut s = b1 * 0.28 * sway;

        for &(start, base_f, dur) in chirps {
            if t >= start && t < start + dur {
                let lt = t - start;
                let u = lt / dur;
                let env = (u * std::f32::consts::PI).sin().powf(1.4);
                let pitch =
                    base_f + (u * std::f32::consts::PI).sin() * 340. + (lt * 55.).sin() * 45.;
                s += (TAU * pitch * lt).sin() * env * 0.042;
            }
        }
        *slot = s;
    }

    // Crossfade last 0.4s with start for click-free seamless looping.
    let fade = (RATE as f32 * 0.4) as usize;
    for i in 0..fade {
        let alpha = i as f32 / fade as f32;
        let tail = out[n - fade + i];
        out[i] = out[i] * alpha + tail * (1. - alpha);
    }
    out.truncate(n - fade);
    out
}

fn synth_river_loop() -> Vec<f32> {
    let secs = 6.0f32;
    let n = (RATE as f32 * secs) as usize;
    let mut rng = Rng(311);
    let mut lp1 = 0.0f32;
    let mut lp2 = 0.0f32;
    let mut out = vec![0.0f32; n];
    for (i, slot) in out.iter_mut().enumerate() {
        let t = i as f32 / RATE as f32;
        let w = rng.next();
        lp1 += (w - lp1) * 0.14;
        lp2 += (lp1 - lp2) * 0.08;
        let babble =
            0.72 + 0.18 * (TAU * 2.0 * t / secs).sin() + 0.10 * (TAU * 5.0 * t / secs + 1.1).sin();
        *slot = (lp1 - lp2 * 0.55) * 0.26 * babble;
    }
    let fade = (RATE as f32 * 0.3) as usize;
    for i in 0..fade {
        let alpha = i as f32 / fade as f32;
        let tail = out[n - fade + i];
        out[i] = out[i] * alpha + tail * (1. - alpha);
    }
    out.truncate(n - fade);
    out
}

async fn load_pcm_rate(samples: &[f32], rate: u32) -> Sound {
    let wav = encode_wav(samples, rate);
    load_sound_from_bytes(&wav)
        .await
        .expect("procedural wav sound")
}

async fn load_pcm(samples: &[f32]) -> Sound {
    load_pcm_rate(samples, RATE).await
}

struct TrackEntry {
    title: &'static str,
    duration: f32,
    sound: Sound,
}

pub struct Soundscape {
    tracks: Vec<TrackEntry>,
    track_idx: usize,
    track_timer: f32,
    pause_timer: f32,
    ambience: Sound,
    river: Sound,
    ui_click: Sound,
    place: Sound,
    cancel: Sound,
    order: Sound,
    chop: Sound,
    tree_fall: Sound,
    saw: Sound,
    hammer: Sound,
    build_done: Sound,
    harvest: Sound,
    chime: Sound,
    hungry: Sound,
    pickaxe: Sound,
    anvil: Sound,
    fanfare: Sound,
    cd_chop: f32,
    cd_saw: f32,
    cd_hammer: f32,
    cd_harvest: f32,
    cd_hungry: f32,
    cd_quarry: f32,
    cd_forge: f32,
    active: bool,
}

impl Soundscape {
    pub async fn load(preview: bool) -> Self {
        let mut tracks = Vec::new();
        for tr in build_soundtrack() {
            let sound = load_pcm_rate(&tr.samples, MUSIC_RATE).await;
            tracks.push(TrackEntry {
                title: tr.title,
                duration: tr.duration,
                sound,
            });
        }
        let ambience = load_pcm(&synth_ambience_loop()).await;
        let river = load_pcm(&synth_river_loop()).await;
        let ui_click = load_pcm(&synth_ui_click()).await;
        let place = load_pcm(&synth_place()).await;
        let cancel = load_pcm(&synth_cancel()).await;
        let order = load_pcm(&synth_order()).await;
        let chop = load_pcm(&synth_chop()).await;
        let tree_fall = load_pcm(&synth_tree_fall()).await;
        let saw = load_pcm(&synth_saw()).await;
        let hammer = load_pcm(&synth_hammer()).await;
        let build_done = load_pcm(&synth_chord(&[523.25, 659.25, 783.99], 0.65, 0.055)).await;
        let harvest = load_pcm(&synth_harvest()).await;
        let chime = load_pcm(&synth_chord(&[392.0, 493.88, 587.33, 783.99], 0.85, 0.07)).await;
        let hungry = load_pcm(&synth_hungry_cue()).await;
        let pickaxe = load_pcm(&synth_pickaxe()).await;
        let anvil = load_pcm(&synth_anvil()).await;
        let fanfare = load_pcm(&synth_fanfare()).await;
        Self {
            tracks,
            track_idx: 0,
            track_timer: 0.,
            pause_timer: 0.,
            ambience,
            river,
            ui_click,
            place,
            cancel,
            order,
            chop,
            tree_fall,
            saw,
            hammer,
            build_done,
            harvest,
            chime,
            hungry,
            pickaxe,
            anvil,
            fanfare,
            cd_chop: 0.,
            cd_saw: 0.,
            cd_hammer: 0.,
            cd_harvest: 0.,
            cd_hungry: 0.,
            cd_quarry: 0.,
            cd_forge: 0.,
            active: !preview,
        }
    }

    pub fn current_track_title(&self) -> &'static str {
        if self.pause_timer > 0. {
            "Erdei csend"
        } else {
            self.tracks[self.track_idx].title
        }
    }

    pub fn start_loops(&mut self, volume: f32) {
        if !self.active {
            return;
        }
        self.start_track(self.track_idx, volume);
        play_sound(
            &self.ambience,
            PlaySoundParams {
                looped: true,
                volume: (volume * 0.65).min(0.45),
            },
        );
        play_sound(
            &self.river,
            PlaySoundParams {
                looped: true,
                volume: 0.,
            },
        );
    }

    fn start_track(&mut self, idx: usize, volume: f32) {
        self.track_idx = idx % self.tracks.len();
        self.track_timer = self.tracks[self.track_idx].duration;
        self.pause_timer = 0.;
        if self.active {
            play_sound(
                &self.tracks[self.track_idx].sound,
                PlaySoundParams {
                    looped: false,
                    volume,
                },
            );
        }
    }

    pub fn next_track(&mut self, volume: f32) {
        if !self.active {
            return;
        }
        stop_sound(&self.tracks[self.track_idx].sound);
        self.start_track((self.track_idx + 1) % self.tracks.len(), volume);
    }

    pub fn tick_music(&mut self, dt: f32, volume: f32) {
        if !self.active {
            return;
        }
        if self.pause_timer > 0. {
            self.pause_timer -= dt;
            if self.pause_timer <= 0. {
                self.start_track((self.track_idx + 1) % self.tracks.len(), volume);
            }
            return;
        }
        self.track_timer -= dt;
        if self.track_timer <= 0. {
            self.pause_timer = TRACK_PAUSE;
        }
    }

    pub fn update_volumes(&self, volume: f32, camera_tile: Vec2) {
        if !self.active {
            return;
        }
        if self.pause_timer <= 0. {
            set_sound_volume(&self.tracks[self.track_idx].sound, volume);
        }
        set_sound_volume(&self.ambience, (volume * 0.65).min(0.45));
        // River flows around wx = 11 + 2.5*sin(0.28*y). Fade in river murmur when camera is close.
        let wx = camera_tile.x + 0.5 * camera_tile.y;
        let bank_dist = (wx - 11. - (camera_tile.y * 0.28).sin() * 2.5).abs();
        let river_prox = (1. - bank_dist / 13.).clamp(0., 1.);
        set_sound_volume(&self.river, volume * 0.55 * river_prox * river_prox);
    }

    fn play_sfx(&self, sound: &Sound, master: f32, gain: f32) {
        if !self.active || master <= 0.001 || gain <= 0.01 {
            return;
        }
        let v = (master * 1.15 * gain).clamp(0., 0.85);
        play_sound(
            sound,
            PlaySoundParams {
                looped: false,
                volume: v,
            },
        );
    }

    pub fn play_click(&self, vol: f32) {
        self.play_sfx(&self.ui_click, vol, 0.55);
    }
    pub fn play_place(&self, vol: f32) {
        self.play_sfx(&self.place, vol, 0.78);
    }
    pub fn play_cancel(&self, vol: f32) {
        self.play_sfx(&self.cancel, vol, 0.6);
    }
    pub fn play_order(&self, vol: f32) {
        self.play_sfx(&self.order, vol, 0.55);
    }

    pub fn step_world(
        &mut self,
        dt: f32,
        master: f32,
        cam_tile: Vec2,
        before: &WorldSnap,
        world: &World,
    ) {
        self.cd_chop = (self.cd_chop - dt).max(0.);
        self.cd_saw = (self.cd_saw - dt).max(0.);
        self.cd_hammer = (self.cd_hammer - dt).max(0.);
        self.cd_harvest = (self.cd_harvest - dt).max(0.);
        self.cd_hungry = (self.cd_hungry - dt).max(0.);
        self.cd_quarry = (self.cd_quarry - dt).max(0.);
        self.cd_forge = (self.cd_forge - dt).max(0.);
        if !self.active || master <= 0.001 {
            return;
        }

        let atten = |p: Vec2| {
            let d = crate::sim::hex_world(p - cam_tile).length();
            (1. - d / 24.).clamp(0., 1.).powf(1.5)
        };

        let after = WorldSnap::capture(world);
        if after.rank > before.rank {
            self.play_sfx(&self.fanfare, master, 0.85);
        } else if after.completed_sites > before.completed_sites {
            self.play_sfx(&self.build_done, master, 0.72);
        }
        if after.bread_baked > before.bread_baked {
            self.play_sfx(&self.chime, master, 0.45);
        }
        if after.population > before.population {
            self.play_sfx(&self.chime, master, 0.62);
        }
        if after.trees < before.trees
            && let Some(p) = world
                .workers
                .iter()
                .find(|w| matches!(w.job, Job::Return))
                .map(|w| w.pos)
        {
            self.play_sfx(&self.tree_fall, master, 0.65 * atten(p));
        }
        if after.harvests > before.harvests
            && self.cd_harvest <= 0.
            && let Some(p) = world
                .sites
                .iter()
                .filter(|s| s.kind == 1)
                .map(|s| s.pos.as_vec2())
                .min_by(|a, b| {
                    crate::sim::hex_world(*a - cam_tile)
                        .length_squared()
                        .total_cmp(&crate::sim::hex_world(*b - cam_tile).length_squared())
                })
        {
            let a = atten(p);
            if a > 0.1 {
                self.play_sfx(&self.harvest, master, 0.4 * a);
                self.cd_harvest = 0.75;
            }
        }
        if after.waiting_hungry > before.waiting_hungry && self.cd_hungry <= 0. {
            self.play_sfx(&self.hungry, master, 0.52);
            self.cd_hungry = 14.;
        }

        // Periodic work ambience for visible/nearby active workers.
        if self.cd_chop <= 0.
            && let Some(a) = world
                .workers
                .iter()
                .filter(|w| matches!(w.job, Job::Cut(_)) && w.timer > 0.)
                .map(|w| atten(w.pos))
                .fold(None, |acc: Option<f32>, v| {
                    Some(acc.map_or(v, |m| m.max(v)))
                })
            && a > 0.08
        {
            self.play_sfx(&self.chop, master, 0.58 * a);
            self.cd_chop = 0.48;
        }
        if self.cd_saw <= 0.
            && let Some(a) = world
                .workers
                .iter()
                .filter(|w| matches!(w.job, Job::Saw(_)))
                .map(|w| atten(w.pos))
                .fold(None, |acc: Option<f32>, v| {
                    Some(acc.map_or(v, |m| m.max(v)))
                })
            && a > 0.08
        {
            self.play_sfx(&self.saw, master, 0.48 * a);
            self.cd_saw = 0.62;
        }
        if self.cd_hammer <= 0.
            && let Some(a) = world
                .workers
                .iter()
                .filter(|w| matches!(w.job, Job::Build(_)) && !w.moving && w.timer > 0.)
                .map(|w| atten(w.pos))
                .fold(None, |acc: Option<f32>, v| {
                    Some(acc.map_or(v, |m| m.max(v)))
                })
            && a > 0.08
        {
            self.play_sfx(&self.hammer, master, 0.5 * a);
            self.cd_hammer = 0.36;
        }
        if self.cd_quarry <= 0.
            && let Some(a) = world
                .workers
                .iter()
                .filter(|w| matches!(w.job, Job::Quarry(..)) && !w.moving && w.timer > 0.)
                .map(|w| atten(w.pos))
                .fold(None, |acc: Option<f32>, v| {
                    Some(acc.map_or(v, |m| m.max(v)))
                })
            && a > 0.08
        {
            self.play_sfx(&self.pickaxe, master, 0.52 * a);
            self.cd_quarry = 0.58;
        }
        if self.cd_forge <= 0.
            && let Some(a) = world
                .workers
                .iter()
                .filter(|w| matches!(w.job, Job::Forge(_)) && !w.moving && w.timer > 0.)
                .map(|w| atten(w.pos))
                .fold(None, |acc: Option<f32>, v| {
                    Some(acc.map_or(v, |m| m.max(v)))
                })
            && a > 0.08
        {
            self.play_sfx(&self.anvil, master, 0.50 * a);
            self.cd_forge = 0.72;
        }
    }
}

pub struct WorldSnap {
    completed_sites: usize,
    trees: usize,
    population: usize,
    harvests: u32,
    bread_baked: u32,
    rank: usize,

    waiting_hungry: usize,
}

impl WorldSnap {
    pub fn capture(w: &World) -> Self {
        Self {
            completed_sites: w.sites.iter().filter(|s| s.is_built()).count(),
            trees: w.trees.len(),
            population: w.population(),
            harvests: w.sites.iter().map(|s| s.harvests).sum(),
            bread_baked: w.bread_baked,
            rank: w.rank().0,

            waiting_hungry: w
                .workers
                .iter()
                .enumerate()
                .filter(|(i, _)| {
                    matches!(
                        w.pause_reason(*i),
                        Some("Ételre vár (üres a raktár)" | "Ételre vár (üres a kamra)")
                    )
                })
                .count(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn wav_encoding_and_generators_are_valid() {
        for samples in [
            synth_ui_click(),
            synth_place(),
            synth_cancel(),
            synth_order(),
            synth_chop(),
            synth_tree_fall(),
            synth_saw(),
            synth_hammer(),
            synth_harvest(),
            synth_hungry_cue(),
            synth_pickaxe(),
            synth_anvil(),
            synth_fanfare(),
            synth_chord(&[523.25, 659.25, 783.99], 0.5, 0.05),
            synth_ambience_loop(),
            synth_river_loop(),
        ] {
            assert!(!samples.is_empty());
            assert!(samples.iter().all(|s| s.is_finite()));
            let wav = encode_wav(&samples, RATE);
            assert_eq!(&wav[0..4], b"RIFF");
            assert_eq!(&wav[8..12], b"WAVE");
            assert_eq!(wav.len(), 44 + samples.len() * 2);
        }
    }
}
