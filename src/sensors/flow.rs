use anyhow::Result;
use crate::board::board::Board;

pub use annita_core::snapshot::Flow;

/// Read the flow sensors (water into the group / espresso out of it), ml/s.
///
/// PLACEHOLDER: the flow sensors aren't wired yet, so this reports no flow.
/// It used to return fixed fake values, which made the controller's cup-weight
/// estimate climb ~2 g/s whatever was in the cup, so weight-based profile
/// stops would have ended shots early. With zeros, weight stops simply never
/// fire; time and pressure stops still work.
/// TODO: read the real sensors (and convert with
/// `annita_core::conversions::flow_adc_to_flow` or their datasheet formula).
pub fn read_flow(_board: &mut Board) -> Result<Flow> {
    Ok(Flow { enter: 0.0, exit: 0.0 })
}
