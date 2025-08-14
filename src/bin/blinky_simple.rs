#![no_std]
#![no_main]

use embassy_executor::Spawner;
use embassy_futures::join::join;
use embassy_rp::gpio::{Level, Output};
use embassy_time::Duration;
use embassy_time::Timer;
use {defmt_rtt as _, panic_probe as _};

async fn blink_led(mut pin: Output<'static>) {
    let delay = Duration::from_millis(200);
    loop {
        pin.toggle();
        Timer::after(delay).await;
    }
}

#[embassy_executor::main]
async fn main(_spawner: Spawner) {
    let embassy_rp::Peripherals { PIN_21, PIN_22, .. } = embassy_rp::init(Default::default());

    join(
        blink_led(Output::new(PIN_21, Level::High)),
        blink_led(Output::new(PIN_22, Level::Low)),
    )
    .await;
}
