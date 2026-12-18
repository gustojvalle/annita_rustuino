//! The real machine, as seen by the control logic in `annita-core`.

use annita_core::{io::MachineIo, snapshot::Flow};
use anyhow::Result;

use crate::{
    actuators::psm,
    board::board::Board,
    sensors::{flow, pressure, temperature},
};

pub struct BoardIo<'b, 'a>(pub &'b mut Board<'a>);

impl MachineIo for BoardIo<'_, '_> {
    fn read_pressure(&mut self) -> Result<f32> {
        pressure::read_pressure(self.0)
    }
    fn read_boiler_temp(&mut self) -> Result<f32> {
        temperature::read_boiler_temperature(self.0)
    }
    fn read_flow(&mut self) -> Result<Flow> {
        flow::read_flow(self.0)
    }
    fn brew_switch(&mut self) -> bool {
        self.0.get_button_state()
    }
    fn set_pump_power(&mut self, power: u8) {
        psm::set(power as u32);
    }
    fn set_valve(&mut self, open: bool) {
        if open {
            self.0.set_three_way_valve_on();
        } else {
            self.0.set_three_way_valve_off();
        }
    }
    fn pump_clicks_per_second(&mut self) -> i32 {
        psm::calculate_cps()
    }
}
