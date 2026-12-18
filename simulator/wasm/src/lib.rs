//! The simulator in the browser: the same `World` (simulated machine plus the
//! firmware's controller) as the desktop binary, stepped from JavaScript.

use annita_sim::ble::lookup;
use annita_sim::logs;
use annita_sim::world::{Control, World, STEP};
use wasm_bindgen::prelude::*;

/// Longest stretch simulated in one call. A background tab stops calling;
/// on return the simulation resumes instead of fast-forwarding.
const MAX_ADVANCE_MS: f64 = 250.0;

#[wasm_bindgen]
pub struct Sim {
    world: World,
    /// Real time not yet simulated (less than one step), ms.
    carry_ms: f64,
}

#[wasm_bindgen]
impl Sim {
    #[wasm_bindgen(constructor)]
    pub fn new() -> Sim {
        logs::init(false);
        log::info!("Simulator running in your browser (WebAssembly)");
        Sim { world: World::new(), carry_ms: 0.0 }
    }

    /// Simulate `elapsed_ms` of real time, in 10 ms physics steps.
    pub fn advance(&mut self, elapsed_ms: f64) {
        let step_ms = STEP.as_secs_f64() * 1000.0;
        self.carry_ms += elapsed_ms.clamp(0.0, MAX_ADVANCE_MS);
        while self.carry_ms >= step_ms {
            self.world.step();
            self.carry_ms -= step_ms;
        }
    }

    /// Everything the simulator page draws, as JSON (same as GET /api/state).
    pub fn state(&self) -> String {
        self.world.state_json().to_string()
    }

    /// Apply page controls given as JSON (same as POST /api/control).
    pub fn control(&mut self, json: &str) -> Result<(), JsError> {
        let control: Control = serde_json::from_str(json).map_err(|e| JsError::new(&e.to_string()))?;
        self.world.apply(control).map_err(|e| JsError::new(&e))
    }

    /// Write to an emulated BLE characteristic, as the app does
    /// (e.g. "shot_control" with {"command":"start"}).
    pub fn ble_write(&mut self, characteristic: &str, value: &[u8]) -> Result<(), JsError> {
        let info = lookup(characteristic).ok_or_else(|| JsError::new("unknown characteristic"))?;
        self.world.ble_write(info, value);
        Ok(())
    }

    /// Current value of an emulated BLE characteristic, as text.
    pub fn ble_read(&self, characteristic: &str) -> Result<String, JsError> {
        let info = lookup(characteristic).ok_or_else(|| JsError::new("unknown characteristic"))?;
        Ok(String::from_utf8_lossy(&self.world.ble.read(info.name)).into_owned())
    }
}

impl Default for Sim {
    fn default() -> Self {
        Sim::new()
    }
}
