// Targeting a micro-controller: no standard library (no heap, OS, files).
#![no_std]
// No normal `fn main`; Embassy provides the async entry point via a macro.
#![no_main]

use embassy_executor::Spawner;
use embassy_futures::join::join;
use embassy_rp::gpio::{Level, Output};
use embassy_time::Duration;
use embassy_time::Timer;
// Lightweight logging (RTT) and panic handler for embedded systems.
use {defmt_rtt as _, panic_probe as _};

// *************************************************************************************************
// Blink a single LED forever with a fixed delay.
//
// Parameter Notes:
// - `Output<'static>`:
//     - An output driver for a pin.
//     - The `'static` lifetime means the pin reference is valid for the entire program run
//       (e.g., ownership is transferred to this function).
// *************************************************************************************************
async fn blink_led(mut pin: Output<'static>) {
    let delay = Duration::from_millis(200);
    loop {
        pin.toggle();
        Timer::after(delay).await; // async delay; let other tasks run
    }
}
// Embassy async entry point. `Spawner` can start additional tasks if needed.
#[embassy_executor::main]
async fn main(_spawner: Spawner) {
    // Initialize the HAL and destructure to take specific pins.
    // The `..` ignores unused peripherals.
    let embassy_rp::Peripherals { PIN_21, PIN_22, .. } = embassy_rp::init(Default::default());

    // Run two blinking tasks concurrently.
    // This gives exclusive ownership of the pins to the tasks.
    // Trying to use the pins after this will result in a use after move error.
    // See `blinky_reuse.rs` for a more complex example with re-borrowing.
    join(
        blink_led(Output::new(PIN_21, Level::High)),
        blink_led(Output::new(PIN_22, Level::Low)),
    )
    .await;
}
