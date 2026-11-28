//! SDL playback of the measured PC-speaker tones, mixed with the engine's
//! own area music. Opening the device is best-effort: a missing audio
//! output (Xvfb, headless smokes) stays silent and does not fail the host.
//!
//! Music is mixed on the audio callback (wall-clock), so turbo and other
//! speed settings never change its tempo. Effects stay a separate layer:
//! the original's beeps follow one another in a queue (as they always
//! did); in the enhanced sound mode the pack's sounds take their places, and
//! the silent-original events (footsteps, doors, ...) sound alongside.

use sdl2::audio::{AudioCallback, AudioSpecDesired};
use std::collections::{HashMap, VecDeque};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use u2_assets::music::{self, Player, Track};
use u2_assets::qol::{Qol, SoundMode};
use u2_assets::sfx::{self, Sfx, SoundPack};
use u2_assets::speaker::{self, Effect};

struct Mixer {
    music: Player,
    music_gain: f32,
    /// Sounds that sound alongside the rest.
    voices: Vec<(Sfx, Arc<Vec<i16>>, usize)>,
    /// The beeps (or their enhanced stand-ins), one after another.
    seq: VecDeque<Arc<Vec<i16>>>,
    seq_pos: usize,
    sfx_gain: f32,
}

impl AudioCallback for Mixer {
    type Channel = i16;

    fn callback(&mut self, out: &mut [i16]) {
        for dst in out.iter_mut() {
            let mut acc = (self.music.sample() as f32 * self.music_gain) as i32;
            while let Some(front) = self.seq.front() {
                if let Some(&x) = front.get(self.seq_pos) {
                    acc += (f32::from(x) * self.sfx_gain) as i32;
                    self.seq_pos += 1;
                    break;
                }
                self.seq.pop_front();
                self.seq_pos = 0;
            }
            for (_, s, p) in &mut self.voices {
                if let Some(&x) = s.get(*p) {
                    acc += (f32::from(x) * self.sfx_gain) as i32;
                    *p += 1;
                }
            }
            *dst = acc.clamp(-32767, 32767) as i16;
        }
        self.voices.retain(|(_, s, p)| *p < s.len());
    }
}

pub struct Speaker {
    device: Option<sdl2::audio::AudioDevice<Mixer>>,
    _audio: Option<sdl2::AudioSubsystem>,
    sample_rate: u32,
    /// DS:0x54D starts at 0 (sound on). Ctrl-S xors that flag; we store the
    /// playable sense (true = not muted).
    pub enabled: bool,
    /// Combined master × effects gain (0..=1). Applied on top of `enabled`.
    pub gain: f32,
    tracks: Arc<Mutex<HashMap<Track, Arc<Vec<i16>>>>>,
    rendering: Arc<AtomicBool>,
    /// The looping area we want once any sting has finished.
    area: Option<Track>,
    sting: Option<Track>,
    after_sting: Option<Track>,
    /// False for `--screenshot` and other non-interactive runs.
    interactive: bool,
    /// Sound: Original, Enhanced or Mute (Mute also reaches `gain`).
    mode: SoundMode,
    /// The Footsteps option.
    footsteps: bool,
    /// Where the enhanced sounds are, loaded when first wanted.
    sounds_dir: Option<std::path::PathBuf>,
    pack: Option<Arc<SoundPack>>,
}

impl Speaker {
    pub fn open(sdl: &sdl2::Sdl) -> Self {
        match try_open(sdl) {
            Some((audio, device, rate)) => Self {
                device: Some(device),
                _audio: Some(audio),
                sample_rate: rate,
                enabled: true,
                gain: 1.0,
                tracks: Arc::new(Mutex::new(HashMap::new())),
                rendering: Arc::new(AtomicBool::new(false)),
                area: None,
                sting: None,
                after_sting: None,
                interactive: true,
                mode: SoundMode::Original,
                footsteps: true,
                sounds_dir: None,
                pack: None,
            },
            None => Self {
                device: None,
                _audio: None,
                sample_rate: 44_100,
                enabled: true,
                gain: 1.0,
                tracks: Arc::new(Mutex::new(HashMap::new())),
                rendering: Arc::new(AtomicBool::new(false)),
                area: None,
                sting: None,
                after_sting: None,
                interactive: true,
                mode: SoundMode::Original,
                footsteps: true,
                sounds_dir: None,
                pack: None,
            },
        }
    }

    /// Where `<event>.wav` files for the enhanced mode are.
    pub fn set_sounds_dir(&mut self, dir: Option<std::path::PathBuf>) {
        self.sounds_dir = dir;
        self.pack = None;
    }

    /// Apply the Sound, Footsteps and volume settings.
    pub fn set_sound(&mut self, qol: &Qol) {
        self.gain = qol.sfx_gain();
        self.footsteps = qol.footsteps;
        self.mode = qol.sound;
        if self.mode == SoundMode::Enhanced && self.pack.is_none() && self.device.is_some() {
            if let Some(dir) = &self.sounds_dir {
                let p = SoundPack::load(dir, self.sample_rate);
                for w in &p.warnings {
                    eprintln!("enhanced sounds: {w}");
                }
                if p.clips.is_empty() {
                    eprintln!("enhanced sounds: none found in {}; using the original beeps", dir.display());
                }
                self.pack = Some(Arc::new(p));
            }
        }
    }

    pub fn set_interactive(&mut self, interactive: bool) {
        self.interactive = interactive;
        if !interactive {
            self.stop_music();
        }
    }

    pub fn toggle(&mut self) {
        self.enabled = !self.enabled;
    }

    pub fn play_turn(&mut self, message: &str, combat_hit: Option<bool>) {
        if !self.enabled {
            return;
        }
        let effects = speaker::effects_for(message, combat_hit);
        if self.mode == SoundMode::Enhanced {
            for (e, s) in effects.iter().zip(sfx::sequence(message, &effects)) {
                self.play_enhanced(s, Some(*e));
            }
        } else {
            for e in effects {
                self.play(e);
            }
        }
    }

    /// One of the original's effects: the beep, or in the enhanced sound mode
    /// the pack's sound for it (the beep if the pack has none).
    pub fn play(&mut self, effect: Effect) {
        if self.mode == SoundMode::Enhanced {
            self.play_enhanced(Sfx::for_effect(effect), Some(effect));
        } else {
            self.play_beep(effect);
        }
    }

    /// An event the original leaves silent: heard in the enhanced sound mode only.
    pub fn play_sfx(&mut self, s: Sfx) {
        if self.mode != SoundMode::Enhanced || (s.is_footstep() && !self.footsteps) {
            return;
        }
        self.play_enhanced(s, None);
    }

    fn play_enhanced(&mut self, s: Sfx, beep: Option<Effect>) {
        if !self.enabled || self.gain <= 0.0 {
            return;
        }
        let Some(clip) = self.pack.as_ref().and_then(|p| p.get(s)).cloned() else {
            if let Some(e) = beep {
                self.play_beep(e);
            }
            return;
        };
        let g = self.gain;
        let samples: Vec<i16> = if (g - 1.0).abs() > 0.001 { clip.iter().map(|&x| (f32::from(x) * g) as i16).collect() } else { clip.to_vec() };
        let buf = Arc::new(samples);
        let Some(dev) = self.device.as_mut() else { return };
        let mut m = dev.lock();
        if s.queued() {
            m.seq.push_back(buf);
        } else {
            // A step or the star field restarts rather than stacking.
            m.voices.retain(|(v, _, _)| *v != s);
            m.voices.push((s, buf, 0));
        }
    }

    fn play_beep(&mut self, effect: Effect) {
        if !self.enabled || self.gain <= 0.0 {
            return;
        }
        let Some(dev) = self.device.as_mut() else { return };
        let mut samples = speaker::render(&effect.tones(), self.sample_rate, sfx::BEEP_AMP);
        if (self.gain - 1.0).abs() > 0.001 {
            let g = self.gain;
            for s in &mut samples {
                *s = (*s as f32 * g) as i16;
            }
        }
        dev.lock().seq.push_back(Arc::new(samples));
    }

    /// Play `t` once, then switch to `then` (or silence).
    pub fn play_sting(&mut self, t: Track, then: Option<Track>) {
        if !self.interactive {
            return;
        }
        self.sting = Some(t);
        self.after_sting = then;
        if then.is_some() {
            self.area = then;
        }
        self.kick();
    }

    /// The looping area (or silence). A playing sting is left to finish first.
    pub fn set_area(&mut self, t: Option<Track>) {
        if !self.interactive {
            return;
        }
        self.area = t;
        if self.sting.is_none() {
            self.after_sting = t;
        }
        self.kick();
    }

    /// Apply volume, pause (F1 / unfocused), and start or fade the current track.
    pub fn sync_music(&mut self, qol: &Qol, paused: bool) {
        let gain = if self.interactive { qol.music_gain() } else { 0.0 };
        if let Some(dev) = self.device.as_mut() {
            let mut m = dev.lock();
            m.music.volume = 1.0;
            m.music_gain = gain;
            m.music.paused = paused;
            m.sfx_gain = 1.0;
        }
        if gain <= 0.0 {
            self.stop_music();
            return;
        }
        self.kick();
    }

    fn stop_music(&mut self) {
        if let Some(dev) = self.device.as_mut() {
            dev.lock().music.stop();
        }
        // Keep area/sting so turning music back on resumes the right track.
    }

    fn kick(&mut self) {
        if !self.interactive {
            return;
        }
        // If a sting has finished, move on to the area that follows it.
        if let Some(st) = self.sting {
            if self.is_finished(st) {
                self.sting = None;
            }
        }
        let want = self.sting.or(self.area);
        let Some(want) = want else {
            if let Some(dev) = self.device.as_mut() {
                let mut m = dev.lock();
                if m.music.current().is_some() {
                    m.music.stop();
                }
            }
            return;
        };
        self.ensure(want);
        let Some(buf) = self.cached(want) else { return };
        if let Some(dev) = self.device.as_mut() {
            let mut m = dev.lock();
            if m.music.current() != Some(want) {
                m.music.start(want, buf);
            }
        }
    }

    fn is_finished(&mut self, t: Track) -> bool {
        let Some(dev) = self.device.as_mut() else { return true };
        let m = dev.lock();
        m.music.current() == Some(t) && m.music.finished()
    }

    fn cached(&self, t: Track) -> Option<Arc<Vec<i16>>> {
        self.tracks.lock().ok()?.get(&t).cloned()
    }

    fn ensure(&mut self, first: Track) {
        if self.cached(first).is_some() {
            return;
        }
        if self.rendering.swap(true, Ordering::SeqCst) {
            return;
        }
        let tracks = Arc::clone(&self.tracks);
        let rendering = Arc::clone(&self.rendering);
        let rate = self.sample_rate;
        std::thread::Builder::new()
            .name("u2-music".into())
            .spawn(move || {
                // The current area first, so playback can start sooner.
                let mut order: Vec<Track> = vec![first];
                order.extend(Track::ALL.iter().copied().filter(|&t| t != first));
                for t in order {
                    let s = Arc::new(music::render(t, rate));
                    if let Ok(mut map) = tracks.lock() {
                        map.insert(t, s);
                    }
                }
                rendering.store(false, Ordering::SeqCst);
            })
            .ok();
    }
}

fn try_open(sdl: &sdl2::Sdl) -> Option<(sdl2::AudioSubsystem, sdl2::audio::AudioDevice<Mixer>, u32)> {
    let open = |audio: &sdl2::AudioSubsystem| {
        let desired = AudioSpecDesired { freq: Some(44_100), channels: Some(1), samples: Some(512) };
        audio.open_playback(None, &desired, |spec| Mixer { music: Player::new(spec.freq as u32), music_gain: 0.0, voices: Vec::new(), seq: VecDeque::new(), seq_pos: 0, sfx_gain: 1.0 }).ok().map(
            |dev| {
                let rate = dev.spec().freq as u32;
                dev.resume();
                (rate, dev)
            },
        )
    };
    if let Ok(audio) = sdl.audio() {
        if let Some((rate, q)) = open(&audio) {
            return Some((audio, q, rate));
        }
    }
    // Headless sessions often have no default device; the dummy driver still
    // accepts a device so the rest of the host does not have to special-case.
    // Restore the previous value afterwards so this process does not leak
    // SDL_AUDIODRIVER=dummy into later opens.
    let prev = std::env::var_os("SDL_AUDIODRIVER");
    std::env::set_var("SDL_AUDIODRIVER", "dummy");
    let result = sdl.audio().ok().and_then(|audio| open(&audio).map(|(rate, q)| (audio, q, rate)));
    match prev {
        Some(v) => std::env::set_var("SDL_AUDIODRIVER", v),
        None => std::env::remove_var("SDL_AUDIODRIVER"),
    }
    result
}

#[cfg(test)]
mod tests {
    use super::*;
    use u2_assets::qol::SoundMode;

    #[test]
    fn screenshot_and_defaults_leave_music_silent() {
        let q = Qol::default();
        assert_eq!(q.music_gain(), 0.0);
        let mut on = q;
        on.music = true;
        assert!(on.music_gain() > 0.0);
        // Mute is the sound effects only: the music is its own setting.
        on.sound = SoundMode::Mute;
        assert!(on.music_gain() > 0.0);
        assert_eq!(on.sfx_gain(), 0.0);
    }

    #[test]
    fn the_mixer_queues_beeps_and_overlaps_the_rest() {
        let mut m = Mixer { music: Player::new(44_100), music_gain: 0.0, voices: Vec::new(), seq: VecDeque::new(), seq_pos: 0, sfx_gain: 1.0 };
        m.seq.push_back(Arc::new(vec![100; 4]));
        m.seq.push_back(Arc::new(vec![200; 4]));
        m.voices.push((Sfx::Step, Arc::new(vec![1; 3]), 0));
        let mut out = [0i16; 10];
        m.callback(&mut out);
        // The two beeps play one after the other; the step is added alongside.
        assert_eq!(out, [101, 101, 101, 100, 200, 200, 200, 200, 0, 0]);
        assert!(m.seq.is_empty() && m.voices.is_empty());
    }

    /// Lengths of what is queued and sounding, from a real (dummy-driver) device.
    fn queued(s: &mut Speaker) -> (Vec<usize>, usize) {
        let m = s.device.as_mut().expect("the dummy driver opens").lock();
        (m.seq.iter().map(|c| c.len()).collect(), m.voices.len())
    }

    #[test]
    fn modes_choose_original_enhanced_or_silent() {
        let Ok(sdl) = sdl2::init() else { return };
        let mut s = Speaker::open(&sdl);
        let Some(dev) = &s.device else { return };
        dev.pause(); // nothing is consumed while the test counts
        s.set_sounds_dir(Some(std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../assets/enhanced/sounds")));
        let q = |m| Qol { sound: m, ..Qol::default() };
        let trap = |s: &mut Speaker| s.play_turn("ARGH! A trap!", None);

        // Original (the default): the beeps, in order, nothing for the silent events.
        s.set_sound(&q(SoundMode::Original));
        trap(&mut s);
        s.play_sfx(Sfx::Step);
        let (original, voices) = queued(&mut s);
        assert_eq!(original.len(), speaker::effects_for("ARGH! A trap!", None).len());
        assert_eq!(voices, 0);

        // Enhanced: the same count in the same order, plus a step beside them.
        s.device.as_mut().unwrap().lock().seq.clear();
        s.set_sound(&q(SoundMode::Enhanced));
        trap(&mut s);
        s.play_sfx(Sfx::Step);
        s.play_sfx(Sfx::Step);
        let (enhanced, voices) = queued(&mut s);
        assert_eq!(enhanced.len(), original.len());
        assert_ne!(enhanced, original, "other sounds");
        assert_eq!(voices, 1, "a repeated step restarts instead of stacking");
        // Footsteps off: no step, but the rest stays.
        s.device.as_mut().unwrap().lock().voices.clear();
        s.set_sound(&Qol { sound: SoundMode::Enhanced, footsteps: false, ..Qol::default() });
        s.play_sfx(Sfx::Step);
        s.play_sfx(Sfx::Coin);
        assert_eq!(queued(&mut s).1, 1);

        // Mute: nothing more is queued.
        s.device.as_mut().unwrap().lock().seq.clear();
        s.device.as_mut().unwrap().lock().voices.clear();
        s.set_sound(&q(SoundMode::Mute));
        trap(&mut s);
        s.play_sfx(Sfx::Coin);
        assert_eq!(queued(&mut s), (vec![], 0));
        assert_eq!(s.gain, 0.0);
    }
}
