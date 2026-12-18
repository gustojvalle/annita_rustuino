use anyhow::Result;

use crate::snapshot::Flow;

/// Everything the control logic needs from the machine.
pub trait MachineIo {
    /// Group head pressure, bar.
    fn read_pressure(&mut self) -> Result<f32>;
    /// Boiler temperature, °C.
    fn read_boiler_temp(&mut self) -> Result<f32>;
    /// Flow sensors (water in / espresso out).
    fn read_flow(&mut self) -> Result<Flow>;
    /// Whether the brew switch is on.
    fn brew_switch(&mut self) -> bool;
    /// Pump power, 0..=`pump::PUMP_RANGE`.
    fn set_pump_power(&mut self, power: u8);
    /// Three-way valve: `true` routes water to the group head.
    fn set_valve(&mut self, open: bool);
    /// Pump clicks per second since the previous call (measured).
    fn pump_clicks_per_second(&mut self) -> i32;
}
