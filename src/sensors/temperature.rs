use anyhow::{anyhow, Result};
use crate::board::board::Board;

/// Convert ADC value to temperature in Celsius
///
/// PLACEHOLDER: Linear approximation for testing
/// TODO: Replace with actual sensor datasheet calibration once available
///
/// Assumptions (valid for testing, not production):
/// - ADC 0 → ~20°C (cold)
/// - ADC 2048 → ~95°C (brewing)
/// - ADC 4095 → ~120°C (hot)
fn convert_volt_to_temperature(adc_value: u16) -> f32 {
    let max_adc = 4095.0;
    let min_temp = 20.0;    // 20°C at ADC=0
    let max_temp = 120.0;   // 120°C at ADC=4095

    let normalized = (adc_value as f32) / max_adc;
    min_temp + normalized * (max_temp - min_temp)
}

/// Read temperature from Max6675 sensor
pub fn read_temperature(board: &mut Board) -> Result<f32> {
    let temp = board.max6675.read_celsius()
        .map_err(|e| anyhow!("Max6675 read failed: {:?}", e))?;

    let temp_celsius: f32 = temp.into();

    log::debug!("Temperature sensor (Max6675): {}°C", temp_celsius);

    Ok(temp_celsius)
}

/// Get boiler temperature (sensor probe 1)
pub fn read_boiler_temperature(board: &mut Board) -> Result<f32> {
    read_temperature(board)
}

/// Get group head temperature (sensor probe 2)
/// PLACEHOLDER: Same as boiler for now
/// TODO: Read second temperature sensor (GPIO21) once available
pub fn read_group_temperature(board: &mut Board) -> Result<f32> {
    read_temperature(board)
}
