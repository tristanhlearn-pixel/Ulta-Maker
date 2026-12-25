//! Sound: a layered synthesiser, sample playback, a pattern sequencer, and positional output.
use crate::env::MainCamera;
use crate::script::opts::*;
use bevy::prelude::*;
use kira::{AudioManager, AudioManagerSettings, Decibels, DefaultBackend, Frame, Tween, listener::ListenerHandle, sound::static_sound::{StaticSoundData, StaticSoundHandle, StaticSoundSettings}, track::{SpatialTrackBuilder, SpatialTrackDistances, SpatialTrackHandle, TrackBuilder, TrackHandle}};
use mlua::prelude::*;
use std::collections::HashMap;
use std::sync::Arc;
use std::time::Duration;

pub const RATE: u32 = 44_100;

/// Mono samples ready to play.
#[derive(Clone)]
pub struct Clip {
    pub data: Arc<Vec<f32>>,
    pub looped: bool,
    pub volume: f32,
    pub range: f32,
    /// Has a volume of its own in the player's settings.
    pub music: bool,
}

#[derive(Resource, Default)]
pub struct Sounds {
    pub clips: HashMap<String, Clip>,
    /// Everything, and music on top of that.
    pub volume: f32,
    pub music: f32,
}

struct Voice {
    id: u32,
    sound: StaticSoundHandle,
    track: Option<SpatialTrackHandle>,
    follow: Option<Entity>,
}

/// Effects and music run through a channel each, so their volume can change while they play.
struct Mixer {
    _device: AudioManager<DefaultBackend>,
    ears: ListenerHandle,
    effects: TrackHandle,
    music: TrackHandle,
}

impl Mixer {
    fn new() -> Option<Self> {
        let mut d = AudioManager::<DefaultBackend>::new(AudioManagerSettings::default()).ok()?;
        let ears = d.add_listener(mint(Vec3::ZERO), quat(Quat::IDENTITY)).ok()?;
        let (effects, music) = (d.add_sub_track(TrackBuilder::new().sub_track_capacity(256).sound_capacity(256)).ok()?, d.add_sub_track(TrackBuilder::new()).ok()?);
        Some(Mixer { _device: d, ears, effects, music })
    }
}

/// Not `Send`-friendly on every platform, so it stays on the main thread.
pub struct Output {
    manager: Option<Mixer>,
    voices: Vec<Voice>,
    next: u32,
}

pub fn plugin(app: &mut App) {
    app.insert_resource(Sounds { volume: 1.0, music: 1.0, ..default() });
    let manager = if std::env::var_os("ULTRA_MUTE").is_some() { None } else { Mixer::new() };
    app.insert_non_send(Output { manager, voices: vec![], next: 1 }).add_systems(PostUpdate, follow.after(bevy::transform::TransformSystems::Propagate));
}

fn mint(v: Vec3) -> mint::Vector3<f32> {
    mint::Vector3 { x: v.x, y: v.y, z: v.z }
}
fn quat(q: Quat) -> mint::Quaternion<f32> {
    mint::Quaternion { v: mint::Vector3 { x: q.x, y: q.y, z: q.z }, s: q.w }
}
fn fade(ms: f32) -> Tween {
    Tween { duration: Duration::from_secs_f32(ms.max(0.0)), ..default() }
}
fn db(v: f32) -> Decibels {
    if v <= 0.0001 { Decibels::SILENCE } else { Decibels(20.0 * v.log10()) }
}

fn follow(mut o: NonSendMut<Output>, cam: Query<&GlobalTransform, With<MainCamera>>, tf: Query<&GlobalTransform>) {
    let o = &mut *o;
    if let (Some(m), Ok(c)) = (&mut o.manager, cam.single()) {
        let (_, r, t) = c.to_scale_rotation_translation();
        m.ears.set_position(mint(t), fade(0.02));
        m.ears.set_orientation(quat(r), fade(0.02));
    }
    for v in &mut o.voices {
        if let (Some(e), Some(t)) = (v.follow, &mut v.track) {
            match tf.get(e) { Ok(g) => t.set_position(mint(g.translation()), fade(0.02)), Err(_) => { v.follow = None; } }
        }
    }
    o.voices.retain(|v| v.sound.state() != kira::sound::PlaybackState::Stopped);
}

pub fn play(w: &mut World, name: &str, c: &Clip, pos: Option<Vec3>, follow: Option<Entity>, volume: f32, pitch: f32, looped: Option<bool>, fade_in: f32) -> u32 {
    let mut o = w.non_send_mut::<Output>();
    let id = o.next;
    o.next += 1;
    let looped = looped.unwrap_or(c.looped);
    let Some(m) = &mut o.manager else { return id };
    let mut s = StaticSoundSettings::new().volume(db(volume * c.volume)).playback_rate(pitch.max(0.01) as f64);
    if looped { s = s.loop_region(..); }
    if fade_in > 0.0 { s = s.fade_in_tween(fade(fade_in)); }
    let data = StaticSoundData { sample_rate: RATE, frames: c.data.iter().map(|x| Frame::from_mono(*x)).collect(), settings: s, slice: None };
    let (sound, track) = match pos {
        Some(p) => {
            let b = SpatialTrackBuilder::new().distances(SpatialTrackDistances { min_distance: (c.range * 0.05).max(0.5), max_distance: c.range }).persist_until_sounds_finish(true);
            let ears = m.ears.id();
            let Ok(mut t) = m.effects.add_spatial_sub_track(ears, mint(p), b) else { return id };
            let Ok(s) = t.play(data) else { return id };
            (s, Some(t))
        }
        None => match if c.music { m.music.play(data) } else { m.effects.play(data) } { Ok(s) => (s, None), Err(e) => { warn!("sound {name}: {e:?}"); return id } },
    };
    // A runaway script should not be able to exhaust the mixer.
    if o.voices.len() > 160 { let mut v = o.voices.remove(0); v.sound.stop(fade(0.02)); }
    o.voices.push(Voice { id, sound, track, follow });
    id
}

/// The player's volumes, which also reach what is playing already.
pub fn volumes(w: &mut World, all: f32, music: f32) {
    let mut s = w.resource_mut::<Sounds>();
    if (s.volume, s.music) == (all, music) { return; }
    (s.volume, s.music) = (all, music);
    if let Some(m) = &mut w.non_send_mut::<Output>().manager {
        m.effects.set_volume(db(all), fade(0.05));
        m.music.set_volume(db(all * music), fade(0.05));
    }
}

pub fn control(w: &mut World, id: u32, stop: Option<f32>, volume: Option<f32>, pitch: Option<f32>) {
    let mut o = w.non_send_mut::<Output>();
    if let Some(v) = o.voices.iter_mut().find(|v| v.id == id) {
        if let Some(x) = volume { v.sound.set_volume(db(x), fade(0.05)); }
        if let Some(p) = pitch { v.sound.set_playback_rate(p.max(0.01) as f64, fade(0.05)); }
        if let Some(t) = stop { v.sound.stop(fade(t)); }
    }
}

pub fn silence(w: &mut World) {
    let mut o = w.non_send_mut::<Output>();
    for mut v in std::mem::take(&mut o.voices) { v.sound.stop(fade(0.1)); }
    w.resource_mut::<Sounds>().clips.clear();
}

// ---------------------------------------------------------------- synthesis

/// `v`, `{from, to}` or `{{time, value}, ...}` over the layer's length.
fn curve(v: Option<LuaValue>, d: f32, what: &str) -> LuaResult<Vec<(f32, f32)>> {
    let num = |v: &LuaValue| v.as_number().or(v.as_integer().map(|i| i as f64)).map(|x| x as f32);
    match v {
        None => Ok(vec![(0.0, d)]),
        Some(LuaValue::Table(t)) => {
            let l: Vec<LuaValue> = t.sequence_values().collect::<LuaResult<_>>()?;
            let n = (l.len().max(2) - 1) as f32;
            l.iter().enumerate().map(|(i, x)| match (num(x), x) { (Some(x), _) => Ok((i as f32 / n, x)), (_, LuaValue::Table(k)) => Ok((k.get(1)?, k.get(2)?)), _ => err(format!("{what}: use a number, {{from, to}} or {{{{time 0..1, value}}, ...}}")) }).collect()
        }
        Some(x) => num(&x).map(|n| vec![(0.0, n)]).ok_or_else(|| LuaError::runtime(format!("{what}: use a number, {{from, to}} or {{{{time 0..1, value}}, ...}}"))),
    }
}
fn at(c: &[(f32, f32)], t: f32, log: bool) -> f32 {
    let i = c.partition_point(|k| k.0 <= t);
    if i == 0 { return c[0].1; }
    if i == c.len() { return c[i - 1].1; }
    let (a, b) = (c[i - 1], c[i]);
    let k = (t - a.0) / (b.0 - a.0).max(1e-6);
    // Pitch glides sound even when they move by ratio.
    if log && a.1 > 0.0 && b.1 > 0.0 { a.1 * (b.1 / a.1).powf(k) } else { a.1 + (b.1 - a.1) * k }
}

/// Renders a definition. `pitch` transposes every tuned layer, for notes.
pub fn render(w: &mut World, what: &str, t: &LuaTable, pitch: f32, hold: Option<f32>) -> LuaResult<Clip> {
    let o = Opts::new(Some(t.clone()), what);
    let mut out: Vec<f32> = Vec::new();
    let put = |out: &mut Vec<f32>, i: usize, v: f32| { if i >= out.len() { out.resize(i + 1, 0.0); } out[i] += v; };
    let r = RATE as f32;
    if let Some(f) = o.s("file")? {
        let p = crate::script::game_file(w, &f)?;
        let d = StaticSoundData::from_file(&p).map_err(|e| LuaError::runtime(format!("{f}: {e}")))?;
        let k = d.sample_rate as f32 / r;
        let n = (d.frames.len() as f32 / k) as usize;
        out = (0..n).map(|i| { let x = i as f32 * k; let a = x as usize; let b = (a + 1).min(d.frames.len() - 1); let m = |f: Frame| (f.left + f.right) * 0.5; m(d.frames[a]) + (m(d.frames[b]) - m(d.frames[a])) * x.fract() }).collect();
    }
    if let Some(f) = o.get::<LuaFunction>("render")? {
        let n = (o.f("length", 1.0)?.clamp(0.01, 120.0) * r) as usize;
        for i in 0..n { let v: f32 = f.call(i as f32 / r)?; put(&mut out, i, if v.is_finite() { v } else { 0.0 }); }
    }
    o.allow(&["length"]);
    for (k, l) in o.get::<LuaTable>("layers")?.map(|t| t.sequence_values::<LuaTable>().collect::<LuaResult<Vec<_>>>()).transpose()?.unwrap_or_default().into_iter().enumerate() {
        let lw = format!("{what} layer {}", k + 1);
        let l = Opts::new(Some(l), lw.as_str());
        let wave = l.s("wave")?.unwrap_or("sine".into());
        if !["sine", "saw", "square", "triangle", "noise", "pink", "crackle"].contains(&wave.as_str()) { return err(unknown(&format!("{lw} wave"), &wave, ["sine", "saw", "square", "triangle", "noise", "pink", "crackle"].into_iter())); }
        let freq = curve(l.get("freq")?, 440.0, &lw)?;
        let len = hold.map_or(l.f("length", 0.5)?, |h| h + l.f("release", 0.1).unwrap_or(0.1)).clamp(0.001, 120.0);
        l.allow(&["length"]);
        let (attack, decay, sustain, release) = (l.f("attack", 0.002)?, l.f("decay", 0.0)?, l.f("sustain", if l.table().is_some_and(|t| t.contains_key("decay").unwrap_or(false)) { 0.0 } else { 1.0 })?, l.f("release", (len * 0.3).min(0.2))?);
        let vol = curve(l.get("volume")?, 0.5, &lw)?;
        let (delay, duty, detune, voices) = (l.f("delay", 0.0)?, l.f("duty", 0.5)?, l.f("detune", 0.0)?, l.u("voices", 1)?.clamp(1, 9));
        let (fm, fmr) = (curve(l.get("fm")?, 0.0, &lw)?, l.f("fmRatio", 2.0)?);
        let (vib, vibr) = (l.f("vibrato", 0.0)?, l.f("vibratoRate", 5.5)?);
        let low = l.get::<LuaValue>("lowpass")?.map(|v| curve(Some(v), 0.0, &lw)).transpose()?;
        let high = l.get::<LuaValue>("highpass")?.map(|v| curve(Some(v), 0.0, &lw)).transpose()?;
        let q = l.f("resonance", 0.7)?.max(0.3);
        let drive = l.f("drive", 0.0)?;
        let crush = l.f("crush", 0.0)?;
        let tuned = l.flag("tuned", !matches!(wave.as_str(), "noise" | "pink" | "crackle"))?;
        let mut rng = ugeo::noise::Rng::new(l.u("seed", k as u32 + 1)? as u64);
        l.finish()?;
        let n = (len * r) as usize;
        let start = (delay * r) as usize;
        let mut ph = [0f32; 9];
        ph.iter_mut().take(voices as usize).skip(1).for_each(|p| *p = rng.f32());
        let (mut mp, mut pink) = (0f32, [0f32; 3]);
        let (mut lf, mut hf) = ([0f32; 2], [0f32; 2]);
        let mut held = 0.0;
        for i in 0..n {
            let s = i as f32 / r;
            let t = s / len;
            let f = at(&freq, t, true) * if tuned { pitch } else { 1.0 } * (1.0 + vib * 0.06 * (s * vibr * std::f32::consts::TAU).sin());
            mp = (mp + f * fmr / r).fract();
            let m = (mp * std::f32::consts::TAU).sin() * at(&fm, t, false);
            let mut v = 0.0;
            match wave.as_str() {
                "noise" => v = rng.range(-1.0, 1.0),
                "pink" => { let x = rng.range(-1.0, 1.0); pink[0] = 0.997 * pink[0] + 0.03 * x; pink[1] = 0.963 * pink[1] + 0.075 * x; pink[2] = 0.57 * pink[2] + 0.25 * x; v = (pink[0] + pink[1] + pink[2] + x * 0.05) * 1.6; }
                "crackle" => v = if rng.f32() < f / r { rng.range(-1.0, 1.0) } else { 0.0 },
                _ => for (k, p) in ph.iter_mut().enumerate().take(voices as usize) {
                    let spread = if voices > 1 { 2f32.powf((k as f32 / (voices - 1) as f32 - 0.5) * 2.0 * detune / 12.0) } else { 1.0 };
                    let d = f * spread / r;
                    *p = (*p + d).rem_euclid(1.0);
                    let x = (*p + m).rem_euclid(1.0);
                    // PolyBLEP smooths the jumps that would otherwise alias.
                    let blep = |x: f32| { let d = d.max(1e-6); if x < d { let t = x / d; t + t - t * t - 1.0 } else if x > 1.0 - d { let t = (x - 1.0) / d; t * t + t + t + 1.0 } else { 0.0 } };
                    v += match wave.as_str() { "sine" => (x * std::f32::consts::TAU).sin(), "saw" => 2.0 * x - 1.0 - blep(x), "square" => (if x < duty { 1.0 } else { -1.0 }) + blep(x) - blep((x - duty).rem_euclid(1.0)), _ => 1.0 - 4.0 * (x - 0.5).abs() } / (voices as f32).sqrt();
                },
            }
            if drive > 0.0 { v = (v * (1.0 + drive * 8.0)).tanh(); }
            if crush > 0.0 { let k = (1.0 + crush * 60.0) as usize; if i % k == 0 { held = v; } v = held; }
            // State-variable filters: stable under fast sweeps.
            let svf = |st: &mut [f32; 2], v: f32, f: f32| { let g = (std::f32::consts::PI * (f / r).clamp(0.0005, 0.49)).tan(); let k = 1.0 / q; let h = (v - (k + g) * st[0] - st[1]) / (1.0 + g * (g + k)); let b = g * h + st[0]; st[0] = g * h + b; let l = g * b + st[1]; st[1] = g * b + l; (l, h) };
            if let Some(c) = &low { v = svf(&mut lf, v, at(c, t, true)).0; }
            if let Some(c) = &high { v = svf(&mut hf, v, at(c, t, true)).1; }
            let end = len - s;
            let env = (s / attack.max(1e-4)).min(1.0) * if decay > 0.0 && s > attack { sustain + (1.0 - sustain) * (-(s - attack) / decay * 3.0).exp() } else { 1.0 } * (end / release.max(1e-4)).clamp(0.0, 1.0);
            put(&mut out, start + i, v * env * at(&vol, t, false));
        }
    }
    if out.is_empty() { return err(format!("{what}: a sound needs `layers`, a `render` function or a `file`")); }
    let echo = o.get::<LuaTable>("echo")?.map(|t| -> LuaResult<_> { let e = Opts::new(Some(t), format!("{what} echo")); let v = (e.f("time", 0.25)?, e.f("feedback", 0.35)?.clamp(0.0, 0.95), e.f("mix", 0.4)?); e.finish()?; Ok(v) }).transpose()?;
    if let Some((time, fb, mix)) = echo {
        let d = ((time * r) as usize).max(1);
        let dry = out.clone();
        let tail = (d as f32 * (-3.0 / fb.max(0.01).log10()).clamp(1.0, 12.0)) as usize;
        let mut wet = vec![0.0; dry.len() + tail];
        for i in d..wet.len() { wet[i] = dry.get(i - d).copied().unwrap_or(0.0) + wet[i - d] * fb; }
        out.resize(wet.len(), 0.0);
        out.iter_mut().zip(wet).for_each(|(a, b)| *a += b * mix);
    }
    let rev = o.f("reverb", 0.0)?;
    if rev > 0.0 { reverb(&mut out, rev, o.f("room", 0.6)?); }
    o.allow(&["room"]);
    let looped = o.flag("loop", false)?;
    if looped {
        // Cross-fade the ends so loops do not click.
        let n = (out.len() / 8).min(2048);
        let l = out.len();
        for i in 0..n { let k = i as f32 / n as f32; out[i] = out[i] * k + out[l - n + i] * (1.0 - k); }
        out.truncate(l - n);
    }
    let peak = out.iter().fold(0.0f32, |m, x| m.max(x.abs()));
    if peak > 0.98 { out.iter_mut().for_each(|x| *x *= 0.98 / peak); }
    let c = Clip { data: Arc::new(out), looped, volume: o.f("volume", 1.0)?, range: o.f("range", 60.0)?, music: o.flag("music", false)? };
    o.finish()?;
    Ok(c)
}

/// Eight damped combs into four all-passes.
fn reverb(x: &mut Vec<f32>, mix: f32, room: f32) {
    let tail = (RATE as f32 * (0.6 + room * 2.2)) as usize;
    let n = x.len() + tail;
    let mut wet = vec![0f32; n];
    let g = 0.72 + room.clamp(0.0, 1.0) * 0.24;
    for d in [1116usize, 1188, 1277, 1356, 1422, 1491, 1557, 1617] {
        let mut buf = vec![0f32; d];
        let mut lp = 0.0;
        for i in 0..n { let k = i % d; let y = buf[k]; lp = y * 0.75 + lp * 0.25; buf[k] = x.get(i).copied().unwrap_or(0.0) + lp * g; wet[i] += y * 0.125; }
    }
    for d in [556usize, 441, 341, 225] {
        let mut buf = vec![0f32; d];
        for (i, v) in wet.iter_mut().enumerate() { let k = i % d; let b = buf[k]; let y = b - *v * 0.5; buf[k] = *v + b * 0.5; *v = y; }
    }
    x.resize(n, 0.0);
    x.iter_mut().zip(wet).for_each(|(a, b)| *a = *a * (1.0 - mix * 0.4) + b * mix);
}

fn note(s: &str) -> Option<f32> {
    let b = s.as_bytes();
    let base = match b.first()?.to_ascii_uppercase() { b'C' => 0, b'D' => 2, b'E' => 4, b'F' => 5, b'G' => 7, b'A' => 9, b'B' => 11, _ => return None };
    let (sharp, rest) = match b.get(1) { Some(b'#') => (1, &s[2..]), Some(b'b') => (-1, &s[2..]), _ => (0, &s[1..]) };
    let oct: i32 = rest.parse().ok()?;
    Some(2f32.powf((base + sharp + (oct - 4) * 12 - 9) as f32 / 12.0))
}

/// Mixes `{bpm, steps per beat, tracks = {{sound=, notes="C4 - . E4+G4", volume=}}}` into one looping clip.
pub fn music(w: &mut World, what: &str, t: &LuaTable) -> LuaResult<Clip> {
    let o = Opts::new(Some(t.clone()), what);
    let step = 60.0 / o.f("bpm", 110.0)?.clamp(20.0, 400.0) / o.f("steps", 4.0)?.max(1.0);
    let swing = o.f("swing", 0.0)?;
    let mut out: Vec<f32> = Vec::new();
    let mut total = 0usize;
    let mut cache: HashMap<String, Clip> = HashMap::new();
    for (k, tr) in o.get::<LuaTable>("tracks")?.ok_or_else(|| LuaError::runtime(format!("{what}: music needs `tracks`")))?.sequence_values::<LuaTable>().enumerate() {
        let tw = format!("{what} track {}", k + 1);
        let tr = Opts::new(Some(tr?), tw.as_str());
        let src: LuaTable = match tr.get::<LuaValue>("sound")? { Some(LuaValue::String(s)) => crate::script::load_def(w, "sounds", &s.to_string_lossy())?, Some(LuaValue::Table(t)) => t, _ => return err(format!("{tw}: `sound` is a sound name or definition")) };
        let vol = tr.f("volume", 1.0)?;
        let notes = tr.text("notes")?;
        let repeat = tr.u("repeat", 1)?.clamp(1, 64) as usize;
        tr.finish()?;
        let one: Vec<&str> = notes.split_whitespace().filter(|s| *s != "|").collect();
        let list: Vec<&str> = one.iter().copied().cycle().take(one.len() * repeat).collect();
        total = total.max(list.len());
        for i in 0..list.len() {
            let tok = list[i];
            if tok == "." || tok == "-" { continue; }
            let mut held = 1;
            while list.get(i + held) == Some(&"-") { held += 1; }
            for n in tok.split('+') {
                let accent = n.ends_with('!');
                let n = n.trim_end_matches('!');
                let p = if n == "x" { 1.0 } else { note(n).ok_or_else(|| LuaError::runtime(format!("{tw}: \"{n}\" is not a note. Use names like C4, F#3, Bb2, x for untuned hits, - to hold, . for silence")))? };
                let key = format!("{k}:{n}:{held}");
                let c = match cache.get(&key) { Some(c) => c.clone(), None => { let c = render(w, &tw, &src, p, if n == "x" { None } else { Some(held as f32 * step) })?; cache.insert(key, c.clone()); c } };
                let s = ((i as f32 + if i % 2 == 1 { swing * 0.5 } else { 0.0 }) * step * RATE as f32) as usize;
                if out.len() < s + c.data.len() { out.resize(s + c.data.len(), 0.0); }
                let g = vol * c.volume * if accent { 1.35 } else { 1.0 };
                c.data.iter().enumerate().for_each(|(j, x)| out[s + j] += x * g);
            }
        }
    }
    // Tails wrap onto the start so the loop is seamless.
    let len = (total as f32 * step * RATE as f32) as usize;
    if len == 0 { return err(format!("{what}: the tracks have no notes")); }
    let looped = o.flag("loop", true)?;
    if looped { for i in len..out.len() { let v = out[i]; out[i % len] += v; } out.truncate(len); }
    out.resize(out.len().max(len), 0.0);
    let rev = o.f("reverb", 0.0)?;
    if rev > 0.0 { let l = out.len(); reverb(&mut out, rev, 0.7); if looped { for i in l..out.len() { let v = out[i]; out[i % l] += v; } out.truncate(l); } }
    let peak = out.iter().fold(0.0f32, |m, x| m.max(x.abs()));
    if peak > 0.9 { out.iter_mut().for_each(|x| *x *= 0.9 / peak); }
    let c = Clip { data: Arc::new(out), looped, volume: o.f("volume", 0.6)?, range: 1e6, music: true };
    o.finish()?;
    Ok(c)
}

pub fn clip(w: &mut World, name: &str) -> LuaResult<Clip> {
    if let Some(c) = w.resource::<Sounds>().clips.get(name) { return Ok(c.clone()); }
    let t = if name.starts_with("files/") { let l = w.non_send::<crate::script::Vm>().lua.clone(); let t = l.create_table()?; t.set("file", name)?; t } else { crate::script::load_def(w, "sounds", name)? };
    let c = inline(w, &format!("sounds/{name}"), &t)?;
    w.resource_mut::<Sounds>().clips.insert(name.into(), c.clone());
    Ok(c)
}

pub fn inline(w: &mut World, what: &str, t: &LuaTable) -> LuaResult<Clip> {
    if t.contains_key("tracks")? { music(w, what, t) } else { render(w, what, t, 1.0, None) }
}

/// Waveform above a log-frequency spectrogram, so a sound can be judged by looking at it.
pub fn picture(c: &Clip) -> image::RgbaImage {
    const W: u32 = 900;
    let (wave, spec) = (120u32, 256u32);
    let mut im = image::RgbaImage::from_pixel(W, wave + spec, image::Rgba([14, 15, 20, 255]));
    let n = c.data.len().max(1);
    for x in 0..W {
        let (a, b) = ((x as usize * n / W as usize), ((x as usize + 1) * n / W as usize).max(x as usize * n / W as usize + 1).min(n));
        let (lo, hi) = c.data[a.min(n - 1)..b].iter().fold((0.0f32, 0.0f32), |(l, h), v| (l.min(*v), h.max(*v)));
        let m = wave as f32 / 2.0;
        for y in (m - hi * m) as u32..=(m - lo * m).min(wave as f32 - 1.0) as u32 { im.put_pixel(x, y, image::Rgba([110, 200, 255, 255])); }
    }
    use rayon::prelude::*;
    let win = 2048usize;
    let cols: Vec<Vec<f32>> = (0..W / 3).into_par_iter().map(|x| {
        let mid = x as usize * 3 * n / W as usize;
        (0..spec / 2).map(|k| {
            let f = 40.0 * (18_000.0f32 / 40.0).powf(k as f32 / (spec / 2) as f32);
            // Goertzel: one frequency at a time, on a log scale.
            let w = std::f32::consts::TAU * f / RATE as f32;
            let (co, mut s1, mut s2) = (2.0 * w.cos(), 0.0f32, 0.0f32);
            for i in 0..win { let v = c.data.get((mid + i).wrapping_sub(win / 2)).copied().unwrap_or(0.0) * (0.5 - 0.5 * (i as f32 / win as f32 * std::f32::consts::TAU).cos()); let s = v + co * s1 - s2; s2 = s1; s1 = s; }
            ((s1 * s1 + s2 * s2 - co * s1 * s2).max(1e-9).sqrt() / win as f32 * 4.0).log10() * 20.0
        }).collect()
    }).collect();
    for x in 0..W { for y in 0..spec {
        let v = ((cols[(x / 3) as usize % cols.len()][((spec - 1 - y) / 2) as usize] + 72.0) / 66.0).clamp(0.0, 1.0);
        let p = [(v * 1.7 - 0.45).clamp(0.0, 1.0), (v * 1.9 - 0.9).clamp(0.0, 1.0), (0.12 + v * 1.1 - (v * 2.0 - 1.0).max(0.0) * 0.6).clamp(0.0, 1.0)].map(|c| (c * 255.0) as u8);
        im.put_pixel(x, wave + y, image::Rgba([p[0], p[1], p[2], 255]));
    } }
    im
}

#[cfg(test)]
mod tests {
    #[test]
    fn notes_are_in_tune() {
        assert!((super::note("A4").unwrap() - 1.0).abs() < 1e-5);
        assert!((super::note("A5").unwrap() - 2.0).abs() < 1e-5);
        assert!((super::note("C4").unwrap() * 440.0 - 261.63).abs() < 0.1);
        assert_eq!(super::note("Bb3"), super::note("A#3"));
        assert!(super::note("H2").is_none());
    }
}
