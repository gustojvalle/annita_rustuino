//! Raw sensor reading -> physical unit conversions.

/// Pressure sensor output (mV, after any voltage divider) at 0 bar.
/// TODO: calibrate against a manual gauge / sensor datasheet.
pub const PRESSURE_SENSOR_ZERO_MV: f32 = 0.0;
/// Pressure sensor output (mV, after any voltage divider) at full scale.
/// 3100 mV is roughly the top of the ESP32 ADC range at 11 dB attenuation.
pub const PRESSURE_SENSOR_FULL_SCALE_MV: f32 = 3100.0;
pub const PRESSURE_SENSOR_FULL_SCALE_BAR: f32 = 10.0;

/// Calibrated ADC reading (millivolts) to pressure in bar.
/// PLACEHOLDER mapping (linear 0..3.1 V -> 0..10 bar) until calibrated.
pub fn pressure_mv_to_bar(millivolts: u16) -> f32 {
    let span = PRESSURE_SENSOR_FULL_SCALE_MV - PRESSURE_SENSOR_ZERO_MV;
    let bar = (millivolts as f32 - PRESSURE_SENSOR_ZERO_MV) / span * PRESSURE_SENSOR_FULL_SCALE_BAR;
    bar.max(0.0)
}

/// Raw 12-bit ADC value to flow.
/// PLACEHOLDER: linear 0..4095 -> 0..5, until the flow sensors are known.
pub fn flow_adc_to_flow(adc_value: u16) -> f32 {
    (adc_value as f32 / 4095.0) * 5.0
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn zero_millivolts_is_zero_bar() {
        assert_eq!(pressure_mv_to_bar(0), 0.0);
    }

    #[test]
    fn full_scale_is_full_scale_bar() {
        assert!((pressure_mv_to_bar(3100) - PRESSURE_SENSOR_FULL_SCALE_BAR).abs() < 0.01);
    }

    #[test]
    fn espresso_pressure_is_reachable() {
        // Treating millivolts as raw counts topped out at ~7.6 bar.
        assert!(pressure_mv_to_bar(2790) >= 9.0);
    }

    #[test]
    fn pressure_is_monotonic() {
        let readings = [0u16, 500, 1000, 2000, 3000];
        for w in readings.windows(2) {
            assert!(pressure_mv_to_bar(w[0]) < pressure_mv_to_bar(w[1]));
        }
    }
}
