use anyhow::Result;
use esp_idf_hal::adc::attenuation::DB_11;
use esp_idf_hal::adc::oneshot::config::AdcChannelConfig;
use esp_idf_hal::adc::oneshot::*;

use crate::board::board::Board;

/// Sensor output (mV, after any voltage divider) at 0 bar.
/// TODO: calibrate against a manual gauge / sensor datasheet.
const SENSOR_ZERO_MV: f32 = 0.0;
/// Sensor output (mV, after any voltage divider) at `SENSOR_FULL_SCALE_BAR`.
/// 3100 mV is roughly the top of the ESP32 ADC range at 11 dB attenuation.
const SENSOR_FULL_SCALE_MV: f32 = 3100.0;
const SENSOR_FULL_SCALE_BAR: f32 = 10.0;

/// Convert the calibrated ADC reading (millivolts) to pressure in bar.
///
/// With `calibration: true` the esp-idf-hal oneshot driver returns millivolts,
/// not a raw 0..4095 count, so the conversion has to be done in volts.
/// PLACEHOLDER mapping (linear 0..3.1 V -> 0..10 bar) until calibrated.
fn convert_mv_to_pressure(millivolts: u16) -> f32 {
    let span = SENSOR_FULL_SCALE_MV - SENSOR_ZERO_MV;
    let pressure_bar = (millivolts as f32 - SENSOR_ZERO_MV) / span * SENSOR_FULL_SCALE_BAR;
    pressure_bar.max(0.0)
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
    let pressure = convert_mv_to_pressure(adc_pin.read()?);

    // println!("ADC value: {}bar, {}", pressure, adc_pin.read()?);
    return Ok(pressure);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn zero_millivolts_is_zero_bar() {
        assert_eq!(convert_mv_to_pressure(0), 0.0);
    }

    #[test]
    fn full_scale_is_full_scale_bar() {
        assert!((convert_mv_to_pressure(3100) - SENSOR_FULL_SCALE_BAR).abs() < 0.01);
    }

    #[test]
    fn espresso_pressure_is_reachable() {
        // The old formula treated millivolts as raw counts and topped out at ~7.6 bar.
        assert!(convert_mv_to_pressure(2790) >= 9.0);
    }

    #[test]
    fn is_monotonic() {
        let readings = [0u16, 500, 1000, 2000, 3000];
        for w in readings.windows(2) {
            assert!(convert_mv_to_pressure(w[0]) < convert_mv_to_pressure(w[1]));
        }
    }
}
