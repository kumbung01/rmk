#![no_main]
#![no_std]

// Example radio addresses: choose your own. They must be the same in all three binaries and differ from every other YIP keyboard nearby.
#[rmk_yip::base0(0xE7, 0xE7, 0xE7, 0xE7)]
#[rmk_yip::base1(0xC2, 0xC2, 0xC2, 0xC2)]
#[rmk_yip::prefix(0xE7, 0xC2, 0xC3, 0xC4, 0xC5, 0xC6, 0xC7, 0xC8)]
#[rmk_yip::central]
mod keyboard_central {
    #[register_processor]
    fn dongle_oled() -> impl rmk::core_traits::Runnable {
        use dongle_renderer::{DongleRenderer, OledI2c, PartialSh1106};
        use embassy_nrf::bind_interrupts;
        use embassy_nrf::peripherals::TWISPI0;
        use embassy_nrf::twim::{self, Twim};
        use embassy_time::Duration;
        use rmk::display::DisplayProcessor;

        bind_interrupts!(struct DisplayIrqs {
            TWISPI0 => twim::InterruptHandler<TWISPI0>;
        });
        // The nice!nano dongle's OLED: SDA on P0.20, SCL on P0.17.
        static I2C_BUFFER: static_cell::StaticCell<[u8; 256]> = static_cell::StaticCell::new();
        let mut config = twim::Config::default();
        config.frequency = twim::Frequency::K400;
        let i2c = Twim::new(
            p.TWISPI0,
            p.P0_20,
            p.P0_17,
            DisplayIrqs,
            I2C_BUFFER.init([0; 256]),
            config,
        );
        let display = PartialSh1106::new(OledI2c::new(i2c));
        let interval = Duration::from_millis(33);
        DisplayProcessor::with_renderer(display, DongleRenderer::default())
            .with_render_interval(interval)
            .with_min_render_interval(interval)
    }
}
