use std::{
    fmt,
    time::{Duration, SystemTime},
};

use crate::{
    actuators::{psm::calculate_cps, pump::get_pump_flow},
    board::board::Board,
    sensors::{
        flow::{self, calculate_espresso_flow},
        pressure::read_pressure,
        temperature,
    },
    ESPRESSO_SYSTEM_STACK,
};
use anyhow::Result;
use serde::Serialize;

#[derive(Clone, Serialize)]
pub struct EspressoStateSnapshot {
    pub pressure: f32,
    pub boiler_temp: f32,
    pub estimated_espresso_flow: f32,
    pub time: SystemTime,
    pub elapsed_time_from_last_read: Duration,
    pub estimated_weight: f32,
    pub measured_flow: flow::Flow,
    pub espresso_flow: f32,
    pub pressure_change_speed: f32,
    pub pump_flow: f32,
}
impl fmt::Debug for EspressoStateSnapshot {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("EspressoStateSnapshot")
            .field("pressure", &self.pressure) // Assuming Modem doesn't implement Debug
            .field("boiler_temp", &self.boiler_temp) // Assuming Modem doesn't implement Debug
            .field("estimated_espresso_flow", &self.estimated_espresso_flow) // Assuming Modem doesn't implement Debug
            .field("time", &self.time) // Assuming Modem doesn't implement Debug
            .field(
                "elapsed_time_from_last_read",
                &self.elapsed_time_from_last_read,
            ) // Assuming Modem doesn't implement Debug
            .field("estimated_weight", &self.estimated_weight) // Assuming Modem doesn't implement Debug
            .field("measured_flow", &self.measured_flow) // Assuming Modem doesn't implement Debug
            .field("espresso_flow", &self.espresso_flow) // Assuming Modem doesn't implement Debug
            .field("pressure_change_speed", &self.pressure_change_speed) // Assuming Modem doesn't implement Debug
            .field("pump_flow", &self.pump_flow) // Assuming Modem doesn't implement Debug
            .finish()
    }
}

impl EspressoStateSnapshot {
    pub fn get_state(board: &mut Board) -> Result<EspressoStateSnapshot> {
        let pressure = read_pressure(board)?;
        let boiler_temp = temperature::read_temperature(board)?;
        let measured_flow = flow::read_flow(board)?;
        let espresso_flow = calculate_espresso_flow(board)?;

        let current_time = SystemTime::now();
        let cps = calculate_cps();
        let (elapsed_time, pressure_change_speed) = change_since_last_snapshot(current_time, pressure);

        Ok(EspressoStateSnapshot {
            pressure,
            boiler_temp,
            estimated_espresso_flow: 0.0,
            estimated_weight: 0.0,
            measured_flow,
            time: current_time,
            elapsed_time_from_last_read: elapsed_time,
            espresso_flow,
            pressure_change_speed,
            pump_flow: get_pump_flow(cps, &pressure),
        })
    }
}

/// Send a snapshot to the app over the `snapshot_state` BLE characteristic.
pub fn publish_snapshot(board: &Board, snapshot: &EspressoStateSnapshot) {
    let json = match serde_json::to_string(snapshot) {
        Ok(j) => j,
        Err(e) => {
            log::error!("Failed to serialize snapshot: {:?}", e);
            return;
        }
    };
    match board.ble_characteristics.get("snapshot_state") {
        Some(characteristic) => {
            characteristic.lock().set_value(json.as_bytes()).notify();
        }
        None => log::warn!("snapshot_state characteristic not registered yet"),
    }
}

/// Maximum number of snapshots kept in memory (~30 s at the shot loop rate).
pub const MAX_SNAPSHOTS: usize = 120;

/// Push a snapshot, dropping the oldest ones beyond `MAX_SNAPSHOTS`.
pub fn push_snapshot(snapshot: EspressoStateSnapshot) {
    if let Some(stack) = ESPRESSO_SYSTEM_STACK.get() {
        let mut stack = match stack.lock() {
            Ok(s) => s,
            Err(poisoned) => poisoned.into_inner(),
        };
        stack.push(snapshot);
        if stack.len() > MAX_SNAPSHOTS {
            let excess = stack.len() - MAX_SNAPSHOTS;
            stack.drain(..excess);
        }
    } else {
        log::error!("ESPRESSO_SYSTEM_STACK is not initialized");
    }
}

/// Forget all snapshots (e.g. at the start of a shot, so the first
/// pressure-change reading isn't computed against a stale snapshot).
pub fn clear_snapshots() {
    if let Some(stack) = ESPRESSO_SYSTEM_STACK.get() {
        match stack.lock() {
            Ok(mut s) => s.clear(),
            Err(poisoned) => poisoned.into_inner().clear(),
        }
    }
}

/// Elapsed time and pressure change speed (bar/s) relative to the newest
/// snapshot. Both are zero when there is no previous snapshot or no time passed.
fn change_since_last_snapshot(current_time: SystemTime, current_pressure: f32) -> (Duration, f32) {
    let last = ESPRESSO_SYSTEM_STACK
        .get()
        .and_then(|stack| stack.lock().ok().and_then(|s| s.last().map(|l| (l.time, l.pressure))));
    match last {
        Some((last_time, last_pressure)) => {
            let elapsed = current_time.duration_since(last_time).unwrap_or_default();
            let secs = elapsed.as_secs_f32();
            let speed = if secs > 0.0 { (current_pressure - last_pressure) / secs } else { 0.0 };
            (elapsed, speed)
        }
        None => (Duration::ZERO, 0.0),
    }
}

fn calculated_weight() {
    // TODO calculate the weight with the flow in and flow out.
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn change_with_no_history_is_zero() {
        let (elapsed, speed) = change_since_last_snapshot(SystemTime::now(), 4.0);
        assert_eq!(elapsed, Duration::ZERO);
        assert_eq!(speed, 0.0);
    }
}
