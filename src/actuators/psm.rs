use once_cell::sync::OnceCell;
use rbd_dimmer::wait_zero_crossing;
use std::sync::Mutex;
use std::time::{Duration, Instant};

struct CPSState {
    last_time: Instant,
    click_counter: u32,
}

static CPS_STATE: OnceCell<Mutex<CPSState>> = OnceCell::new();

pub fn initialize() {
    let _ = CPS_STATE.set(Mutex::new(CPSState {
        last_time: Instant::now(),
        click_counter: 0,
    }));
}

fn update_clicks() {
    if let Some(state_mutex) = CPS_STATE.get() {
        if let Ok(mut state) = state_mutex.lock() {
            let _ = wait_zero_crossing();
            state.click_counter += 1;
        }
    }
}

pub fn calculate_cps() -> i32 {
    if let Some(state_mutex) = CPS_STATE.get() {
        let start_time = Instant::now();
        let duration = Duration::from_millis(100);

        if let Ok(mut state) = state_mutex.lock() {
            state.last_time = start_time;
            state.click_counter = 0;
        }

        while Instant::now().duration_since(start_time) < duration {
            update_clicks();
            std::thread::sleep(Duration::from_millis(10));
        }

        if let Ok(state) = state_mutex.lock() {
            let elapsed = Instant::now().duration_since(start_time).as_secs_f32();
            let cps = if elapsed > 0.0 {
                state.click_counter as i32 / elapsed as i32
            } else {
                0
            };
            cps
        } else {
            0
        }
    } else {
        0
    }
}
