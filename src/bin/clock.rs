// Targeting a micro-controller: no standard library (no heap, OS, files).
#![no_std]
// No normal `fn main`; Embassy provides the async entry point via a macro.
#![no_main]

use defmt::*;
use embassy_executor::Spawner;
use embassy_rp::clocks;
use embassy_time::Timer;
use {defmt_rtt as _, panic_probe as _};

// *************************************************************************************************
// Set a GPOUT (general-purpose clock output) to approximate a target frequency.
//
// Parameters:
// - `gpout`: the output clock peripheral (e.g., tied to a GPIO pin).
// - `target_hz`: the desired output frequency in Hz.
//
// Returns:
// - The actual frequency achieved after configuring the output.
//
// Notes:
// - RP2040 lets you output a divided version of either CLK_SYS or CLK_REF.
// - Division is done using a 16.8 fixed-point divider (16-bit integer, 8-bit fraction).
// - This function computes the best divider and source to match the target frequency
//   and configures the GPOUT accordingly.
// *************************************************************************************************
pub fn set_gpout_to_freq<T>(gpout: &clocks::Gpout<'_, T>, target_hz: u32) -> u32
where
    T: clocks::GpoutPin,
{
    // 16.8 fixed-point constants
    const ONE_16_8: u64 = 0x100; // Represents 1.0 in 16.8 fixed-point
    const MAX_16_8: u64 = 0x00FF_FFFF; // Max divider (~65535.996)

    // ---------------------------------------------------------------------------------------------
    // Inner helper: Compute the divider for a given source frequency and target frequency.
    //
    // Returns:
    // - Integer divider
    // - Fractional divider
    // - Actual resulting frequency
    //
    // Notes:
    // - n256 is the divider in 16.8 fixed-point format.
    // - We clamp it to valid hardware limits.
    // ---------------------------------------------------------------------------------------------
    #[inline]
    fn compute(src_hz: u32, target_hz: u32) -> (u32, u8, u32) {
        if target_hz == 0 {
            return (1, 0, src_hz);
        }
        // n256 ≈ round(src/target * 0x100)
        let mut n256 = ((src_hz as u64) * 0x100 + (target_hz as u64) / 2) / (target_hz as u64);
        n256 = n256.clamp(ONE_16_8, MAX_16_8);

        // compute integer and fractional parts
        let int_div: u32 = (n256 >> 8) as u32;
        let frac_div: u8 = (n256 & 0xFF) as u8;
        let actual_hz: u32 = ((src_hz as u64) * 0x100 / n256) as u32;

        (int_div, frac_div, actual_hz)
    }

    // Get the system and reference clock frequencies.
    let sys_hz = clocks::clk_sys_freq();
    let ref_hz = clocks::clk_ref_freq();

    // Compute best dividers for both sources.
    let candidates = [
        (clocks::GpoutSrc::Sys, compute(sys_hz, target_hz)),
        (clocks::GpoutSrc::Ref, compute(ref_hz, target_hz)),
    ];

    // Choose the candidate with the closest actual frequency to the target.
    let (src, (int_div, frac_div, actual_hz)) = candidates
        .into_iter()
        .min_by_key(|&(_, (_, _, actual))| actual.abs_diff(target_hz))
        .unwrap();

    // Apply the divider and source to the output.
    gpout.set_div(int_div, frac_div);
    gpout.set_src(src);
    gpout.enable();

    actual_hz
}

// Embassy async entry point; `Spawner` can start additional tasks.
#[embassy_executor::main]
async fn main(_spawner: Spawner) {
    // Initialize the HAL and obtain struct of all peripherals.
    let p = embassy_rp::init(Default::default());

    // Create a GPOUT peripheral tied to a GPIO pin.
    let gpout3 = clocks::Gpout::new(p.PIN_21);

    // Target frequency 100 kHz.
    let want = 100_000;

    // Configure the GPOUT to output the closest frequency to the target.
    let got = set_gpout_to_freq(&gpout3, want);

    // Log the requested and achieved frequencies.
    info!(
        "Requested {} Hz, achieved {} Hz ({} Hz reported)",
        want,
        got,
        gpout3.get_freq()
    );

    // Run forever to keep the program alive.
    loop {
        Timer::after_secs(2).await;
    }
}
