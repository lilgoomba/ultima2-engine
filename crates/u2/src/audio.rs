//! SDL playback of the measured PC-speaker tones, mixed with the engine's
//! own area music. Opening the device is best-effort: a missing audio
//! output (Xvfb, headless smokes) stays silent and does not fail the host.
//!
//! Music is mixed on the audio callback (wall-clock), so turbo and other
//! speed settings never change its tempo. Effects stay a separate layer.

use sdl2::audio::{AudioCallback, AudioSpecDesired};
use std::collections::HashMap;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use u2_assets::music::{self, Player, Track};
use u2_assets::qol::Qol;
use u2_assets::speaker::{self, Effect};

struct Mixer {
    music: Player,
    music_gain: f32,
    voices: Vec<(Arc<Vec<i16>>, usize)>,
    sfx_gain: f32,
}

impl AudioCallback for Mixer {
    type Channel = i16;

    fn callback(&mut self, out: &mut [i16]) {
        for dst in out.iter_mut() {
            let mut acc = (self.music.sample() as f32 * self.music_gain) as i32;
            for (s, p) in &mut self.voices {
                if let Some(&x) = s.get(*p) {
                    acc += (f32::from(x) * self.sfx_gain) as i32;
                    *p += 1;
                }
            }
            *dst = acc.clamp(-32767, 32767) as i16;
        }
        self.voices.retain(|(s, p)| *p < s.len());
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
            },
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
        for e in speaker::effects_for(message, combat_hit) {
            self.play(e);
        }
    }

    pub fn play(&mut self, effect: Effect) {
        if !self.enabled || self.gain <= 0.0 {
            return;
        }
        let Some(dev) = self.device.as_mut() else { return };
        let mut samples = speaker::render(&effect.tones(), self.sample_rate, 8_000);
        if (self.gain - 1.0).abs() > 0.001 {
            let g = self.gain;
            for s in &mut samples {
                *s = (*s as f32 * g) as i16;
            }
        }
        let buf = Arc::new(samples);
        dev.lock().voices.push((buf, 0));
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
        audio.open_playback(None, &desired, |spec| Mixer { music: Player::new(spec.freq as u32), music_gain: 0.0, voices: Vec::new(), sfx_gain: 1.0 }).ok().map(|dev| {
            let rate = dev.spec().freq as u32;
            dev.resume();
            (rate, dev)
        })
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
    result.map(|(audio, q, rate)| (audio, q, rate))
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
        on.sound = SoundMode::Mute;
        assert_eq!(on.music_gain(), 0.0);
    }
}
