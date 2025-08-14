#![no_std]
#![no_main]

use embassy_executor::Spawner;
// use embassy_futures::join::join;
use embassy_rp::gpio;
use embassy_rp::gpio::{Level, Output};
use embassy_rp::Peri;
use embassy_time::Timer;
use {defmt_rtt as _, panic_probe as _};

pub async fn blink_n<'d>(pin: Peri<'d, impl gpio::Pin>, times: u32, delay_ms: u64) {
    let mut out = Output::new(pin, Level::Low);
    for _ in 0..times {
        out.toggle();
        Timer::after_millis(delay_ms).await;
    }
}

#[embassy_executor::main]
async fn main(_spawner: Spawner) {
    let p = embassy_rp::init(Default::default());
    let mut pin21 = p.PIN_21;
    let mut pin22 = p.PIN_22;

    loop {
        blink_n(pin21.reborrow(), 5, 200).await;
        blink_n(pin22.reborrow(), 5, 200).await;
    }
}
