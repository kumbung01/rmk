# Dongle renderer

A custom RMK renderer for a split keyboard's dongle with a 128x64 SH1106 OLED.

![Status strip above a retro rocket that speeds up with typing](preview.gif)

*Rendered on a PC by this crate's code, one frame every 33 ms.*

The top of the screen shows the held modifiers (Ctrl, Alt, GUI, Shift), the active layer, the battery level of each half, and Caps Lock and Num Lock. The ship speeds up and its flame grows with your typing speed.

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

## Change the ship

The default is the retro rocket. To build with the fighter instead, turn on the `fighter` feature:

```toml
dongle_renderer = { path = "../dongle_renderer", features = ["fighter"] }
```

![The same screen with a fighter](preview-fighter.gif)

Each ship is a 40x24 text file in `ships/`, so you can also edit one. `#` is a lit pixel, `0` to `2` are lights that go dark in turn, and `@` is where the flame starts.
