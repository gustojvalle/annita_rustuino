use std::{fmt, time::Duration};

use anyhow::Result;
use serde::Serialize;

use crate::{
    clock::{serialize_system_time, SystemTime},
    io::MachineIo,
    pump::get_pump_flow,
    shot::ShotState,
};

#[derive(Debug, Clone, Serialize)]
pub struct Flow {
    pub enter: f32,
    pub exit: f32,
}

/// One reading of the machine. Serialized as-is over BLE to the app, so
/// field names and types must stay in step with controls_app's model.
#[derive(Clone, Serialize)]
pub struct EspressoStateSnapshot {
    pub pressure: f32,
    pub boiler_temp: f32,
    pub estimated_espresso_flow: f32,
    #[serde(serialize_with = "serialize_system_time")]
    pub time: SystemTime,
    pub elapsed_time_from_last_read: Duration,
    pub estimated_weight: f32,
    pub measured_flow: Flow,
    pub espresso_flow: f32,
    pub pressure_change_speed: f32,
    pub pump_flow: f32,
    /// Idle, brewing, finished or aborted (set by the controller).
    pub shot_state: ShotState,
    /// Seconds since the shot started, while brewing.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub shot_time_s: Option<f32>,
}

impl fmt::Debug for EspressoStateSnapshot {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("EspressoStateSnapshot")
            .field("pressure", &self.pressure)
            .field("boiler_temp", &self.boiler_temp)
            .field("estimated_espresso_flow", &self.estimated_espresso_flow)
            .field("time", &self.time)
            .field("elapsed_time_from_last_read", &self.elapsed_time_from_last_read)
            .field("estimated_weight", &self.estimated_weight)
            .field("measured_flow", &self.measured_flow)
            .field("espresso_flow", &self.espresso_flow)
            .field("pressure_change_speed", &self.pressure_change_speed)
            .field("pump_flow", &self.pump_flow)
            .finish()
    }
}

impl EspressoStateSnapshot {
    /// Read all sensors. `previous` is the last snapshot of this shot, used
    /// for elapsed time and pressure change speed.
    pub fn read(
        io: &mut impl MachineIo,
        previous: Option<&EspressoStateSnapshot>,
    ) -> Result<EspressoStateSnapshot> {
        let pressure = io.read_pressure()?;
        let boiler_temp = io.read_boiler_temp()?;
        let measured_flow = io.read_flow()?;
        let espresso_flow = measured_flow.enter - measured_flow.exit;
        let cps = io.pump_clicks_per_second();

        let time = SystemTime::now();
        let (elapsed, pressure_change_speed) = match previous {
            Some(prev) => {
                let elapsed = time.duration_since(prev.time).unwrap_or_default();
                let secs = elapsed.as_secs_f32();
                let speed = if secs > 0.0 { (pressure - prev.pressure) / secs } else { 0.0 };
                (elapsed, speed)
            }
            None => (Duration::ZERO, 0.0),
        };

        Ok(EspressoStateSnapshot {
            pressure,
            boiler_temp,
            estimated_espresso_flow: 0.0,
            time,
            elapsed_time_from_last_read: elapsed,
            estimated_weight: 0.0,
            measured_flow,
            espresso_flow,
            pressure_change_speed,
            pump_flow: get_pump_flow(cps, &pressure),
            shot_state: ShotState::Idle,
            shot_time_s: None,
        })
    }
}
