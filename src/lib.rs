// Library version for testing
// This allows us to run tests on the modules without a full main.rs

use once_cell::sync::OnceCell;
use std::sync::{Arc, Mutex};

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

pub mod connectivity {
    pub mod bt;
}

pub mod functional {
    pub mod espresso;
    pub mod espresso_state;
}

pub mod actuators {
    pub mod boiler;
    pub mod psm;
    pub mod pump;
}

// Global state for library context (test-friendly stubs)
// In main.rs these are fully initialized, here they're available for pure function tests
pub static BOARD: OnceCell<Arc<Mutex<board::board::Board<'static>>>> = OnceCell::new();
pub static ESPRESSO_SYSTEM_STACK: OnceCell<
    Mutex<Vec<functional::espresso_state::EspressoStateSnapshot>>,
> = OnceCell::new();
