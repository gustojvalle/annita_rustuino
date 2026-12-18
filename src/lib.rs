// Firmware library: all modules live here; main.rs is the entry point.
// Control logic (pump curve, shot controller, snapshots) lives in the
// hardware-independent `annita-core` crate in ./core.

pub mod board_io;
pub mod storage;

pub mod sensors {
    pub mod flow;
    pub mod pressure;
    pub mod temperature;
}

pub mod board {
    pub mod board;
}

pub mod coffee_machine {
    pub mod config;
}

pub mod actuators {
    pub mod boiler;
    pub mod psm;
}
