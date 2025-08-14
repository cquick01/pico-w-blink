// CLK_SYS = 125 MHz
// CLK_REF = 12 MHz

#![no_std]
#![no_main]

use defmt::*;
use embassy_executor::Spawner;
use embassy_rp::clocks;
use embassy_time::Timer;
use {defmt_rtt as _, panic_probe as _};

pub fn set_gpout_to_freq<T>(gpout: &clocks::Gpout<'_, T>, target_hz: u32) -> u32
where
    T: clocks::GpoutPin,
{
    // 16.8 fixed-point constants
    const ONE_16_8: u64 = 0x100; // 1.0
    const MAX_16_8: u64 = 0x00FF_FFFF; // 65535 + 255/256

    #[inline]
    fn compute(src_hz: u32, target_hz: u32) -> (u32, u8, u32) {
        if target_hz == 0 {
            return (1, 0, src_hz);
        }
        // n256 ≈ round(src/target * 0x100)
        let mut n256 = ((src_hz as u64) * 0x100 + (target_hz as u64) / 2) / (target_hz as u64);
        // clamp to [1.0, max] in 16.8
        n256 = n256.clamp(ONE_16_8, MAX_16_8);

        let int_div: u32 = (n256 >> 8) as u32;
        let frac_div: u8 = (n256 & 0xFF) as u8;
        let actual_hz: u32 = ((src_hz as u64) * 0x100 / n256) as u32;
        (int_div, frac_div, actual_hz)
    }

    let sys_hz = clocks::clk_sys_freq();
    let ref_hz = clocks::clk_ref_freq();

    // Evaluate both sources and pick the smaller absolute error.
    let candidates = [
        (clocks::GpoutSrc::Sys, compute(sys_hz, target_hz)),
        (clocks::GpoutSrc::Ref, compute(ref_hz, target_hz)),
    ];

    let (src, (int_div, frac_div, actual_hz)) = candidates
        .into_iter()
        .min_by_key(|&(_, (_, _, actual))| actual.abs_diff(target_hz))
        .unwrap();

    gpout.set_div(int_div, frac_div);
    gpout.set_src(src);
    gpout.enable();

    actual_hz
}

#[embassy_executor::main]
async fn main(_spawner: Spawner) {
    let p = embassy_rp::init(Default::default());
    let gpout3 = clocks::Gpout::new(p.PIN_21);

    let want = 100_000;

    let got = set_gpout_to_freq(&gpout3, want);

    info!(
        "Requested {} Hz, achieved {} Hz ({} Hz reported)",
        want,
        got,
        gpout3.get_freq()
    );

    // run forever
    loop {
        Timer::after_secs(2).await;
    }
}
