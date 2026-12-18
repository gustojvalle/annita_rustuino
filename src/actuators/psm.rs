//! Pump phase control (PSM) support on top of `rbd_dimmer`.
//!
//! `rbd_dimmer` drives the triac from an ISR timer, but it only re-arms on a
//! zero crossing when somebody calls `rbd_dimmer::wait_zero_crossing()` for
//! every half-cycle. Without that loop the pump fires once and then never
//! again, so `start_zero_crossing_thread` must run for the pump to work.

use std::sync::atomic::{AtomicU8, Ordering};
use std::thread;

use crate::actuators::pump::{MAX_PUMP_CLICKS_PER_SECOND, PUMP_RANGE};

/// Last power (0..=PUMP_RANGE) commanded to the pump.
static PUMP_POWER: AtomicU8 = AtomicU8::new(0);

/// Spawn the thread that waits for every mains zero crossing and resets the
/// dimmer tick counter. Must be called once, after `DevicesDimmerManager::init`.
pub fn start_zero_crossing_thread() -> anyhow::Result<()> {
    thread::Builder::new()
        .name("psm-zero-cross".into())
        .stack_size(4096)
        .spawn(|| loop {
            if let Err(e) = rbd_dimmer::wait_zero_crossing() {
                log::error!("Zero-crossing wait failed: {:?}", e);
                thread::sleep(std::time::Duration::from_millis(100));
            }
        })?;
    Ok(())
}

pub fn record_pump_power(power: u8) {
    PUMP_POWER.store(power, Ordering::Relaxed);
}

/// Estimated pump clicks per second.
///
/// The vibratory pump clicks once per mains cycle (50/s at 50 Hz). We have no
/// click sensor, so this is estimated from the commanded power rather than
/// measured. Gaggiuino measures it with pulse-skip PSM; with phase-angle
/// dimming this is an approximation that needs validating on the machine.
pub fn calculate_cps() -> i32 {
    let power = PUMP_POWER.load(Ordering::Relaxed) as f32;
    ((power / PUMP_RANGE as f32) * MAX_PUMP_CLICKS_PER_SECOND as f32).round() as i32
}
