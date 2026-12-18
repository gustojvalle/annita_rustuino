use anyhow::Result;
use crate::board::board::Board;

pub use annita_core::snapshot::Flow;
use annita_core::conversions::flow_adc_to_flow as convert_adc_to_flow;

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
