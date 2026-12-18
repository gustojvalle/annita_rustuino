use anyhow::Result;
use serde::Serialize;
use crate::board::board::Board;

#[derive(Debug, Clone, Serialize)]
pub struct Flow {
    pub enter: f32,  // mL/min
    pub exit: f32,   // mL/min
}

/// Convert ADC value to flow rate in mL/min
///
/// PLACEHOLDER: Linear approximation for testing
/// TODO: Replace with actual flow sensor datasheet conversion once available
///
/// Assumptions (valid for testing):
/// - ADC 0 → 0 mL/min
/// - ADC 4095 → 5 mL/min (typical espresso pump flow)
fn convert_adc_to_flow(adc_value: u16) -> f32 {
    let max_adc = 4095.0;
    let max_flow = 5.0;  // mL/min

    (adc_value as f32 / max_adc) * max_flow
}

/// Read flow from enter and exit sensors
///
/// PLACEHOLDER: Returns mock values pending actual sensor GPIO pins
/// TODO: Wire up actual flow sensors:
/// - Enter sensor: TBD (GPIO TBD) - measures water entering group head
/// - Exit sensor: TBD (GPIO TBD) - measures espresso exiting group head
pub fn read_flow(_board: &mut Board) -> Result<Flow> {
    // PLACEHOLDER: Simulate espresso shot flow
    // - Water entering: ~2.5 mL/min
    // - Espresso exiting: ~2.0 mL/min (some retained)
    // Net flow: ~0.5 mL/min in group head
    // TODO: Replace with actual ADC/GPIO reads once sensor pins are identified
    let mock_enter_adc = 2048_u16;  // ~2.5 mL/min
    let mock_exit_adc = 1600_u16;   // ~2.0 mL/min

    let enter = convert_adc_to_flow(mock_enter_adc);
    let exit = convert_adc_to_flow(mock_exit_adc);

    log::debug!("Flow sensors (placeholder): enter={}mL/min, exit={}mL/min",
                enter, exit);

    Ok(Flow { enter, exit })
}

/// Calculate net espresso flow through group head
///
/// Net flow = water in - espresso out
/// Positive = water accumulating (pressure building)
/// Negative = more espresso coming out than water in (shouldn't happen)
pub fn calculate_espresso_flow(board: &mut Board) -> Result<f32> {
    let current_flow = read_flow(board)?;
    let net_flow = current_flow.enter - current_flow.exit;

    log::debug!("Net espresso flow: {}mL/min", net_flow);

    Ok(net_flow)
}
