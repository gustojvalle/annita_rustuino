//! Log lines from the control logic, kept for the simulator page.

use std::collections::VecDeque;
use std::sync::Mutex;

use annita_core::clock::Instant;

const MAX_LOG_LINES: usize = 200;

pub static LOGS: Mutex<VecDeque<String>> = Mutex::new(VecDeque::new());

struct UiLogger {
    started: Instant,
    /// Also print to stderr (the desktop binary).
    echo: bool,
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
        if self.echo {
            eprintln!("{line}");
        }
        if let Ok(mut logs) = LOGS.lock() {
            logs.push_back(line);
            while logs.len() > MAX_LOG_LINES {
                logs.pop_front();
            }
        }
    }

    fn flush(&self) {}
}

/// Install the logger (once; later calls do nothing).
pub fn init(echo: bool) {
    if log::set_boxed_logger(Box::new(UiLogger {
        started: Instant::now(),
        echo,
    }))
    .is_ok()
    {
        log::set_max_level(log::LevelFilter::Info);
    }
}
