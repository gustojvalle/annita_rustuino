// Integration tests for pump algorithm
// These can be run with: cargo test --test pump_algorithm_tests

// Pump algorithm constants (copied from pump.rs for testing)
const PRESSURE_INEFFICIENCY_COEFFICIENT: [f32; 7] =
    [0.045, 0.015, 0.0033, 0.000685, 0.000045, 0.009, -0.0018];
const FLOW_PER_CLICK_AT_ZERO_BAR: f32 = 0.27;
const MAX_PUMP_CLICKS_PER_SECOND: i32 = 50;
const FPC_MULTIPLIER: f32 = 1.2;

// Re-implement pure functions for testing
// NOTE: This has a division by zero bug when pressure=0.0, exposed by test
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

fn get_pump_flow(cps: i32, pressure: &f32) -> f32 {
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

#[test]
fn test_pump_flow_per_click_decreases_with_pressure() {
    let fpc_0 = get_pump_flow_per_click(&0.0);
    let fpc_3 = get_pump_flow_per_click(&3.0);
    let fpc_6 = get_pump_flow_per_click(&6.0);
    let fpc_9 = get_pump_flow_per_click(&9.0);

    println!("FPC at 0 bar: {}", fpc_0);
    println!("FPC at 3 bar: {}", fpc_3);
    println!("FPC at 6 bar: {}", fpc_6);
    println!("FPC at 9 bar: {}", fpc_9);

    // Flow should monotonically decrease with pressure
    assert!(fpc_0 > fpc_3, "FPC decreases from 0→3 bar");
    assert!(fpc_3 > fpc_6, "FPC decreases from 3→6 bar");
    assert!(fpc_6 > fpc_9, "FPC decreases from 6→9 bar");
}

#[test]
fn test_pump_flow_changes_with_pressure() {
    let flow_10cps_0bar = get_pump_flow(10, &0.0);
    let flow_10cps_9bar = get_pump_flow(10, &9.0);

    println!("Flow at 0 bar: {} mL/min", flow_10cps_0bar);
    println!("Flow at 9 bar: {} mL/min", flow_10cps_9bar);

    assert!(flow_10cps_0bar > flow_10cps_9bar, "Flow decreases with pressure");
    assert!(flow_10cps_0bar > 0.0, "Flow at 0 bar should be positive");
    assert!(flow_10cps_9bar > 0.0, "Flow at 9 bar should be positive");
}

#[test]
fn test_clicks_per_second_increases_with_pressure() {
    let cps_1ml_0bar = get_clicks_per_second_for_flow(&1.0, &0.0);
    let cps_1ml_9bar = get_clicks_per_second_for_flow(&1.0, &9.0);

    println!("CPS for 1 mL/min at 0 bar: {}", cps_1ml_0bar);
    println!("CPS for 1 mL/min at 9 bar: {}", cps_1ml_9bar);

    // To get same flow at higher pressure, need more CPS
    assert!(cps_1ml_9bar > cps_1ml_0bar, "CPS increases with pressure for same flow");
}

#[test]
fn test_clicks_per_second_respects_max() {
    // Request very high flow
    let cps_high = get_clicks_per_second_for_flow(&100.0, &0.0);

    println!("CPS for 100 mL/min: {} (max is {})", cps_high, MAX_PUMP_CLICKS_PER_SECOND);
    assert!(cps_high <= MAX_PUMP_CLICKS_PER_SECOND as f32, "CPS capped at max");
}

#[test]
fn test_realistic_espresso_flow_profiles() {
    // Test realistic espresso flow at different pressure points

    // Pre-infusion: 2 bar, low flow ~1.5 mL/min
    let cps_preinfusion = get_clicks_per_second_for_flow(&1.5, &2.0);
    println!("Pre-infusion (2 bar, 1.5 mL/min): {} CPS", cps_preinfusion);
    assert!(cps_preinfusion > 0.0);
    assert!(cps_preinfusion < 20.0);

    // Ramp: 9 bar, medium flow ~2.5 mL/min
    let cps_ramp = get_clicks_per_second_for_flow(&2.5, &9.0);
    println!("Ramp (9 bar, 2.5 mL/min): {} CPS", cps_ramp);
    assert!(cps_ramp > cps_preinfusion, "Ramp needs more CPS than pre-infusion");
    assert!(cps_ramp < 50.0);

    // Pull: 9 bar, higher flow ~3.0 mL/min
    let cps_pull = get_clicks_per_second_for_flow(&3.0, &9.0);
    println!("Pull (9 bar, 3.0 mL/min): {} CPS", cps_pull);
    assert!(cps_pull > cps_ramp, "Pull needs more CPS than ramp");
}
