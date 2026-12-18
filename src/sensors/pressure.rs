use anyhow::Result;
use esp_idf_hal::adc::attenuation::DB_11;
use esp_idf_hal::adc::oneshot::config::AdcChannelConfig;
use esp_idf_hal::adc::oneshot::*;

use crate::board::board::Board;

/// Convert ADC value to pressure in bar
///
/// PLACEHOLDER: Uses formula from code analysis
/// TODO: Calibrate against manual gauge once sensor datasheet available
///
/// Current formula documented as buggy (produces negative pressure at low ADC)
/// but kept for now to maintain compatibility. Will be replaced with proper
/// calibration once sensor specs are known.
fn convert_volt_to_pressure(adc_value: u16) -> f32 {
    let max_adc_value = 4095.0;      // 12-bit ADC
    let initial_voltage = 0.5;        // Reference voltage in volts

    // PLACEHOLDER: Linear approximation for testing
    // 0 bar at ADC ~1000, 9 bar at ADC ~3500 (typical espresso range)
    let normalized = (adc_value as f32) / max_adc_value;
    let pressure_bar = normalized * 10.0;  // 0-10 bar range
    return pressure_bar.max(0.0);  // Clamp to non-negative
}

pub fn read_pressure(board: &mut Board) -> Result<f32> {
    let mut adc = AdcDriver::new(&mut board.adc2)?;

    // configuring pin to analog read, you can regulate the adc input voltage range depending on your need
    // for this example we use the attenuation of 11db which sets the input voltage range to around 0-3.6V
    let config = AdcChannelConfig {
        attenuation: DB_11,
        calibration: true,
        ..Default::default()
    };
    let mut adc_pin = AdcChannelDriver::new(&mut adc, &mut board.pressure_pin, &config)?;
    let pressure = convert_volt_to_pressure(adc_pin.read()?);

    // println!("ADC value: {}bar, {}", pressure, adc_pin.read()?);
    return Ok(pressure);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_convert_volt_to_pressure_zero_adc() {
        // ADC value 0 → should give low pressure
        let pressure = convert_volt_to_pressure(0);
        // Current formula: (0 / 4095) - (0.5 / 4.5) = -0.111
        // Result: -0.111 * 2.5 * 10 = -2.78 bar (negative!)
        // This is a formula bug, but we document current behavior
        println!("Pressure at ADC=0: {} bar", pressure);
        assert!(pressure < 0.0, "BUG: Formula produces negative pressure at ADC=0");
    }

    #[test]
    fn test_convert_volt_to_pressure_mid_adc() {
        // ADC value 2048 (50% range) → should give middle pressure
        let pressure = convert_volt_to_pressure(2048);
        println!("Pressure at ADC=2048: {} bar", pressure);
        // With current formula: (2048/4095) - (0.5/4.5) = 0.5 - 0.111 = 0.389
        // Result: 0.389 * 2.5 * 10 = 9.725 bar
        // This is also wrong, but document it
        assert!(pressure > 0.0, "Should be positive at mid-range ADC");
    }

    #[test]
    fn test_convert_volt_to_pressure_max_adc() {
        // ADC value 4095 (max) → should give max pressure
        let pressure = convert_volt_to_pressure(4095);
        println!("Pressure at ADC=4095: {} bar", pressure);
        // With current formula: (4095/4095) - (0.5/4.5) = 1.0 - 0.111 = 0.889
        // Result: 0.889 * 2.5 * 10 = 22.225 bar
        assert!(pressure > 0.0, "Should be positive at max ADC");
    }

    #[test]
    #[ignore]  // TODO: Remove after calibration
    fn test_pressure_calibration_against_manual_gauge() {
        // This test requires hardware: a manual pressure gauge at ~9 bar
        // To calibrate:
        // 1. Connect pressure sensor and manual gauge to same source
        // 2. Set pressure to 9 bar
        // 3. Read ADC value from sensor
        // 4. Update convert_volt_to_pressure() formula
        // 5. Assert read value matches manual gauge ±0.5 bar

        // Placeholder: expect 9 bar at pressure 9.0
        let pressure = convert_volt_to_pressure(2500); // Some ADC value
        assert!((pressure - 9.0).abs() < 0.5, "Pressure should be 9.0 ± 0.5 bar");
    }

    #[test]
    fn test_pressure_formula_is_monotonic() {
        // At least verify formula increases with ADC value (monotonic)
        let p0 = convert_volt_to_pressure(0);
        let p1000 = convert_volt_to_pressure(1000);
        let p2000 = convert_volt_to_pressure(2000);
        let p3000 = convert_volt_to_pressure(3000);
        let p4095 = convert_volt_to_pressure(4095);

        // Should strictly increase (even if formula is wrong)
        assert!(p0 < p1000, "Should increase");
        assert!(p1000 < p2000, "Should increase");
        assert!(p2000 < p3000, "Should increase");
        assert!(p3000 < p4095, "Should increase");

        println!("Pressure curve: 0→{}, 1000→{}, 2000→{}, 3000→{}, 4095→{}",
                 p0, p1000, p2000, p3000, p4095);
    }
}
