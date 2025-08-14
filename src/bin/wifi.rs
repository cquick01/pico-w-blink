// Targeting a micro-controller: no standard library (no heap, OS, files).
#![no_std]
// No normal `fn main`; Embassy provides the async entry point via a macro.
#![no_main]

use cyw43_pio::{PioSpi, DEFAULT_CLOCK_DIVIDER};
use defmt::*;
use embassy_executor::Spawner;
use embassy_rp::bind_interrupts;
use embassy_rp::gpio::{Level, Output};
use embassy_rp::peripherals::{DMA_CH0, PIN_23, PIN_24, PIN_25, PIN_29, PIO0};
use embassy_rp::pio::{InterruptHandler, Pio};
use embassy_rp::Peri;
use embassy_time::{Duration, Timer};
use static_cell::StaticCell;
use {defmt_rtt as _, panic_probe as _};

// *************************************************************************************************
// Bind the interrupt vector for PIO0 to the appropriate Embassy IRQ handler.
// Required for handling async events from the PIO-based SPI peripheral.
// *************************************************************************************************
bind_interrupts!(struct Irqs {
    PIO0_IRQ_0 => InterruptHandler<PIO0>;
});

// *************************************************************************************************
// Embassy task for running the CYW43 firmware loop.
// This handles Wi-Fi communication internally and must run for the Wi-Fi chip to function.
// *************************************************************************************************
#[embassy_executor::task]
async fn cyw43_task(
    runner: cyw43::Runner<'static, Output<'static>, PioSpi<'static, PIO0, 0, DMA_CH0>>,
) -> ! {
    runner.run().await
}

// *************************************************************************************************
// Initializes the CYW43 Wi-Fi chip using PIO-based SPI and returns a `cyw43::Control` object
// that can be used to control GPIOs and manage Wi-Fi settings.
//
// This function:
// - Sets up the power and chip-select pins
// - Loads firmware and CLM blobs
// - Spawns the internal runner task
// - Enables power-save mode
//
// Inputs are moved in; `initialize_wifi` takes ownership of the required peripherals.
// *************************************************************************************************
async fn initialize_wifi(
    spawner: Spawner,
    pin23: Peri<'static, PIN_23>, // CYW43 power pin
    pin24: Peri<'static, PIN_24>, // SPI data pin
    pin25: Peri<'static, PIN_25>, // SPI chip-select pin
    pin29: Peri<'static, PIN_29>, // SPI clock pin
    pio0: Peri<'static, PIO0>,
    dma: Peri<'static, DMA_CH0>,
) -> cyw43::Control<'static> {
    // Firmware and CLM data are baked into the binary
    let fw = include_bytes!("../../cyw43-firmware/43439A0.bin");
    let clm = include_bytes!("../../cyw43-firmware/43439A0_clm.bin");

    // Set up CYW43 control pins
    let pwr = Output::new(pin23, Level::Low);
    let cs = Output::new(pin25, Level::High); // active low

    // Initialize the PIO block for SPI operations
    let mut pio = Pio::new(pio0, Irqs);
    let spi = PioSpi::new(
        &mut pio.common,
        pio.sm0,
        DEFAULT_CLOCK_DIVIDER,
        pio.irq0,
        cs,
        pin24,
        pin29,
        dma,
    );

    // Allocate a persistent state for the CYW43 driver
    static STATE: StaticCell<cyw43::State> = StaticCell::new();
    let state = STATE.init(cyw43::State::new());

    // Start the Wi-Fi driver and obtain the control interface.
    let (_net_device, mut control, runner) = cyw43::new(state, pwr, spi, fw).await;

    // Spawn the internal background task that drives the chip.
    unwrap!(spawner.spawn(cyw43_task(runner)));

    // Initialize the chip and apply the CLM blob (for region-specific RF settings).
    control.init(clm).await;

    // Optionally set the power management mode to save power.
    control
        .set_power_management(cyw43::PowerManagementMode::PowerSave)
        .await;

    // Return the control interface for further operations.
    control
}

// *************************************************************************************************
// Blink the onboard CYW43-controlled LED using its GPIO line (index 0).
// *************************************************************************************************
async fn blink_wifi_led(control: &mut cyw43::Control<'static>) {
    let delay = Duration::from_millis(200);
    loop {
        control.gpio_set(0, true).await;
        Timer::after(delay).await;

        control.gpio_set(0, false).await;
        Timer::after(delay).await;
    }
}

// Embassy async entry point.
#[embassy_executor::main]
async fn main(spawner: Spawner) {
    // Initialize HAL and destructure required peripherals
    let embassy_rp::Peripherals {
        PIN_23,
        PIN_24,
        PIN_25,
        PIN_29,
        PIO0,
        DMA_CH0,
        ..
    } = embassy_rp::init(Default::default());

    // Set up the CYW43 Wi-Fi chip and obtain the control interface.
    let mut control = initialize_wifi(spawner, PIN_23, PIN_24, PIN_25, PIN_29, PIO0, DMA_CH0).await;

    // Start blinking the onboard LED controlled by the Wi-Fi chip.
    blink_wifi_led(&mut control).await;
}
