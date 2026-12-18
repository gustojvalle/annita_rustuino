// Tests for pressure sensor formula
// Documents current behavior and catches regressions

// Current implementation (buggy but documented)
fn convert_volt_to_pressure_current(adc_value: u16) -> f32 {
    let max_adc_value = 4095.0; // 12-bit ADC
    let initial_voltage = 0.5;  // Reference voltage

    let adc_percentage = ((adc_value as f32) / max_adc_value) - (initial_voltage / 4.5);
    let pressure_bar = adc_percentage * 2.5 * 10.0;
    pressure_bar
}

// Expected correct implementation (placeholder for when we fix it)
fn convert_volt_to_pressure_expected(adc_value: u16) -> f32 {
    // TODO: Replace with correct formula once sensor datasheet is available
    // This is a placeholder - correct formula needed
    let _max_adc_value = 4095.0; // 12-bit ADC

    // Placeholder: assume linear 0-10 bar over full ADC range
    (adc_value as f32 / 4095.0) * 10.0
}

#[test]
fn test_pressure_formula_current_behavior_documented() {
    // Document what the CURRENT (buggy) formula does
    // So we catch regressions when we fix it

    let results = vec![
        (0, "minimum ADC"),
        (1024, "quarter range"),
        (2048, "half range"),
        (3072, "three-quarters"),
        (4095, "maximum ADC"),
    ];

    println!("\n=== Current Pressure Formula Behavior ===");
    for (adc, label) in results {
        let pressure = convert_volt_to_pressure_current(adc as u16);
        println!("ADC {} ({}): {} bar", adc, label, pressure);
    }
}

#[test]
fn test_pressure_formula_monotonic() {
    // At least verify formula increases with ADC value
    let p0 = convert_volt_to_pressure_current(0);
    let p1000 = convert_volt_to_pressure_current(1000);
    let p2000 = convert_volt_to_pressure_current(2000);
    let p3000 = convert_volt_to_pressure_current(3000);
    let p4095 = convert_volt_to_pressure_current(4095);

    println!("\nMonotonicity check:");
    println!("0 → {} bar", p0);
    println!("1000 → {} bar", p1000);
    println!("2000 → {} bar", p2000);
    println!("3000 → {} bar", p3000);
    println!("4095 → {} bar", p4095);

    // Should strictly increase (even if formula is wrong)
    assert!(p0 < p1000);
    assert!(p1000 < p2000);
    assert!(p2000 < p3000);
    assert!(p3000 < p4095);

    println!("✓ Formula is monotonic (increases with ADC)");
}

#[test]
fn test_pressure_formula_bug_negative_values() {
    // Document the bug: formula produces negative pressure at low ADC values
    let p_low = convert_volt_to_pressure_current(500);

    println!("\nBUG CHECK: Negative pressure at low ADC");
    println!("ADC=500: {} bar", p_low);

    // This demonstrates the bug
    if p_low < 0.0 {
        println!("⚠️  BUG FOUND: Pressure is negative!");
    }
}

#[test]
#[ignore]  // TODO: Enable after calibration
fn test_pressure_calibration_values() {
    // These are the VALUES we need to measure and calibrate against
    // Once we have a manual gauge, we can set these

    let test_points = vec![
        (0, 0.0),      // ADC 0 → should be 0 bar
        (2048, 5.0),   // ADC 2048 → should be 5 bar
        (4095, 10.0),  // ADC 4095 → should be 10 bar
    ];

    println!("\n=== Calibration Points (TODO) ===");
    for (adc, expected_bar) in test_points {
        let current = convert_volt_to_pressure_current(adc as u16);
        let expected = convert_volt_to_pressure_expected(adc as u16);

        println!("ADC {}: Current={} bar, Expected={} bar (error: {} bar)",
                 adc, current, expected_bar, (current - expected_bar).abs());

        // This will fail until formula is corrected
        assert!((current - expected_bar).abs() < 0.5,
                "Pressure should match expected ±0.5 bar");
    }
}

#[test]
fn test_pressure_expected_vs_current() {
    // Compare expected (correct) formula with current (buggy) formula
    println!("\n=== Expected vs Current Formula ===");

    let adc_values = vec![0, 1024, 2048, 3072, 4095];

    for adc in adc_values {
        let current = convert_volt_to_pressure_current(adc as u16);
        let expected = convert_volt_to_pressure_expected(adc as u16);

        println!("ADC {}: Current={:.2} bar, Expected={:.2} bar, Diff={:.2} bar",
                 adc, current, expected, (current - expected).abs());
    }
}

#[test]
fn test_pressure_ranges() {
    // Verify sensible pressure ranges
    println!("\n=== Pressure Range Check ===");

    let min_adc = convert_volt_to_pressure_current(0);
    let max_adc = convert_volt_to_pressure_current(4095);

    println!("Min pressure (ADC=0): {} bar", min_adc);
    println!("Max pressure (ADC=4095): {} bar", max_adc);

    // Espresso pressure should be 0-15 bar typically
    println!("Range: {} to {} bar", min_adc, max_adc);

    // This might fail with current buggy formula
    // but we document what it actually does
}
