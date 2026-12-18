//! Desktop simulator: runs the firmware's control logic (annita-core) against
//! a simulated machine in real time, and serves a UI at http://localhost:8080.

mod machine;
mod server;

use std::collections::VecDeque;
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::{Duration, Instant};

use annita_core::profile::PhaseKind;
use annita_core::shot::{Controller, EspressoConfig, TICK_PERIOD};
use serde::Serialize;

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
                let World { machine, controller, .. } = &mut *w;
                let published = controller.tick(machine);
                if let Some(snapshot) = published {
                    w.last_published = serde_json::to_value(&snapshot).ok();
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

    let world: Shared = Arc::new(Mutex::new(World {
        machine: SimMachine::new(),
        controller: Controller::new(EspressoConfig::default()),
        last_published: None,
        chart: VecDeque::new(),
        started,
        simple_target: 9.0,
        simple_restriction: 2.0,
    }));

    let sim_world = world.clone();
    thread::Builder::new()
        .name("simulation".into())
        .spawn(move || run_simulation(sim_world))?;

    let port: u16 = std::env::var("PORT").ok().and_then(|p| p.parse().ok()).unwrap_or(8080);
    log::info!("Simulator running: open http://localhost:{port}");
    server::serve(world, port)
}
