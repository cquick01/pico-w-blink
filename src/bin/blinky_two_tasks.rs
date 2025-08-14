// Targeting a micro-controller: no standard library (no heap, OS, files).
#![no_std]
// No normal `fn main`; Embassy provides the async entry point via a macro.
#![no_main]

// *************************************************************************************************
// This example demonstrates sharing a single pin between multiple Embassy tasks.
//
// Two tasks toggle the same LED at slightly different periods, producing a "beat" effect where the
// apparent duty cycle changes over time.
// This is similar to audio beats when two close frequencies interfere.
// *************************************************************************************************

use defmt::*;
use embassy_executor::Spawner;
use embassy_rp::gpio;
use embassy_sync::blocking_mutex::raw::ThreadModeRawMutex;
use embassy_sync::mutex::Mutex;
use embassy_time::{Duration, Ticker};
use gpio::{Level, Output};
use {defmt_rtt as _, panic_probe as _};

// `LedType`:
// - `ThreadModeRawMutex` ensures safe access from thread mode only (no interrupts).
// - `'static` lifetime on `Output` means the LED pin is valid for the entire program.
//   ie: Ownership is transferred to the `LED` global.
type LedType = Mutex<ThreadModeRawMutex, Option<Output<'static>>>;

// `LED` is a global, shared, mutable reference to the LED pin, protected by the mutex.
static LED: LedType = Mutex::new(None);

// Embassy async entry point; `Spawner` can start additional tasks.
#[embassy_executor::main]
async fn main(spawner: Spawner) {
    // Initialize the HAL and obtain struct of all peripherals.
    let p = embassy_rp::init(Default::default());

    // Configure the LED pin and store it in the global mutex.
    // Scope block ensures the mutex lock is released immediately after assignment
    {
        let led = Output::new(p.PIN_22, Level::High);
        *(LED.lock().await) = Some(led);
    }

    // Base period for first task (in nanoseconds).
    let base = 100 * 1_000_000; // 100 ms
    let dt = Duration::from_nanos(base);

    // Slightly different factor for second task to create a beat effect.
    let k = 1.003; // 100.3 ms
    let dt_k = Duration::from_nanos((base as f64 * k) as u64);

    // Spawn two tasks that toggle the LED with slightly different delays.
    // `unwrap!` is a defmt macro that logs any error before panicking.
    unwrap!(spawner.spawn(toggle_led(&LED, dt)));
    unwrap!(spawner.spawn(toggle_led(&LED, dt_k,)));
}

#[embassy_executor::task(pool_size = 2)]
async fn toggle_led(led: &'static LedType, delay: Duration) {
    // Generate fixed interval without drift.
    let mut ticker = Ticker::every(delay);

    loop {
        {
            // Lock the mutex to gain exclusive access to the LED pin.
            let mut led_unlocked = led.lock().await;

            // Only toggle the pin if the mutex contains an Output.
            // This guards against calling toggle() on None if accessed too early.
            if let Some(pin_ref) = led_unlocked.as_mut() {
                pin_ref.toggle();
            }
        }
        // Mutex lock is released as inner scope ends.

        // Wait for the next tick before toggling again.
        ticker.next().await;
    }
}
