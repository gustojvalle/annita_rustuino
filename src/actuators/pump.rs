use anyhow::Ok;
use esp_idf_hal::io::Error;

use crate::functional::espresso_state::EspressoStateSnapshot;

pub const PRESSURE_INEFFICIENCY_COEFFICIENT: [f32; 7] =
    [0.045, 0.015, 0.0033, 0.000685, 0.000045, 0.009, -0.0018];

pub static FLOW_PER_CLICK_AT_ZERO_BAR: f32 = 0.27;
pub static MAX_PUMP_CLICKS_PER_SECOND: i32 = 50;
pub static FPC_MULTIPLIER: f32 = 1.2;
pub static PUMP_RANGE: u8 = 100;

struct PumpState {
    clicks: u16,
}

pub struct PumpConfig {
    flow_per_click_at_zero_bar: f32,
    max_pump_clicks_per_second: i32,
    fpc_multiplier: f32,
}
impl PumpConfig {
    pub fn default() -> PumpConfig {
        return PumpConfig {
            flow_per_click_at_zero_bar: FLOW_PER_CLICK_AT_ZERO_BAR,
            max_pump_clicks_per_second: MAX_PUMP_CLICKS_PER_SECOND,
            fpc_multiplier: FPC_MULTIPLIER,
        };
    }
}

// constants pulle from gaggiuino assuming the pump will be similar.
// https://github.com/Zer0-bit/gaggiuino/blob/release/stm32-blackpill/src/peripherals/pump.cpp

pub fn pump_init(power_line_frequency: i32, pump_flow_at_zero: f32) -> PumpConfig {
    return PumpConfig::default();
}

fn get_pump_pct(
    target_pressure: &f32,
    flow_restriction: &f32,
    current_state: &EspressoStateSnapshot,
) -> f32 {
    if target_pressure == &0.0 {
        return 0.0;
    }

    let diff = target_pressure - current_state.pressure;
    let max_pump_pct = if flow_restriction <= &0.0 {
        1.0
    } else {
        get_clicks_per_second_for_flow(flow_restriction, &current_state.pressure)
            / MAX_PUMP_CLICKS_PER_SECOND as f32
    };
    let pump_pct_to_maintain_flow =
        get_clicks_per_second_for_flow(&current_state.pump_flow, &current_state.pressure)
            / MAX_PUMP_CLICKS_PER_SECOND as f32;

    if diff > 2.0 {
        return max_pump_pct.min(0.25 + 0.2 * diff);
    }

    if diff > 0.0 {
        return max_pump_pct.min(pump_pct_to_maintain_flow * 0.95 + 0.1 + 0.2 * diff);
    }

    if current_state.pressure_change_speed < 0.0 {
        return max_pump_pct.min(pump_pct_to_maintain_flow * 0.2);
    }

    0.0
}

pub fn set_pump_pressure(
    target_pressure: &f32,
    flow_restriction: &f32,
    current_state: &EspressoStateSnapshot,
) {
    let pump_pct = get_pump_pct(target_pressure, flow_restriction, current_state);
    set_pump_to_raw_value((pump_pct * PUMP_RANGE as f32) as u8);
}

pub fn set_pump_off() {
    pump_set(0);
}

pub fn set_pump_full_on() {
    pump_set(PUMP_RANGE);
}

fn set_pump_to_raw_value(val: u8) {
    pump_set(val);
}

fn get_pump_flow_per_click(pressure: &f32) -> f32 {
    if pressure == &0.0 {
        return FLOW_PER_CLICK_AT_ZERO_BAR * FPC_MULTIPLIER;
    }
    let fpc = (PRESSURE_INEFFICIENCY_COEFFICIENT[5] / pressure
        + PRESSURE_INEFFICIENCY_COEFFICIENT[6])
        * (-pressure * pressure)
        + (FLOW_PER_CLICK_AT_ZERO_BAR - PRESSURE_INEFFICIENCY_COEFFICIENT[0])
        - (PRESSURE_INEFFICIENCY_COEFFICIENT[1]
            + (PRESSURE_INEFFICIENCY_COEFFICIENT[2]
                - (PRESSURE_INEFFICIENCY_COEFFICIENT[3]
                    - PRESSURE_INEFFICIENCY_COEFFICIENT[4] * pressure)
                    * pressure)
                * pressure)
            * pressure;
    fpc * FPC_MULTIPLIER
}

pub fn get_pump_flow(cps: i32, pressure: &f32) -> f32 {
    (cps as f32) * get_pump_flow_per_click(pressure)
}

fn get_clicks_per_second_for_flow(flow: &f32, pressure: &f32) -> f32 {
    if flow == &0.0 {
        return 0.0;
    }
    let flow_per_click = get_pump_flow_per_click(pressure);
    let cps = flow / flow_per_click;
    cps.min(MAX_PUMP_CLICKS_PER_SECOND as f32)
}

fn set_pump_flow(
    target_flow: &f32,
    pressure_restriction: &f32,
    current_state: &EspressoStateSnapshot,
) {
    if pressure_restriction > &0.0 && current_state.pressure > pressure_restriction * &0.5 {
        set_pump_pressure(pressure_restriction, target_flow, current_state);
    } else {
        let pump_pct = get_clicks_per_second_for_flow(target_flow, &current_state.pressure)
            / MAX_PUMP_CLICKS_PER_SECOND as f32;
        set_pump_to_raw_value((pump_pct * PUMP_RANGE as f32) as u8);
    }
}

// Paceholder functions for pump control, watchdog, etc.
fn pump_set(val: u8) {
    // Set the pump to the given raw value
    match rbd_dimmer::set_power(0, val) {
        Err(err) => println!("failed {:}", err),
        _ => println!("Worked"),
    };
}

// Placeholder for TIM9, assuming a constant value or variable
const TIM9: u32 = 9;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_get_pump_flow_per_click_at_zero_bar() {
        let fpc = get_pump_flow_per_click(&0.0);
        // At 0 bar, should be close to base flow (0.27 * 1.2)
        assert!(fpc > 0.3 && fpc < 0.35, "FPC at 0 bar: {}", fpc);
    }

    #[test]
    fn test_get_pump_flow_per_click_at_9_bar() {
        let fpc = get_pump_flow_per_click(&9.0);
        // At 9 bar (espresso), flow should be reduced due to pressure
        // Should be less than at 0 bar
        let fpc_zero = get_pump_flow_per_click(&0.0);
        assert!(fpc < fpc_zero, "FPC at 9 bar ({}) should be < FPC at 0 bar ({})", fpc, fpc_zero);
    }

    #[test]
    fn test_get_pump_flow_per_click_decreases_with_pressure() {
        let fpc_0 = get_pump_flow_per_click(&0.0);
        let fpc_3 = get_pump_flow_per_click(&3.0);
        let fpc_6 = get_pump_flow_per_click(&6.0);
        let fpc_9 = get_pump_flow_per_click(&9.0);

        // Flow should monotonically decrease with pressure
        assert!(fpc_0 > fpc_3, "FPC decreases from 0→3 bar");
        assert!(fpc_3 > fpc_6, "FPC decreases from 3→6 bar");
        assert!(fpc_6 > fpc_9, "FPC decreases from 6→9 bar");
    }

    #[test]
    fn test_get_pump_flow() {
        let flow_10cps_0bar = get_pump_flow(10, &0.0);
        let flow_10cps_9bar = get_pump_flow(10, &9.0);

        // Same CPS at different pressures should yield different flows
        assert!(flow_10cps_0bar > flow_10cps_9bar, "Flow decreases with pressure");
        assert!(flow_10cps_0bar > 0.0, "Flow at 0 bar should be positive");
        assert!(flow_10cps_9bar > 0.0, "Flow at 9 bar should be positive");
    }

    #[test]
    fn test_get_clicks_per_second_for_flow() {
        let cps_1ml_0bar = get_clicks_per_second_for_flow(&1.0, &0.0);
        let cps_1ml_9bar = get_clicks_per_second_for_flow(&1.0, &9.0);

        // To get same flow at higher pressure, need more CPS
        assert!(cps_1ml_9bar > cps_1ml_0bar, "CPS increases with pressure for same flow");
    }

    #[test]
    fn test_get_clicks_per_second_respects_max() {
        // Request very high flow
        let cps_high = get_clicks_per_second_for_flow(&100.0, &0.0);
        assert!(cps_high <= MAX_PUMP_CLICKS_PER_SECOND as f32, "CPS capped at max");
    }

    #[test]
    fn test_get_pump_pct_zero_pressure() {
        // Create minimal test snapshot
        let snapshot = EspressoStateSnapshot {
            pressure: 0.0,
            boiler_temp: 90.0,
            estimated_espresso_flow: 0.0,
            time: std::time::SystemTime::now(),
            elapsed_time_from_last_read: std::time::Duration::from_millis(100),
            estimated_weight: 0.0,
            measured_flow: crate::sensors::flow::Flow { enter: 0.0, exit: 0.0 },
            espresso_flow: 0.0,
            pressure_change_speed: 0.0,
            pump_flow: 0.0,
        };

        let pct = get_pump_pct(&0.0, &0.0, &snapshot);
        assert_eq!(pct, 0.0, "Zero target pressure → zero pump");
    }

    #[test]
    fn test_get_pump_pct_pressure_building() {
        // Simulate pressure ramp-up phase
        let snapshot = EspressoStateSnapshot {
            pressure: 4.0,  // Current pressure
            boiler_temp: 90.0,
            estimated_espresso_flow: 0.0,
            time: std::time::SystemTime::now(),
            elapsed_time_from_last_read: std::time::Duration::from_millis(100),
            estimated_weight: 0.0,
            measured_flow: crate::sensors::flow::Flow { enter: 0.0, exit: 0.0 },
            espresso_flow: 0.0,
            pressure_change_speed: 0.5,  // Rising
            pump_flow: 0.0,
        };

        let target = 9.0;  // Target 9 bar
        let flow_restriction = 2.0;
        let pct = get_pump_pct(&target, &flow_restriction, &snapshot);

        // Should be positive (ramping up pressure)
        assert!(pct > 0.0, "Pump should be on when building pressure");
        // Should be reasonable (not maxed out)
        assert!(pct <= 1.0, "Pump percentage within range");
    }

    #[test]
    fn test_get_pump_pct_pressure_stable() {
        // Simulate at-pressure phase
        let snapshot = EspressoStateSnapshot {
            pressure: 9.0,    // At target
            boiler_temp: 90.0,
            estimated_espresso_flow: 0.0,
            time: std::time::SystemTime::now(),
            elapsed_time_from_last_read: std::time::Duration::from_millis(100),
            estimated_weight: 0.0,
            measured_flow: crate::sensors::flow::Flow { enter: 0.0, exit: 0.0 },
            espresso_flow: 0.0,
            pressure_change_speed: 0.0,  // Stable
            pump_flow: 1.5,
        };

        let target = 9.0;
        let flow_restriction = 2.0;
        let pct = get_pump_pct(&target, &flow_restriction, &snapshot);

        // At target with stable pressure, should maintain some flow
        assert!(pct >= 0.0, "Pump percentage non-negative");
        assert!(pct <= 1.0, "Pump percentage within range");
    }

    #[test]
    fn test_get_pump_pct_pressure_falling() {
        // Simulate pressure decline (need to increase pump)
        let snapshot = EspressoStateSnapshot {
            pressure: 8.0,    // Dropping below target
            boiler_temp: 90.0,
            estimated_espresso_flow: 0.0,
            time: std::time::SystemTime::now(),
            elapsed_time_from_last_read: std::time::Duration::from_millis(100),
            estimated_weight: 0.0,
            measured_flow: crate::sensors::flow::Flow { enter: 0.0, exit: 0.0 },
            espresso_flow: 0.0,
            pressure_change_speed: -0.3,  // Falling
            pump_flow: 1.5,
        };

        let target = 9.0;
        let flow_restriction = 2.0;
        let pct = get_pump_pct(&target, &flow_restriction, &snapshot);

        // Should be positive to recover pressure
        assert!(pct > 0.0, "Pump should be on to recover pressure");
    }

    #[test]
    fn test_set_pump_off() {
        // Just verify it doesn't panic
        set_pump_off();
    }
}
