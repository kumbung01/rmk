# Dongle renderer

A custom RMK renderer for a split keyboard's dongle with a 128x64 SH1106 OLED.

![Status strip above a spinning rocket that speeds up with typing](preview.gif)

*Rendered on a PC by this crate's code, one frame every 33 ms.*

The top of the screen shows the held modifiers (Ctrl, Alt, GUI, Shift), the active layer, the battery level of each half, and Caps Lock and Num Lock. The rocket speeds up with your typing speed.

To keep drawing from delaying key reports, the renderer:

- draws the frame in 64-byte blocks and yields before each one
- skips the status strip when nothing in it changed
- writes whole bytes instead of single pixels
- sends only the changed part of each row

## Usage

The renderer needs RMK's `split` feature and its own display driver, so register it as a processor instead of setting `renderer` in `keyboard.toml`. `i2c` is any async I2C bus:

```rust
let display = PartialSh1106::new(OledI2c::new(i2c));
let interval = Duration::from_millis(33);
DisplayProcessor::with_renderer(display, DongleRenderer::default())
    .with_render_interval(interval)
    .with_min_render_interval(interval)
```
