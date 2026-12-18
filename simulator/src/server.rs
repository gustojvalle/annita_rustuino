//! Minimal HTTP server for the UI (std only, localhost).
//!
//! GET  /            the UI page
//! GET  /api/state   everything the UI draws, as JSON
//! POST /api/control JSON with any of: brew_switch, grind, fault_thermocouple,
//!                   fault_pressure_sensor, fault_no_zero_cross, boiler_temp, new_shot,
//!                   flow_restriction (ml/s, 0 = no limit), target_pressure (bar)
//!                   (both edit the one-phase "Simple" profile), preset (name),
//!                   profile (a full profile as JSON)

use std::io::{BufRead, BufReader, Read, Write};
use std::net::{TcpListener, TcpStream};
use std::thread;

use annita_core::profile::{presets, Profile};
use serde::Deserialize;
use serde_json::json;

use crate::{Shared, LOGS};

const INDEX_HTML: &str = include_str!("../web/index.html");
const MAX_BODY: usize = 16 * 1024;

#[derive(Deserialize, Default)]
struct Control {
    brew_switch: Option<bool>,
    grind: Option<f32>,
    fault_thermocouple: Option<bool>,
    fault_pressure_sensor: Option<bool>,
    fault_no_zero_cross: Option<bool>,
    boiler_temp: Option<f32>,
    new_shot: Option<bool>,
    flow_restriction: Option<f32>,
    target_pressure: Option<f32>,
    preset: Option<String>,
    profile: Option<Profile>,
}

pub fn serve(world: Shared, port: u16) -> anyhow::Result<()> {
    // Localhost only: the simulator is a development tool.
    let listener = TcpListener::bind(("127.0.0.1", port))?;
    for stream in listener.incoming() {
        let Ok(stream) = stream else { continue };
        let world = world.clone();
        thread::spawn(move || {
            if let Err(e) = handle(stream, &world) {
                log::debug!("request failed: {e}");
            }
        });
    }
    Ok(())
}

fn handle(stream: TcpStream, world: &Shared) -> anyhow::Result<()> {
    let mut reader = BufReader::new(stream.try_clone()?);
    let mut request_line = String::new();
    reader.read_line(&mut request_line)?;
    let mut parts = request_line.split_whitespace();
    let method = parts.next().unwrap_or("").to_string();
    let path = parts.next().unwrap_or("").to_string();

    let mut content_length = 0usize;
    loop {
        let mut line = String::new();
        if reader.read_line(&mut line)? == 0 || line == "\r\n" || line == "\n" {
            break;
        }
        if let Some((name, value)) = line.split_once(':') {
            if name.eq_ignore_ascii_case("content-length") {
                content_length = value.trim().parse().unwrap_or(0);
            }
        }
    }
    let mut body = vec![0u8; content_length.min(MAX_BODY)];
    reader.read_exact(&mut body)?;

    let mut stream = stream;
    match (method.as_str(), path.as_str()) {
        ("GET", "/") => respond(&mut stream, "200 OK", "text/html; charset=utf-8", INDEX_HTML.as_bytes()),
        ("GET", "/api/state") => {
            let state = state_json(world);
            respond(&mut stream, "200 OK", "application/json", state.to_string().as_bytes())
        }
        ("POST", "/api/control") => match serde_json::from_slice::<Control>(&body) {
            Ok(control) => match apply(world, control) {
                Ok(()) => respond(&mut stream, "204 No Content", "text/plain", b""),
                Err(e) => respond(&mut stream, "400 Bad Request", "text/plain", e.as_bytes()),
            },
            Err(e) => respond(&mut stream, "400 Bad Request", "text/plain", e.to_string().as_bytes()),
        },
        _ => respond(&mut stream, "404 Not Found", "text/plain", b"not found"),
    }
}

fn respond(stream: &mut TcpStream, status: &str, content_type: &str, body: &[u8]) -> anyhow::Result<()> {
    write!(
        stream,
        "HTTP/1.1 {status}\r\nContent-Type: {content_type}\r\nContent-Length: {}\r\nCache-Control: no-store\r\nConnection: close\r\n\r\n",
        body.len()
    )?;
    stream.write_all(body)?;
    Ok(())
}

fn apply(world: &Shared, c: Control) -> Result<(), String> {
    let Ok(mut w) = world.lock() else { return Err("simulator state unavailable".into()) };
    let m = &mut w.machine;
    if let Some(v) = c.brew_switch {
        m.inputs.brew_switch = v;
    }
    if let Some(v) = c.grind {
        m.inputs.grind = v.clamp(0.0, 1.0);
    }
    if let Some(v) = c.fault_thermocouple {
        m.inputs.fault_thermocouple = v;
    }
    if let Some(v) = c.fault_pressure_sensor {
        m.inputs.fault_pressure_sensor = v;
    }
    if let Some(v) = c.fault_no_zero_cross {
        m.inputs.fault_no_zero_cross = v;
    }
    if let Some(v) = c.boiler_temp {
        m.set_boiler_temp(v.clamp(0.0, 130.0));
    }
    if c.new_shot == Some(true) {
        m.new_shot();
    }
    // Profile changes apply at once, even mid-shot (restarting at phase 1),
    // so you can tune while watching the chart.
    if c.flow_restriction.is_some() || c.target_pressure.is_some() {
        if let Some(v) = c.flow_restriction {
            w.simple_restriction = v.clamp(0.0, 10.0);
        }
        if let Some(v) = c.target_pressure {
            w.simple_target = v.clamp(0.0, 12.0);
        }
        let profile = Profile {
            name: "Simple".into(),
            ..Profile::constant_pressure(w.simple_target, w.simple_restriction)
        };
        w.controller.replace_profile_now(profile)?;
    }
    if let Some(name) = c.preset {
        let profile = presets()
            .into_iter()
            .find(|p| p.name == name)
            .ok_or_else(|| format!("no preset named '{name}'"))?;
        w.controller.replace_profile_now(profile)?;
    }
    if let Some(profile) = c.profile {
        w.controller.replace_profile_now(profile)?;
    }
    Ok(())
}

fn state_json(world: &Shared) -> serde_json::Value {
    let logs: Vec<String> = LOGS.lock().map(|l| l.iter().cloned().collect()).unwrap_or_default();
    let Ok(w) = world.lock() else { return json!({}) };
    json!({
        "inputs": w.machine.inputs,
        "physics": w.machine.physics,
        "controller": {
            "state": w.controller.state(),
            "shot_time": w.controller.shot_time().map(|d| d.as_secs_f32()),
            "pump_power": w.controller.pump_power(),
            "shot_weight": w.controller.shot_weight(),
            "setpoint": w.controller.setpoint().map(|s| json!({
                "phase": s.phase,
                "kind": s.kind,
                "target": s.target,
                "restriction": s.restriction,
            })),
            "profile": w.controller.profile(),
        },
        "simple": { "target_pressure": w.simple_target, "flow_restriction": w.simple_restriction },
        "presets": presets().into_iter().map(|p| p.name).collect::<Vec<_>>(),
        "published": w.last_published,
        "chart": w.chart,
        "logs": logs,
    })
}
