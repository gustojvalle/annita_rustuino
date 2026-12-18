//! Pump model and pressure/flow control.
//!
//! Constants and curve from Gaggiuino, assuming a similar vibratory pump:
//! https://github.com/Zer0-bit/gaggiuino/blob/release/stm32-blackpill/src/peripherals/pump.cpp

use crate::snapshot::EspressoStateSnapshot;

pub const PRESSURE_INEFFICIENCY_COEFFICIENT: [f32; 7] =
    [0.045, 0.015, 0.0033, 0.000685, 0.000045, 0.009, -0.0018];

pub static FLOW_PER_CLICK_AT_ZERO_BAR: f32 = 0.27;
pub static MAX_PUMP_CLICKS_PER_SECOND: i32 = 50;
pub static FPC_MULTIPLIER: f32 = 1.2;
pub const PUMP_RANGE: u8 = 100;

pub fn get_pump_pct(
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

/// Pump power (0..=PUMP_RANGE) to hold `target_pressure`, with flow capped at
/// `flow_restriction` (Gaggiuino `setPumpPressure`).
pub fn pressure_control_power(
    target_pressure: &f32,
    flow_restriction: &f32,
    current_state: &EspressoStateSnapshot,
) -> u8 {
    let pump_pct = get_pump_pct(target_pressure, flow_restriction, current_state);
    (pump_pct * PUMP_RANGE as f32) as u8
}

pub fn get_pump_flow_per_click(pressure: &f32) -> f32 {
    if pressure == &0.0 {
        return FLOW_PER_CLICK_AT_ZERO_BAR * FPC_MULTIPLIER;
    }
    // Gaggiuino writes the first term as (c5 / p + c6) * (-p * p). That is
    // -(c5 * p + c6 * p * p) for any p != 0, written here without the
    // division: for a tiny p (e.g. pressure decaying towards 0) c5 / p
    // overflows to infinity, and infinity * -0.0 is NaN, which then spreads
    // into pump flow and the controller. Same values, no NaN.
    let fpc = -(PRESSURE_INEFFICIENCY_COEFFICIENT[5] * pressure
        + PRESSURE_INEFFICIENCY_COEFFICIENT[6] * pressure * pressure)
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

pub fn get_clicks_per_second_for_flow(flow: &f32, pressure: &f32) -> f32 {
    if flow == &0.0 {
        return 0.0;
    }
    let flow_per_click = get_pump_flow_per_click(pressure);
    let cps = flow / flow_per_click;
    cps.min(MAX_PUMP_CLICKS_PER_SECOND as f32)
}

/// Pump power to hold `target_flow`, switching to pressure control near
/// `pressure_restriction` (Gaggiuino `setPumpFlow`).
pub fn flow_control_power(
    target_flow: &f32,
    pressure_restriction: &f32,
    current_state: &EspressoStateSnapshot,
) -> u8 {
    if pressure_restriction > &0.0 && current_state.pressure > pressure_restriction * &0.5 {
        pressure_control_power(pressure_restriction, target_flow, current_state)
    } else {
        let pump_pct = get_clicks_per_second_for_flow(target_flow, &current_state.pressure)
            / MAX_PUMP_CLICKS_PER_SECOND as f32;
        (pump_pct * PUMP_RANGE as f32) as u8
    }
}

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

    /// The original Gaggiuino expression, to check the rewrite against.
    fn gaggiuino_fpc(p: f32) -> f32 {
        let c = PRESSURE_INEFFICIENCY_COEFFICIENT;
        ((c[5] / p + c[6]) * (-p * p) + (FLOW_PER_CLICK_AT_ZERO_BAR - c[0])
            - (c[1] + (c[2] - (c[3] - c[4] * p) * p) * p) * p)
            * FPC_MULTIPLIER
    }

    #[test]
    fn flow_per_click_matches_gaggiuino_formula() {
        for i in 1..=150 {
            let p = i as f32 * 0.1;
            let ours = get_pump_flow_per_click(&p);
            let theirs = gaggiuino_fpc(p);
            assert!((ours - theirs).abs() <= 1e-5 * theirs.abs().max(1.0), "p={p}: {ours} vs {theirs}");
        }
    }

    #[test]
    fn flow_per_click_is_finite_near_zero_pressure() {
        for p in [f32::from_bits(1), f32::MIN_POSITIVE, 1e-30, 1e-10, -1e-30] {
            let fpc = get_pump_flow_per_click(&p);
            assert!(fpc.is_finite(), "p={p:e} gave {fpc}");
            assert!((fpc - get_pump_flow_per_click(&1e-6)).abs() < 1e-3);
        }
        assert!(gaggiuino_fpc(f32::from_bits(1)).is_nan(), "the original form does produce NaN here");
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
            measured_flow: crate::snapshot::Flow { enter: 0.0, exit: 0.0 },
            espresso_flow: 0.0,
            pressure_change_speed: 0.0,
            pump_flow: 0.0,
            shot_state: Default::default(),
            shot_time_s: None,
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
            measured_flow: crate::snapshot::Flow { enter: 0.0, exit: 0.0 },
            espresso_flow: 0.0,
            pressure_change_speed: 0.5,  // Rising
            pump_flow: 0.0,
            shot_state: Default::default(),
            shot_time_s: None,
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
            measured_flow: crate::snapshot::Flow { enter: 0.0, exit: 0.0 },
            espresso_flow: 0.0,
            pressure_change_speed: 0.0,  // Stable
            pump_flow: 1.5,
            shot_state: Default::default(),
            shot_time_s: None,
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
            measured_flow: crate::snapshot::Flow { enter: 0.0, exit: 0.0 },
            espresso_flow: 0.0,
            pressure_change_speed: -0.3,  // Falling
            pump_flow: 1.5,
            shot_state: Default::default(),
            shot_time_s: None,
        };

        let target = 9.0;
        let flow_restriction = 2.0;
        let pct = get_pump_pct(&target, &flow_restriction, &snapshot);

        // Should be positive to recover pressure
        assert!(pct > 0.0, "Pump should be on to recover pressure");
    }

}
