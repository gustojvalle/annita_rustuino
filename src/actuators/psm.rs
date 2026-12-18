//! Pulse skip modulation (PSM) driver for the vibratory pump.
//!
//! Port of the PSM library Gaggiuino uses (github.com/banoz/PSM.Library):
//! the triac is switched only at zero crossings, so every pump stroke is a
//! full stroke and power is set by *how many* mains cycles are let through.
//! That keeps Gaggiuino's flow-per-click curve valid, and lets us count the
//! clicks actually delivered instead of estimating them.
//!
//! Same parameters as Gaggiuino: falling-edge zero-cross, range 100,
//! 6 ms debounce, and a divider of 2 when the detector reports both
//! half-cycles (> 80 edges/s).

use std::sync::atomic::{AtomicI32, AtomicU32, Ordering};
use std::sync::Mutex;
use std::time::{Duration, Instant};

use anyhow::{anyhow, Result};
use esp_idf_hal::gpio::{
    enable_isr_service, AnyIOPin, AnyOutputPin, Input, InterruptType, Output, PinDriver, Pull,
};
use esp_idf_sys::{esp, esp_timer_get_time, gpio_intr_enable, gpio_isr_handler_add, gpio_set_level};

/// Resolution of the pump power setting (Gaggiuino `PUMP_RANGE`).
pub const PSM_RANGE: u32 = 100;
/// Ignore zero-cross edges closer together than this (Gaggiuino passes 6 ms).
const ZC_DEBOUNCE_US: u32 = 6_000;
/// Above this many edges/s the detector signals every half-cycle, so only
/// every second edge is used (same threshold as Gaggiuino's `getCPS`).
const HALF_CYCLE_EDGE_THRESHOLD: u32 = 80;
/// Below this many edges/s there is effectively no zero-cross signal.
const MIN_EDGES_PER_SECOND: u32 = 20;

// State shared with the ISR. Only 32-bit atomics: the ESP32 has no 64-bit ones.
static VALUE: AtomicU32 = AtomicU32::new(0);
static ACCUMULATOR: AtomicU32 = AtomicU32::new(0);
static DIVIDER: AtomicU32 = AtomicU32::new(1);
static DIVIDER_COUNTER: AtomicU32 = AtomicU32::new(1);
static LAST_EDGE_US: AtomicU32 = AtomicU32::new(0);
/// Mains cycles let through to the pump (= pump clicks).
static CLICK_COUNTER: AtomicU32 = AtomicU32::new(0);
/// Accepted zero-cross edges, used to detect the detector's edge rate.
static EDGE_COUNTER: AtomicU32 = AtomicU32::new(0);
static CONTROL_PIN: AtomicI32 = AtomicI32::new(-1);

/// When the click counter was last read, for clicks-per-second.
static LAST_CLICK_READ: Mutex<Option<Instant>> = Mutex::new(None);

/// Zero-cross interrupt. Runs in ISR context: atomics and ISR-safe IDF calls only.
unsafe extern "C" fn zero_cross_isr(_arg: *mut core::ffi::c_void) {
    let now = esp_timer_get_time() as u32;
    if now.wrapping_sub(LAST_EDGE_US.load(Ordering::Relaxed)) < ZC_DEBOUNCE_US {
        return;
    }
    LAST_EDGE_US.store(now, Ordering::Relaxed);
    EDGE_COUNTER.fetch_add(1, Ordering::Relaxed);

    let divider = DIVIDER.load(Ordering::Relaxed);
    let counter = DIVIDER_COUNTER.load(Ordering::Relaxed);
    if counter >= divider - 1 {
        DIVIDER_COUNTER.store(counter - (divider - 1), Ordering::Relaxed);
        calculate_skip();
    } else {
        DIVIDER_COUNTER.store(counter + 1, Ordering::Relaxed);
    }
}

/// Bresenham-style accumulator: fire on `VALUE` out of every `PSM_RANGE` cycles,
/// spread as evenly as possible.
#[inline(always)]
unsafe fn calculate_skip() {
    let mut acc = ACCUMULATOR.load(Ordering::Relaxed) + VALUE.load(Ordering::Relaxed);
    let fire = acc >= PSM_RANGE;
    if fire {
        acc -= PSM_RANGE;
        CLICK_COUNTER.fetch_add(1, Ordering::Relaxed);
    }
    ACCUMULATOR.store(acc, Ordering::Relaxed);

    let pin = CONTROL_PIN.load(Ordering::Relaxed);
    if pin >= 0 {
        gpio_set_level(pin, fire as u32);
    }
}

/// Start the PSM driver: control pin low, zero-cross interrupt on the falling
/// edge, then measure the detector's edge rate for one second to pick the divider.
pub fn init(
    zero_cross: PinDriver<'static, AnyIOPin, Input>,
    control: PinDriver<'static, AnyOutputPin, Output>,
) -> Result<()> {
    let mut control = control;
    control.set_low()?;
    CONTROL_PIN.store(control.pin(), Ordering::Relaxed);

    let mut zero_cross = zero_cross;
    zero_cross.set_pull(Pull::Up)?;
    zero_cross.set_interrupt_type(InterruptType::NegEdge)?;
    let zc_pin = zero_cross.pin();

    // Dropping a PinDriver resets its pin, so both live for the whole program.
    Box::leak(Box::new(control));
    Box::leak(Box::new(zero_cross));

    enable_isr_service()?;
    unsafe {
        esp!(gpio_isr_handler_add(zc_pin, Some(zero_cross_isr), core::ptr::null_mut()))?;
        esp!(gpio_intr_enable(zc_pin))?;
    }

    let edges = measure_edges_per_second();
    if edges < MIN_EDGES_PER_SECOND {
        return Err(anyhow!(
            "No zero-cross signal on GPIO{} ({} edges/s); pump will not run",
            zc_pin,
            edges
        ));
    }
    if edges > HALF_CYCLE_EDGE_THRESHOLD {
        DIVIDER.store(2, Ordering::Relaxed);
    }
    log::info!(
        "PSM ready: {} zero-cross edges/s, divider {}",
        edges,
        DIVIDER.load(Ordering::Relaxed)
    );

    reset_clicks();
    Ok(())
}

fn measure_edges_per_second() -> u32 {
    let start = EDGE_COUNTER.load(Ordering::Relaxed);
    std::thread::sleep(Duration::from_secs(1));
    EDGE_COUNTER.load(Ordering::Relaxed).wrapping_sub(start)
}

/// Set pump power, 0..=PSM_RANGE (values above are clamped).
pub fn set(value: u32) {
    VALUE.store(value.min(PSM_RANGE), Ordering::Relaxed);
}

fn reset_clicks() {
    CLICK_COUNTER.store(0, Ordering::Relaxed);
    if let Ok(mut last) = LAST_CLICK_READ.lock() {
        *last = Some(Instant::now());
    }
}

/// Pump clicks per second since the previous call, measured from the cycles
/// the driver actually let through (Gaggiuino's `getAndResetClickCounter`).
pub fn calculate_cps() -> i32 {
    let clicks = CLICK_COUNTER.swap(0, Ordering::Relaxed);
    let now = Instant::now();
    let elapsed = match LAST_CLICK_READ.lock() {
        Ok(mut last) => {
            let elapsed = last.map(|t| now.duration_since(t)).unwrap_or_default();
            *last = Some(now);
            elapsed
        }
        Err(_) => Duration::ZERO,
    };
    let secs = elapsed.as_secs_f32();
    if secs <= 0.0 {
        return 0;
    }
    (clicks as f32 / secs).round() as i32
}
