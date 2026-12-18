//! Desktop simulator: runs the firmware's control logic (annita-core) against
//! a simulated machine in real time, and serves a UI at http://localhost:8080.
//! It also emulates the firmware's BLE characteristics over HTTP (`/ble/...`)
//! so the app can run against it in dev mode.
//!
//! Usage: annita-sim [--lan]   (--lan also listens on the network, for a real tablet)

mod server;

use std::sync::{Arc, Mutex};
use std::thread;
use std::time::Instant;

use annita_sim::logs;
use annita_sim::world::{World, STEP};

pub type Shared = Arc<Mutex<World>>;

fn run_simulation(world: Shared) {
    let mut next = Instant::now();
    loop {
        match world.lock() {
            Ok(mut w) => w.step(),
            Err(poisoned) => poisoned.into_inner().step(),
        }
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
    logs::init(true);
    let world: Shared = Arc::new(Mutex::new(World::new()));

    let sim_world = world.clone();
    thread::Builder::new()
        .name("simulation".into())
        .spawn(move || run_simulation(sim_world))?;

    let port: u16 = std::env::var("PORT")
        .ok()
        .and_then(|p| p.parse().ok())
        .unwrap_or(8080);
    let lan = std::env::args().any(|a| a == "--lan");
    log::info!("Simulator running: open http://localhost:{port}");
    if lan {
        log::warn!("--lan: listening on all network interfaces (no authentication); use on a trusted network only");
    }
    server::serve(world, port, lan)
}
