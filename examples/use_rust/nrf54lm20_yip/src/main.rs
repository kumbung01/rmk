#![no_std]
#![no_main]

use defmt_rtt as _;
use embassy_executor::Spawner;
use embassy_nrf::bind_interrupts;
use embassy_nrf::gpio::{Input, Pull};
use embassy_nrf::interrupt::{InterruptExt, Priority};
use embassy_nrf::saadc::{self, Saadc};
use embassy_time::Duration;
use panic_probe as _;
use rmk::core_traits::Runnable;
use rmk::debounce::default_debouncer::DefaultDebouncer;
use rmk::event::publish_event_async;
use rmk::input_device::InputDevice;
use rmk::input_device::adc::{AnalogEventType, NrfAdc, NrfAdcEvent};
use rmk::input_device::battery::BatteryProcessor;
use rmk::matrix::direct_pin::DirectPinMatrix;
use yip::ppi_channels;

const PERIPHERAL_ID: u8 = 1;

bind_interrupts!(struct Irqs {
    EGU10 => yip::peripheral::YipInterruptHandler;
    SAADC => saadc::InterruptHandler;
    GPIOTE20_0 => embassy_nrf::gpio::InterruptHandler<embassy_nrf::peripherals::P1_26>;
});

#[embassy_executor::main]
async fn main(_spawner: Spawner) {
    let mut config = embassy_nrf::config::Config::default();
    config.hfclk_source = embassy_nrf::config::HfclkSource::ExternalXtal;
    config.lfclk_source = embassy_nrf::config::LfclkSource::ExternalXtal;
    let p = embassy_nrf::init(config);

    let init = move |id, config| {
        yip::init_peripheral(
            p.RADIO,
            p.TIMER10,
            p.GRTC_CH0,
            ppi_channels![
                p.PPI10_CH0,
                p.PPI10_CH1,
                p.PPI10_CH2,
                p.PPI10_CH3,
                p.PPI10_CH4,
                p.PPI10_CH5,
                p.PPI10_CH6,
                p.PPI10_CH7,
                p.PPI10_CH8,
                p.PPI10_CH9,
                p.PPI10_CH10,
            ],
            ppi_channels![p.PPI20_CH0],
            (p.PPIB21_CH0, p.PPIB11_CH0),
            [
                core::convert::Into::into(p.PPI10_GROUP0),
                core::convert::Into::into(p.PPI10_GROUP1),
                core::convert::Into::into(p.PPI10_GROUP2),
                core::convert::Into::into(p.PPI10_GROUP3),
            ],
            Irqs,
            id,
            config,
        )
    };

    // Peripheral 1 local (2, 1) is J in the existing Sofle central's base layer.
    let mut matrix = DirectPinMatrix::<_, _, 1, 1, 1, 2, 1>::new(
        [[Some(Input::new_async(p.P1_26, Irqs, Pull::Up))]],
        DefaultDebouncer::new(),
        true,
    );

    embassy_nrf::interrupt::SAADC.set_priority(Priority::P3);
    let adc = Saadc::new(
        p.SAADC,
        Irqs,
        saadc::Config::default(),
        [saadc::ChannelConfig::single_ended(saadc::VddInput)],
    );
    adc.calibrate().await;
    let mut adc_device = NrfAdc::new(adc, [AnalogEventType::Battery], [0], Duration::from_secs(30), None);
    // VDD is measured directly; a battery before a regulator needs its own ADC divider.
    let mut battery_processor = const { BatteryProcessor::new(1, 1) };
    defmt::info!(
        "RMK nRF54LM20A DK: peripheral id={} Button 1=P1.26 -> key (2,1)",
        PERIPHERAL_ID
    );

    embassy_futures::join::join4(
        // DK-only link address shared with dk-timing; differs from the real dongle.
        rmk_yip::run_peripheral_with_config(
            init,
            PERIPHERAL_ID,
            yip::Config::new()
                .set_base0([0x54, 0x44, 0x4B, 0x31])
                .set_base1([0x54, 0x44, 0x4B, 0x32])
                .set_addr_prefixes([0xE1, 0xC2, 0xC3, 0xC4, 0xC5, 0xC6, 0xC7, 0xC8]),
        ),
        battery_processor.run(),
        async {
            loop {
                if let NrfAdcEvent::Battery(event) = adc_device.read_event().await {
                    defmt::info!("BATTERY VDD {} mV", event.0);
                    publish_event_async(event).await;
                }
            }
        },
        async {
            loop {
                let event = matrix.read_event().await;
                defmt::info!("BUTTON1 {:?}", event);
                publish_event_async(event).await;
            }
        },
    )
    .await;
}
