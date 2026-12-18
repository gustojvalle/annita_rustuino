//! Minimal HTTP server for the UI (std only, localhost).
//!
//! GET  /            the UI page
//! GET  /api/state   everything the UI draws, as JSON
//! POST /api/control JSON with any of: brew_switch, grind, fault_thermocouple,
//!                   fault_pressure_sensor, fault_no_zero_cross, boiler_temp, new_shot,
//!                   flow_restriction (ml/s, 0 = no limit), target_pressure (bar)
//!                   (both edit the one-phase "Simple" profile), preset (name),
//!                   profile (a full profile as JSON)
//!
//! BLE emulation for the app's dev mode (docs/ble-protocol.md; `<id>` is the
//! characteristic's name or UUID):
//! GET  /ble               device name and characteristics
//! GET  /ble/<id>          read the value
//! POST /ble/<id>          write the raw request body (max 512 bytes, like BLE)
//! GET  /ble/<id>/notify   subscribe: Server-Sent Events, one `data:` line per notification

use std::io::{BufRead, BufReader, Read, Write};
use std::net::{TcpListener, TcpStream};
use std::thread;
use std::time::{Duration, Instant};

use serde_json::json;

use crate::Shared;
use annita_sim::ble::{lookup, CharacteristicInfo, CHARACTERISTICS, MAX_WRITE_BYTES};
use annita_sim::world::Control;

/// How often a notify stream checks for new notifications.
const NOTIFY_POLL: Duration = Duration::from_millis(25);
/// Comment line sent on idle notify streams so dead connections get noticed.
const KEEPALIVE: Duration = Duration::from_secs(15);

const INDEX_HTML: &str = include_str!("../web/index.html");
const MAX_BODY: usize = 16 * 1024;

pub fn serve(world: Shared, port: u16, lan: bool) -> anyhow::Result<()> {
    // Localhost only unless --lan: the simulator is a development tool.
    let host = if lan { "0.0.0.0" } else { "127.0.0.1" };
    let listener = TcpListener::bind((host, port))?;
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
    if method == "OPTIONS" {
        // CORS preflight (the app may run as a Flutter web build).
        return respond(&mut stream, "204 No Content", "text/plain", b"");
    }
    if path == "/ble" || path.starts_with("/ble/") {
        return handle_ble(&mut stream, world, &method, &path, &body);
    }
    match (method.as_str(), path.as_str()) {
        ("GET", "/") => respond(
            &mut stream,
            "200 OK",
            "text/html; charset=utf-8",
            INDEX_HTML.as_bytes(),
        ),
        ("GET", "/api/state") => {
            let state = world
                .lock()
                .map(|w| w.state_json())
                .unwrap_or_else(|_| json!({}));
            respond(
                &mut stream,
                "200 OK",
                "application/json",
                state.to_string().as_bytes(),
            )
        }
        ("POST", "/api/control") => match serde_json::from_slice::<Control>(&body) {
            Ok(control) => match world
                .lock()
                .map_err(|_| "simulator state unavailable".to_string())
                .and_then(|mut w| w.apply(control))
            {
                Ok(()) => respond(&mut stream, "204 No Content", "text/plain", b""),
                Err(e) => respond(&mut stream, "400 Bad Request", "text/plain", e.as_bytes()),
            },
            Err(e) => respond(
                &mut stream,
                "400 Bad Request",
                "text/plain",
                e.to_string().as_bytes(),
            ),
        },
        _ => respond(&mut stream, "404 Not Found", "text/plain", b"not found"),
    }
}

fn respond(
    stream: &mut TcpStream,
    status: &str,
    content_type: &str,
    body: &[u8],
) -> anyhow::Result<()> {
    write!(
        stream,
        "HTTP/1.1 {status}\r\nContent-Type: {content_type}\r\nContent-Length: {}\r\nCache-Control: no-store\r\n{CORS}Connection: close\r\n\r\n",
        body.len()
    )?;
    stream.write_all(body)?;
    Ok(())
}

const CORS: &str = "Access-Control-Allow-Origin: *\r\nAccess-Control-Allow-Methods: GET, POST, OPTIONS\r\nAccess-Control-Allow-Headers: Content-Type\r\n";

fn handle_ble(
    stream: &mut TcpStream,
    world: &Shared,
    method: &str,
    path: &str,
    body: &[u8],
) -> anyhow::Result<()> {
    let rest = path.trim_start_matches("/ble").trim_start_matches('/');
    if rest.is_empty() {
        let info = json!({ "name": "Annita (simulator)", "characteristics": CHARACTERISTICS });
        return respond(
            stream,
            "200 OK",
            "application/json",
            info.to_string().as_bytes(),
        );
    }
    let (id, notify) = match rest.strip_suffix("/notify") {
        Some(id) => (id, true),
        None => (rest, false),
    };
    let Some(info) = lookup(id) else {
        return respond(
            stream,
            "404 Not Found",
            "text/plain",
            b"unknown characteristic",
        );
    };
    match (method, notify) {
        ("GET", true) if info.notify => notify_stream(stream, world, info),
        ("GET", false) if info.read => {
            let value = world
                .lock()
                .map(|w| w.ble.read(info.name))
                .unwrap_or_default();
            respond(stream, "200 OK", "application/json", &value)
        }
        ("POST", false) if info.write => {
            if body.len() > MAX_WRITE_BYTES {
                let msg = format!("write larger than {MAX_WRITE_BYTES} bytes (BLE limit); send profiles in chunks");
                return respond(stream, "400 Bad Request", "text/plain", msg.as_bytes());
            }
            if let Ok(mut w) = world.lock() {
                w.ble_write(info, body);
            }
            respond(stream, "204 No Content", "text/plain", b"")
        }
        _ => respond(
            stream,
            "405 Method Not Allowed",
            "text/plain",
            b"not supported on this characteristic",
        ),
    }
}

/// Server-Sent Events: each notification on the characteristic is one
/// `data: <value>` event. Runs until the client disconnects.
fn notify_stream(
    stream: &mut TcpStream,
    world: &Shared,
    info: &CharacteristicInfo,
) -> anyhow::Result<()> {
    write!(
        stream,
        "HTTP/1.1 200 OK\r\nContent-Type: text/event-stream\r\nCache-Control: no-store\r\n{CORS}Connection: keep-alive\r\n\r\n"
    )?;
    stream.flush()?;
    let mut last_seq = world.lock().map(|w| w.ble.latest_seq()).unwrap_or(0);
    let mut last_sent = Instant::now();
    loop {
        let pending = world
            .lock()
            .map(|w| w.ble.notifications_since(info.name, last_seq))
            .unwrap_or_default();
        for (seq, value) in pending {
            // Values are single-line JSON; guard against stray newlines anyway.
            let text = String::from_utf8_lossy(&value).replace(['\r', '\n'], " ");
            write!(stream, "data: {text}\n\n")?;
            last_seq = seq;
            last_sent = Instant::now();
        }
        if last_sent.elapsed() >= KEEPALIVE {
            write!(stream, ": keep-alive\n\n")?;
            last_sent = Instant::now();
        }
        stream.flush()?;
        thread::sleep(NOTIFY_POLL);
    }
}
