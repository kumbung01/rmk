# nRF54LM20A DK RMK YIP peripheral

Peripheral ID **1**. Button 1 (**P1.26**, active low) sends RMK key press and
release events at local matrix position **(2, 1)**. With the existing
eyelash-sofle central's base keymap this is **J** (central position **(2, 8)**).

The RMK `display` feature matches the central's `SplitMessage` wire format.
Keep it enabled even without a local display: it changes the message tags for
WPM, modifiers, sleep, battery status, and wake notifications.

Uses the local YIP and Embassy checkouts. YIP measures the GRTC/TIMER ratio
synchronously at initialization over 500 ms; fractional timestamps are retained.
RTT logs show RMK button events, battery voltage, link transitions, and complete
split messages with the peripheral ID. YIP radio logging is disabled.
Central sleep requests stop the radio and enter System OFF when the target's
USB VBUS is absent. Button 1 (P1.26, low-level SENSE) wakes the chip through a
reset; the peripheral sends `Wake(SystemOff)` after reconnecting. With target
USB connected, sleep only stops the radio and a button event resumes it with
`Wake(SystemOnSleep)`. Initial power-on and other resets send `Wake(Boot)` and
`Wake(Reset)` respectively.

Before System OFF, the firmware stops SAADC, GRTC (including Embassy timer
alarms), and HFXO. The 30-second battery timer cannot wake it from System OFF.
In ordinary System ON sleep, Embassy's GRTC keeps time and wakes the CPU for
scheduled timers. With a debugger attached, System OFF can be emulated;
disconnect the debugger to check actual sleep and GPIO wake behavior.

SAADC samples internal VDD at startup and every 30 seconds, logs its millivolts,
and feeds RMK's battery processor so the central receives a battery level.
The divider ratio is 1:1. On a USB-powered DK this is the MCU supply voltage;
RMK's 3.6-4.2 V battery curve reports 0% below 3.6 V. To measure a battery before
a regulator, use an external ADC input and the actual voltage-divider ratio.

```powershell
Set-Location C:\git\rust\rmk\examples\use_rust\nrf54lm20_yip
cargo build --release --locked
rust-objcopy -O ihex target\thumbv8m.main-none-eabihf\release\rmk-nrf54lm20-yip-peripheral target\rmk-nrf54lm20-yip-peripheral-id1.hex
```

Flash and display RTT logs on the currently used DK probe:

```powershell
Set-Location C:\git\rust\rmk\examples\use_rust\nrf54lm20_yip
cargo run --release --locked
```

Always disable double buffering when flashing nRF54 in this workspace,
regardless of the probe-rs version. The Cargo runner includes
`--disable-double-buffering --verify`; include both options in manual
`probe-rs run` and `probe-rs download` commands as well. Earlier successful
verification runs with double buffering do not override this requirement.
`probe-rs attach` does not flash and does not need this option.
