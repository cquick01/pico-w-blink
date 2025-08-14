// Targeting a micro-controller: no standard library (no heap, OS, files).
#![no_std]
// No normal `fn main`; Embassy provides the async entry point via a macro.
#![no_main]

use embassy_executor::Spawner;
use embassy_rp::gpio;
use embassy_rp::gpio::{Level, Output};
// Peri is allows us to borrow a peripheral (pin) without taking ownership.
use embassy_rp::Peri;
use embassy_time::Timer;
// Lightweight logging (RTT) and panic handler for embedded systems.
use {defmt_rtt as _, panic_probe as _};

// *************************************************************************************************
// Blink a pin `times` times with `delay_ms` between toggles.
//
// Lifetime / type notes:
// - `'d`:
//     - The lifetime parameter for the borrowed pin; it must stay valid for the entire async call.
// - `Peri<'d, impl gpio::Pin>`:
//     - Borrowed peripheral handled tied to `'d` (ownership stays with the caller).
// - Because this is `async`, the borrow is held across `.await`.
//   The compiler enforces that the caller’s loan (`'d`) outlives the whole `.await` call.
// *************************************************************************************************
pub async fn blink_n<'d>(pin: Peri<'d, impl gpio::Pin>, times: u32, delay_ms: u64) {
    // Consume the borrow to create an output driver with exclusive access for this scope.
    // When the function returns, `out` drops and the borrow is released.
    let mut out = Output::new(pin, Level::Low);
    for _ in 0..times {
        out.toggle();
        Timer::after_millis(delay_ms).await;
    }
}

// Embassy async entry point. `Spawner` can start additional tasks if needed.
#[embassy_executor::main]
async fn main(_spawner: Spawner) {
    // Initialize the HAL and obtain struct of all peripherals.
    let p = embassy_rp::init(Default::default());

    // Take ownership of specific pins. These are unique resources.
    let mut pin21 = p.PIN_21;
    let mut pin22 = p.PIN_22;

    loop {
        // `reborrow()` creates a short-lived loan whose lifetime is plugged in for `'d`.
        // After `blink_n` returns, the loan ends; we retain ownership for future use.
        blink_n(pin21.reborrow(), 5, 200).await;
        blink_n(pin22.reborrow(), 5, 200).await;
    }
}
