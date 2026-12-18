//! Desktop simulator: runs the firmware's control logic (annita-core) against
//! a simulated machine in real time, and serves a UI at http://localhost:8080.
//! It also emulates the firmware's BLE characteristics over HTTP (`/ble/...`)
//! so the app can run against it in dev mode.
//!
//! Usage: annita-sim [--lan]   (--lan also listens on the network, for a real tablet)

mod ble;
mod machine;
mod server;

use std::collections::VecDeque;
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::{Duration, Instant};

use annita_core::ble_protocol::{apply_profile_upload, apply_shot_command, ChunkAssembler, ProfileStatus};
use annita_core::profile::PhaseKind;
use annita_core::shot::{Controller, EspressoConfig, TICK_PERIOD};
use serde::Serialize;

use ble::BleEmulator;
use machine::SimMachine;

/// Physics step.
const STEP: Duration = Duration::from_millis(10);
/// Chart samples kept (one per tick: 120 s).
const MAX_CHART_POINTS: usize = 480;
const MAX_LOG_LINES: usize = 200;

#[derive(Debug, Clone, Serialize)]
pub struct ChartPoint {
    pub t: f32,
    pub pressure: f32,
    pub pump_flow: f32,
    pub puck_flow: f32,
    pub weight: f32,
    pub temp: f32,
    pub power: u8,
    /// Profile target while brewing (one of the two, by phase kind).
    pub target_pressure: Option<f32>,
    pub target_flow: Option<f32>,
}

pub struct World {
    pub machine: SimMachine,
    pub controller: Controller,
    /// Last snapshot the firmware published (what the app would receive).
    pub last_published: Option<serde_json::Value>,
    pub chart: VecDeque<ChartPoint>,
    pub started: Instant,
    /// Values behind the "Simple" one-phase profile the sliders edit.
    pub simple_target: f32,
    pub simple_restriction: f32,
    /// Emulated BLE characteristics (what the app sees in dev mode).
    pub ble: BleEmulator,
    pub profile_assembler: ChunkAssembler,
    /// Reassembled profile uploads, handled on the next tick like the firmware does.
    pub profile_inbox: VecDeque<Result<Vec<u8>, String>>,
    /// Start/stop writes from the app, handled on the next tick like the firmware does.
    pub command_inbox: VecDeque<Vec<u8>>,
}

impl World {
    /// Same as the firmware's main loop: apply uploads, notify the status.
    fn handle_profile_uploads(&mut self) {
        while let Some(upload) = self.profile_inbox.pop_front() {
            // The simulator keeps profiles in memory; "saving" always succeeds.
            let status = apply_profile_upload(&mut self.controller, upload, |_| Ok(()));
            self.ble.notify("shot_profile", status.to_json());
        }
    }

    /// Same as the firmware's main loop: apply start/stop, notify the result.
    fn handle_shot_commands(&mut self) {
        while let Some(bytes) = self.command_inbox.pop_front() {
            let status = apply_shot_command(&mut self.controller, &mut self.machine, &bytes);
            self.ble.notify("shot_control", status.to_json());
        }
    }
}

/// Value of `machine_configuration`, shaped like the firmware's
/// CoffeeMachineConfig (set once at boot, as on the ESP).
fn machine_configuration_json(machine: &SimMachine) -> String {
    serde_json::json!({
        "brew_temp_setpoint": 90,
        "is_steam": false,
        "mode": "ManualBrew",
        "machine_snapshot": {
            "boiler_temp": machine.physics.boiler_temp,
            "pump_state": 0.0,
            "valve_state": false,
            "brew_button": false,
            "steam_button": false,
            "steam_button_on_time": null,
        },
    })
    .to_string()
}

pub type Shared = Arc<Mutex<World>>;

/// Log lines from the control logic, shown in the UI.
pub static LOGS: Mutex<VecDeque<String>> = Mutex::new(VecDeque::new());

struct UiLogger {
    started: Instant,
}

impl log::Log for UiLogger {
    fn enabled(&self, metadata: &log::Metadata) -> bool {
        metadata.level() <= log::Level::Info
    }

    fn log(&self, record: &log::Record) {
        if !self.enabled(record.metadata()) {
            return;
        }
        let line = format!(
            "{:7.2}s {:5} {}",
            self.started.elapsed().as_secs_f32(),
            record.level(),
            record.args()
        );
        eprintln!("{line}");
        if let Ok(mut logs) = LOGS.lock() {
            logs.push_back(line);
            while logs.len() > MAX_LOG_LINES {
                logs.pop_front();
            }
        }
    }

    fn flush(&self) {}
}

fn run_simulation(world: Shared) {
    let steps_per_tick = (TICK_PERIOD.as_millis() / STEP.as_millis()) as u32;
    let dt = STEP.as_secs_f32();
    let mut step: u32 = 0;
    let mut next = Instant::now();

    loop {
        {
            let mut w = match world.lock() {
                Ok(w) => w,
                Err(poisoned) => poisoned.into_inner(),
            };
            if step % steps_per_tick == 0 {
                w.handle_profile_uploads();
                w.handle_shot_commands();
                let World { machine, controller, .. } = &mut *w;
                let published = controller.tick(machine);
                if let Some(snapshot) = published {
                    w.last_published = serde_json::to_value(&snapshot).ok();
                    if let Ok(json) = serde_json::to_vec(&snapshot) {
                        w.ble.notify("snapshot_state", json);
                    }
                }
                let t = w.started.elapsed().as_secs_f32();
                let setpoint = w.controller.setpoint();
                let target_of = |kind: PhaseKind| setpoint.filter(|s| s.kind == kind).map(|s| s.target);
                let p = &w.machine.physics;
                let point = ChartPoint {
                    t,
                    pressure: p.pressure,
                    pump_flow: p.pump_flow,
                    puck_flow: p.puck_flow,
                    weight: p.cup_weight,
                    temp: p.boiler_temp,
                    power: p.pump_power,
                    target_pressure: target_of(PhaseKind::Pressure),
                    target_flow: target_of(PhaseKind::Flow),
                };
                w.chart.push_back(point);
                while w.chart.len() > MAX_CHART_POINTS {
                    w.chart.pop_front();
                }
            }
            w.machine.step(dt);
        }
        step = step.wrapping_add(1);

        next += STEP;
        let now = Instant::now();
        if next > now {
            thread::sleep(next - now);
        } else {
            next = now; // fell behind (e.g. laptop asleep): don't try to catch up
        }
    }
}

fn main() -> anyhow::Result<()> {
    let started = Instant::now();
    log::set_boxed_logger(Box::new(UiLogger { started }))
        .map(|()| log::set_max_level(log::LevelFilter::Info))
        .map_err(|e| anyhow::anyhow!("logger: {e}"))?;

    let machine = SimMachine::new();
    let controller = Controller::new(EspressoConfig::default());
    let mut ble = BleEmulator::new();
    ble.set_value("shot_profile", ProfileStatus::ok(&controller.config.profile.name).to_json());
    ble.set_value("machine_configuration", machine_configuration_json(&machine));
    ble.set_value("snapshot_state", b"initializing snapshot no measures yet".to_vec());
    ble.set_value("shot_control", br#"{"ok":true,"state":"idle"}"#.to_vec());

    let world: Shared = Arc::new(Mutex::new(World {
        machine,
        controller,
        last_published: None,
        chart: VecDeque::new(),
        started,
        simple_target: 9.0,
        simple_restriction: 2.0,
        ble,
        profile_assembler: ChunkAssembler::new(),
        profile_inbox: VecDeque::new(),
        command_inbox: VecDeque::new(),
    }));

    let sim_world = world.clone();
    thread::Builder::new()
        .name("simulation".into())
        .spawn(move || run_simulation(sim_world))?;

    let port: u16 = std::env::var("PORT").ok().and_then(|p| p.parse().ok()).unwrap_or(8080);
    let lan = std::env::args().any(|a| a == "--lan");
    log::info!("Simulator running: open http://localhost:{port}");
    if lan {
        log::warn!("--lan: listening on all network interfaces (no authentication); use on a trusted network only");
    }
    server::serve(world, port, lan)
}
