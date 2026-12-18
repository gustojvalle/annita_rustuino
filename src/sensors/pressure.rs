use anyhow::Result;
use esp_idf_hal::adc::attenuation::DB_11;
use esp_idf_hal::adc::oneshot::config::AdcChannelConfig;
use esp_idf_hal::adc::oneshot::*;

use crate::board::board::Board;

use annita_core::conversions::pressure_mv_to_bar;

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
    let pressure = pressure_mv_to_bar(adc_pin.read()?);

    // println!("ADC value: {}bar, {}", pressure, adc_pin.read()?);
    return Ok(pressure);
}
