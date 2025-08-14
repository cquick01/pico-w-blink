#![no_std]
#![no_main]

use defmt::info;
use embassy_executor::Spawner;
use embassy_rp::gpio;
use embassy_rp::gpio::{Input, Level, Output, Pull};
use embassy_rp::Peri;
use embassy_time::{with_deadline, Duration, Instant, Timer};
use {defmt_rtt as _, panic_probe as _};

// set to false to run simple input example (no debouncing)
static RUN_DEBOUNCED: bool = true;

// ******************************************************************************************************
// Debouncer struct wraps an Input pin and debounce delay.
// - `'a` is a lifetime parameter that ensures the Input<'a> borrow stays valid.
// - `struct` defines 'data' for a type.
// ******************************************************************************************************
pub struct Debouncer<'a> {
    input: Input<'a>,   // input pin
    debounce: Duration, // fixed debounce delay
}

// ******************************************************************************************************
// Implementation block for Debouncer.
// - `impl` defines 'methods' for a type/struct.
// ******************************************************************************************************
impl<'a> Debouncer<'a> {
    // Constructor. Takes ownership of the Input and Duration.
    pub fn new(input: Input<'a>, debounce: Duration) -> Self {
        Self { input, debounce }
    }

    // Button configured with pull-up resistor.
    // Low means pressed, high means released.

    // Wait for a falling edge, then confirm the state is still pressed after debounce time.
    pub async fn wait_for_press(&mut self) {
        loop {
            // Wait for falling edge
            self.input.wait_for_falling_edge().await;

            // Give the signal time to settle
            Timer::after(self.debounce).await;

            // If it's still pressed, return
            if self.input.get_level() == Level::Low {
                return;
            }

            // Otherwise, loop and try again
        }
    }

    // Wait for a rising edge, then confirm it's still released.
    pub async fn wait_for_release(&mut self) {
        loop {
            // Wait for rising edge
            self.input.wait_for_rising_edge().await;

            // Give the signal time to settle
            Timer::after(self.debounce).await;

            // If it's still released, return
            if self.input.get_level() == Level::High {
                return;
            }

            // Otherwise, loop and try again
        }
    }
}

async fn debounce<'d>(_led: Peri<'d, impl gpio::Pin>, _btn: Peri<'d, impl gpio::Pin>) {
    // Create an output for the LED using borrowed pin.
    let mut led = Output::new(_led, Level::Low);

    // Create a debounced input for the button with pull-up resistor.
    let mut btn = Debouncer::new(Input::new(_btn, Pull::Up), Duration::from_millis(30));

    loop {
        // Wait for button press and toggle LED
        btn.wait_for_press().await;
        led.toggle();

        // Record time that button was pressed
        let start = Instant::now();

        // Check short press (less than 1 second)
        match with_deadline(start + Duration::from_secs(1), btn.wait_for_release()).await {
            // Future finished before deadline
            Ok(_) => {
                info!("Short press: {} ms", start.elapsed().as_millis());
                continue;
            }

            // Future didn't finish before deadline
            Err(_) => {
                info!("Held for >1s");
            }
        }

        // Check medium press (less than 5 seconds)
        match with_deadline(start + Duration::from_secs(5), btn.wait_for_release()).await {
            Ok(_) => {
                info!("Medium press: {} ms", start.elapsed().as_millis());
                continue;
            }
            Err(_) => {
                info!("Held for >5s");
            }
        }

        // Still held? Long press, wait for release
        btn.wait_for_release().await;
        info!("Long press: {} ms", start.elapsed().as_millis());
    }
}

async fn simple<'d>(_led: Peri<'d, impl gpio::Pin>, _btn: Peri<'d, impl gpio::Pin>) {
    // Create an output for the LED using borrowed pin.
    let mut led = Output::new(_led, Level::Low);

    // Create an input for the button using borrowed pin, configured with pull-up resistor.
    let button = Input::new(_btn, Pull::Up);

    // Loop forever, set LED state based on button state.
    loop {
        if button.is_high() {
            led.set_high();
        } else {
            led.set_low();
        }
    }
}

#[embassy_executor::main]
async fn main(_spawner: Spawner) {
    // Initialize the HAL and obtain struct of all peripherals.
    let p = embassy_rp::init(Default::default());

    // Take ownership of specific pins. These are unique resources.
    let mut led = p.PIN_22;
    let mut btn = p.PIN_21;

    // Allow the tasks to borrow the pins without taking ownership.
    if RUN_DEBOUNCED {
        debounce(led.reborrow(), btn.reborrow()).await;
    } else {
        simple(led.reborrow(), btn.reborrow()).await;
    }
}
