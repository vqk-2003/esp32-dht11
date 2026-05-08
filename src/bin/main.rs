#![no_std]
#![no_main]
#![deny(
    clippy::mem_forget,
    reason = "mem::forget is generally not safe to do with esp_hal types, especially those \
    holding buffers for the duration of a data transfer."
)]
#![deny(clippy::large_stack_frames)]

use bitvec::prelude::*;
use defmt::info;
use esp_backtrace as _;
use esp_hal::clock::CpuClock;
use esp_hal::delay::Delay;
use esp_hal::gpio::{DriveMode, Input, InputConfig, Level, Output, OutputConfig, Pull};
use esp_hal::main;
use esp_hal::time::{Duration, Instant};
use esp_println as _;

// This creates a default app-descriptor required by the esp-idf bootloader.
// For more information see: <https://docs.espressif.com/projects/esp-idf/en/stable/esp32/api-reference/system/app_image_format.html#application-description>
esp_bootloader_esp_idf::esp_app_desc!();

#[allow(
    clippy::large_stack_frames,
    reason = "it's not unusual to allocate larger buffers etc. in main"
)]
#[main]
fn main() -> ! {
    // generator version: 1.2.0

    let config = esp_hal::Config::default().with_cpu_clock(CpuClock::max());
    let peripherals = esp_hal::init(config);

    let mut tx = Output::new(
        peripherals.GPIO0,
        Level::High,
        OutputConfig::default()
            .with_pull(Pull::None)
            .with_drive_mode(DriveMode::OpenDrain),
    );

    let rx = Input::new(
        peripherals.GPIO1,
        InputConfig::default().with_pull(Pull::None),
    );

    let delay = Delay::new();

    let mut stage = Stage::Idle;
    let mut data = [0u8; 5];

    loop {
        delay.delay_millis(2000);

        loop {
            let bits = data.view_bits_mut::<Msb0>();
            match stage {
                Stage::Idle => {
                    info!("Start");
                    tx.set_low();
                    delay.delay_millis(18);
                    tx.set_high();
                    delay.delay_micros(10);
                    stage = Stage::Start;
                }
                Stage::Start => {
                    while rx.is_high() {}
                    info!("Device acked");
                    // Add 10us to make sure the signal is stable
                    delay.delay_micros(90);
                    while rx.is_high() {}
                    stage = Stage::Data(0);
                }
                Stage::Data(n) if n < MAX_BITS => {
                    let start_time = Instant::now();
                    // Add 10us to make sure the signal is stable
                    delay.delay_micros(60);
                    while rx.is_high() {}
                    *bits.get_mut(n).unwrap() = if start_time.elapsed() < Duration::from_micros(100)
                    {
                        false
                    } else {
                        true
                    };
                    stage = Stage::Data(n + 1);
                }
                Stage::Data(_) => {
                    info!("Finished");
                    stage = Stage::Idle;
                    break;
                }
            }
        }
        info!("{:?}", data);
    }

    // for inspiration have a look at the examples at https://github.com/esp-rs/esp-hal/tree/esp-hal-v1.0.0/examples
}

const MAX_BITS: usize = 40;

enum Stage {
    Idle,
    Start,
    // 1 <= value <= 40
    Data(usize),
}
