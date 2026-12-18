//! Physical model of the espresso machine, exposed to the control logic
//! through the same `MachineIo` trait the real board implements.
//!
//! All numbers are rough, chosen to make a believable shot with the default
//! shot config (9 bar, 2 ml/s flow restriction) at a medium grind. They are
//! not measurements of the Anita: adjust them as you learn the real machine.

use annita_core::{
    conversions::{pressure_mv_to_bar, PRESSURE_SENSOR_FULL_SCALE_BAR, PRESSURE_SENSOR_FULL_SCALE_MV},
    io::MachineIo,
    pump::{get_pump_flow_per_click, PUMP_RANGE},
    snapshot::Flow,
};
use anyhow::{anyhow, Result};
use serde::Serialize;

/// Mains frequency: one pump stroke per cycle.
const MAINS_HZ: f32 = 50.0;
const AMBIENT_C: f32 = 22.0;
const INLET_WATER_C: f32 = 22.0;

/// Boiler heating element power, W.
const HEATER_W: f32 = 1000.0;
/// Heat capacity of boiler water + brass, J/K.
const BOILER_HEAT_CAPACITY: f32 = 1500.0;
/// Heat loss to the room, W/K.
const BOILER_LOSS_W_PER_K: f32 = 2.5;
/// The machine's own thermostat (assumed in series with the firmware relay).
const THERMOSTAT_ON_BELOW_C: f32 = 92.0;
const THERMOSTAT_OFF_ABOVE_C: f32 = 96.0;

/// Water needed to fill the basket headspace and soak the puck before
/// pressure builds, ml.
const HEADSPACE_ML: f32 = 20.0;
/// How much the system flexes: ml of extra water per bar.
const COMPLIANCE_ML_PER_BAR: f32 = 1.0;
/// Over-pressure valve opening pressure, bar.
const OPV_BAR: f32 = 11.0;
const OPV_ML_PER_S_PER_BAR: f32 = 5.0;
/// Puck resistance (bar per ml/s) at grind 0 (coarse) and 1 (fine).
const PUCK_R_COARSE: f32 = 1.0;
const PUCK_R_FINE: f32 = 15.0;
/// The puck loses this fraction of its resistance as `PUCK_EROSION_ML` passes through.
const PUCK_EROSION: f32 = 0.35;
const PUCK_EROSION_ML: f32 = 60.0;

const PRESSURE_NOISE_BAR: f32 = 0.03;
/// Averaging time for the displayed pump flow, s.
const PUMP_FLOW_SMOOTHING_S: f32 = 0.5;
/// MAX6675 resolution.
const THERMOCOUPLE_STEP_C: f32 = 0.25;

/// What the user can change from the UI.
#[derive(Debug, Clone, Serialize)]
pub struct Inputs {
    pub brew_switch: bool,
    /// 0 = coarse (gusher), 1 = fine (choked).
    pub grind: f32,
    pub fault_thermocouple: bool,
    pub fault_pressure_sensor: bool,
    pub fault_no_zero_cross: bool,
}

/// True physical state (what is really happening, not what sensors report).
#[derive(Debug, Clone, Serialize)]
pub struct Physics {
    pub boiler_temp: f32,
    pub heater_on: bool,
    pub pressure: f32,
    /// Water still needed before the basket is full, ml.
    pub headspace_left: f32,
    pub pump_flow: f32,
    pub puck_flow: f32,
    pub opv_flow: f32,
    pub cup_weight: f32,
    pub water_through_puck: f32,
    pub puck_resistance: f32,
    pub pump_power: u8,
    pub valve_open: bool,
    /// Clicks in the last mains cycle (for the UI's pump animation).
    pub pump_clicking: bool,
}

pub struct SimMachine {
    pub inputs: Inputs,
    pub physics: Physics,
    psm_accumulator: u32,
    mains_phase: f32,
    clicks_since_read: u32,
    seconds_since_read: f32,
    rng: u32,
}

impl SimMachine {
    pub fn new() -> Self {
        SimMachine {
            inputs: Inputs {
                brew_switch: false,
                grind: 0.25,
                fault_thermocouple: false,
                fault_pressure_sensor: false,
                fault_no_zero_cross: false,
            },
            physics: Physics {
                boiler_temp: 94.0,
                heater_on: false,
                pressure: 0.0,
                headspace_left: HEADSPACE_ML,
                pump_flow: 0.0,
                puck_flow: 0.0,
                opv_flow: 0.0,
                cup_weight: 0.0,
                water_through_puck: 0.0,
                puck_resistance: 0.0,
                pump_power: 0,
                valve_open: false,
                pump_clicking: false,
            },
            psm_accumulator: 0,
            mains_phase: 0.0,
            clicks_since_read: 0,
            seconds_since_read: 0.0,
            rng: 0x1234_5678,
        }
    }

    /// Put a fresh puck in and an empty cup under it.
    pub fn new_shot(&mut self) {
        let p = &mut self.physics;
        p.headspace_left = HEADSPACE_ML;
        p.cup_weight = 0.0;
        p.water_through_puck = 0.0;
        p.pressure = 0.0;
    }

    pub fn set_boiler_temp(&mut self, celsius: f32) {
        self.physics.boiler_temp = celsius;
    }

    /// Advance the physics by `dt` seconds.
    pub fn step(&mut self, dt: f32) {
        // Pump: same pulse-skip accumulator as the firmware's PSM driver,
        // one decision per mains cycle, each fired cycle is one full stroke.
        let mut clicks = 0;
        self.mains_phase += dt * MAINS_HZ;
        while self.mains_phase >= 1.0 {
            self.mains_phase -= 1.0;
            if self.inputs.fault_no_zero_cross {
                continue;
            }
            self.psm_accumulator += self.physics.pump_power as u32;
            if self.psm_accumulator >= PUMP_RANGE as u32 {
                self.psm_accumulator -= PUMP_RANGE as u32;
                clicks += 1;
            }
        }
        self.clicks_since_read += clicks;
        self.seconds_since_read += dt;

        let p = &mut self.physics;
        p.pump_clicking = clicks > 0;
        let pumped_ml = clicks as f32 * get_pump_flow_per_click(&p.pressure);
        // Strokes are discrete (most 10 ms steps have none): show a ~0.5 s average.
        let alpha = (dt / PUMP_FLOW_SMOOTHING_S).min(1.0);
        p.pump_flow += (pumped_ml / dt - p.pump_flow) * alpha;

        // Hydraulics. With the three-way valve closed the group is vented to
        // the drip tray and the pump (if running) just recirculates.
        let fresh_r = PUCK_R_COARSE + (PUCK_R_FINE - PUCK_R_COARSE) * self.inputs.grind.clamp(0.0, 1.0);
        let erosion = 1.0 - PUCK_EROSION * (p.water_through_puck / PUCK_EROSION_ML).min(1.0);
        p.puck_resistance = fresh_r * erosion;

        if p.valve_open {
            let mut volume_in = pumped_ml;
            if p.headspace_left > 0.0 {
                let fill = volume_in.min(p.headspace_left);
                p.headspace_left -= fill;
                volume_in -= fill;
                // Slight pressure while the basket fills.
                p.pressure = 0.3 * (1.0 - p.headspace_left / HEADSPACE_ML);
            }
            let saturated = p.headspace_left <= 0.0;
            p.puck_flow = if saturated { p.pressure / p.puck_resistance } else { 0.0 };
            p.opv_flow = ((p.pressure - OPV_BAR).max(0.0)) * OPV_ML_PER_S_PER_BAR;
            if saturated {
                let net = volume_in - (p.puck_flow + p.opv_flow) * dt;
                p.pressure = (p.pressure + net / COMPLIANCE_ML_PER_BAR).max(0.0);
            }
            let out = p.puck_flow * dt;
            p.water_through_puck += out;
            p.cup_weight += out;
        } else {
            p.puck_flow = 0.0;
            p.opv_flow = 0.0;
            p.pressure *= (-dt / 0.15).exp();
        }

        // Boiler: the firmware leaves its relay on, so the machine's own
        // thermostat decides. Incoming cold water cools it during a shot.
        if p.boiler_temp < THERMOSTAT_ON_BELOW_C {
            p.heater_on = true;
        } else if p.boiler_temp > THERMOSTAT_OFF_ABOVE_C {
            p.heater_on = false;
        }
        let heat_in = if p.heater_on { HEATER_W } else { 0.0 };
        let loss = (p.boiler_temp - AMBIENT_C) * BOILER_LOSS_W_PER_K;
        let water_cooling = pumped_ml / dt * 4.186 * (p.boiler_temp - INLET_WATER_C);
        p.boiler_temp += (heat_in - loss - water_cooling) / BOILER_HEAT_CAPACITY * dt;
    }

    fn noise(&mut self) -> f32 {
        // xorshift32, mapped to roughly -1..1
        let mut x = self.rng;
        x ^= x << 13;
        x ^= x >> 17;
        x ^= x << 5;
        self.rng = x;
        (x as f32 / u32::MAX as f32) * 2.0 - 1.0
    }
}

impl MachineIo for SimMachine {
    fn read_pressure(&mut self) -> Result<f32> {
        // Disconnected sensor: the ADC reads ~0 mV, which looks like 0 bar.
        let millivolts = if self.inputs.fault_pressure_sensor {
            0.0
        } else {
            let bar = self.physics.pressure + self.noise() * PRESSURE_NOISE_BAR;
            bar / PRESSURE_SENSOR_FULL_SCALE_BAR * PRESSURE_SENSOR_FULL_SCALE_MV
        };
        let millivolts = millivolts.clamp(0.0, PRESSURE_SENSOR_FULL_SCALE_MV) as u16;
        Ok(pressure_mv_to_bar(millivolts))
    }

    fn read_boiler_temp(&mut self) -> Result<f32> {
        if self.inputs.fault_thermocouple {
            return Err(anyhow!("MAX6675: thermocouple open"));
        }
        let t = self.physics.boiler_temp;
        Ok((t / THERMOCOUPLE_STEP_C).round() * THERMOCOUPLE_STEP_C)
    }

    fn read_flow(&mut self) -> Result<Flow> {
        // The real flow sensors aren't wired yet (firmware returns mock values);
        // here they report the simulated truth, in ml/s.
        Ok(Flow {
            enter: self.physics.pump_flow,
            exit: self.physics.puck_flow,
        })
    }

    fn brew_switch(&mut self) -> bool {
        self.inputs.brew_switch
    }

    fn set_pump_power(&mut self, power: u8) {
        self.physics.pump_power = power.min(PUMP_RANGE);
    }

    fn set_valve(&mut self, open: bool) {
        if open && !self.physics.valve_open {
            self.new_shot();
        }
        self.physics.valve_open = open;
    }

    fn pump_clicks_per_second(&mut self) -> i32 {
        let cps = if self.seconds_since_read > 0.0 {
            self.clicks_since_read as f32 / self.seconds_since_read
        } else {
            0.0
        };
        self.clicks_since_read = 0;
        self.seconds_since_read = 0.0;
        cps.round() as i32
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use annita_core::shot::{Controller, EspressoConfig, TICK_PERIOD};

    /// Run the real controller against the model for `seconds`.
    fn run_shot(grind: f32, seconds: f32) -> (SimMachine, Controller) {
        let mut m = SimMachine::new();
        m.inputs.grind = grind;
        m.inputs.brew_switch = true;
        let mut c = Controller::new(EspressoConfig::default());
        let dt = 0.01;
        let steps_per_tick = (TICK_PERIOD.as_secs_f32() / dt).round() as usize;
        let ticks = (seconds / TICK_PERIOD.as_secs_f32()) as usize;
        for _ in 0..ticks {
            c.tick(&mut m);
            for _ in 0..steps_per_tick {
                m.step(dt);
            }
        }
        (m, c)
    }

    #[test]
    fn medium_grind_reaches_espresso_pressure() {
        let (m, _) = run_shot(0.25, 30.0);
        assert!(m.physics.pressure > 7.0, "pressure {}", m.physics.pressure);
        assert!(m.physics.cup_weight > 10.0, "cup {}", m.physics.cup_weight);
    }

    #[test]
    fn pressure_stays_below_opv_and_sensor_range() {
        let (m, _) = run_shot(1.0, 30.0);
        assert!(m.physics.pressure < OPV_BAR + 1.0);
    }

    #[test]
    fn no_zero_cross_means_no_flow() {
        let mut m = SimMachine::new();
        m.inputs.fault_no_zero_cross = true;
        m.set_pump_power(100);
        m.set_valve(true);
        for _ in 0..100 {
            m.step(0.01);
        }
        assert_eq!(m.physics.headspace_left, HEADSPACE_ML);
    }
}
