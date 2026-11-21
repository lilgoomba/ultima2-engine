//! Original modal-loop pacing for the Upgrade build (SPEC §22).
//!
//! The Upgrade fixes the old CPU calibration count below its baseline, so the
//! calibrated busy delays are zero by default. Pacing instead comes from the
//! loader's timer option (`U2.CFG` byte 2): when enabled, a render waits for
//! three DOS clock changes unless a key is waiting, and every space frame
//! waits for one change. DOS clock changes follow the 18.2 Hz BIOS tick.
use crate::error::{AssetError, Result};
use std::time::Duration;

/// One PC BIOS timer tick: 65536 / 1,193,182 Hz.
pub const BIOS_TICK: Duration = Duration::from_nanos(54_925_439);

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Cadence {
    /// U2.CFG byte 2 set: wait on the DOS clock.
    pub clock_sync: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Pace {
    pub period: Duration,
    /// A pending key ends the wait at once (render waits only).
    pub key_interrupts: bool,
}

/// Host floor when the original would run unthrottled at CPU speed.
const UNTHROTTLED: Duration = Duration::from_millis(16);

impl Cadence {
    /// A missing U2.CFG means the loader's default (bytes all zero). The byte
    /// is a boolean in the loader; anything other than 0/1 is rejected.
    pub fn from_cfg(data: Option<&[u8]>) -> Result<Self> {
        match data.map(|d| d.get(2).copied()) {
            None => Ok(Cadence { clock_sync: false }),
            Some(Some(0)) => Ok(Cadence { clock_sync: false }),
            Some(Some(1)) => Ok(Cadence { clock_sync: true }),
            Some(Some(v)) => Err(AssetError::Invalid(format!("U2.CFG timer option {v} is not 0 or 1"))),
            Some(None) => Err(AssetError::Invalid("U2.CFG is shorter than the timer option byte".into())),
        }
    }
    fn ticks(self, n: u32, key_interrupts: bool) -> Pace {
        Pace { period: if self.clock_sync { BIOS_TICK * n } else { UNTHROTTLED }, key_interrupts: key_interrupts && self.clock_sync }
    }
    /// Plane poll and landing-scan step: one render wait (three ticks).
    pub fn render_poll(self) -> Pace {
        self.ticks(3, true)
    }
    /// Space frame: one tick, not interrupted by keys.
    pub fn space_frame(self) -> Pace {
        self.ticks(1, false)
    }
    /// 0x2562 direction-prompt timeout. Each poll calls 0x4B96, so with
    /// clock sync the 16-bit counter wraps after 65,536 BIOS ticks
    /// (~59.99 min). Without clock sync 0x4B96 is a no-op and the original
    /// is CPU-bound; the engine then keeps the 2.75 s 8088 estimate.
    pub fn direction_timeout(self) -> Duration {
        if self.clock_sync {
            BIOS_TICK * 65_536
        } else {
            Duration::from_millis(2_750)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn config_byte_selects_clock_sync() {
        assert!(Cadence::from_cfg(Some(&[0, 0, 1, 2])).unwrap().clock_sync);
        assert!(!Cadence::from_cfg(Some(&[0, 0, 0])).unwrap().clock_sync);
        assert!(!Cadence::from_cfg(None).unwrap().clock_sync);
        assert!(Cadence::from_cfg(Some(&[0, 0, 7])).is_err());
        assert!(Cadence::from_cfg(Some(&[0])).is_err());
        let c = Cadence { clock_sync: true };
        assert_eq!(c.render_poll().period.as_micros(), 164_776);
        assert!(c.render_poll().key_interrupts);
        assert!(!c.space_frame().key_interrupts);
        assert_eq!(c.space_frame().period, BIOS_TICK);
        assert_eq!(c.direction_timeout().as_secs(), 3_599);
        assert_eq!(Cadence { clock_sync: false }.direction_timeout(), Duration::from_millis(2_750));
    }
}
