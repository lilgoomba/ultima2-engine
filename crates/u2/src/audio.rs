//! SDL playback of the measured PC-speaker tones. Opening the device is
//! best-effort: a missing audio output (Xvfb, headless smokes) stays silent
//! and does not fail the host.

use sdl2::audio::AudioSpecDesired;
use u2_assets::speaker::{self, Effect};

pub struct Speaker {
    device: Option<sdl2::audio::AudioQueue<i16>>,
    _audio: Option<sdl2::AudioSubsystem>,
    sample_rate: u32,
    /// DS:0x54D starts at 0 (sound on). Ctrl-S xors that flag; we store the
    /// playable sense (true = not muted).
    pub enabled: bool,
    /// Combined master × effects gain (0..=1). Applied on top of `enabled`.
    pub gain: f32,
}

impl Speaker {
    pub fn open(sdl: &sdl2::Sdl) -> Self {
        match try_open(sdl) {
            Some((audio, device, rate)) => Self { device: Some(device), _audio: Some(audio), sample_rate: rate, enabled: true, gain: 1.0 },
            None => Self { device: None, _audio: None, sample_rate: 22_050, enabled: true, gain: 1.0 },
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
        let _ = dev.queue_audio(&samples);
    }
}

fn try_open(sdl: &sdl2::Sdl) -> Option<(sdl2::AudioSubsystem, sdl2::audio::AudioQueue<i16>, u32)> {
    let open = |audio: &sdl2::AudioSubsystem| {
        let desired = AudioSpecDesired { freq: Some(22_050), channels: Some(1), samples: Some(512) };
        audio.open_queue::<i16, _>(None, &desired).ok().map(|q| {
            let rate = q.spec().freq as u32;
            q.resume();
            (rate, q)
        })
    };
    if let Ok(audio) = sdl.audio() {
        if let Some((rate, q)) = open(&audio) {
            return Some((audio, q, rate));
        }
    }
    // Headless sessions often have no default device; the dummy driver still
    // accepts a queue so the rest of the host does not have to special-case.
    std::env::set_var("SDL_AUDIODRIVER", "dummy");
    let audio = sdl.audio().ok()?;
    let (rate, q) = open(&audio)?;
    Some((audio, q, rate))
}
