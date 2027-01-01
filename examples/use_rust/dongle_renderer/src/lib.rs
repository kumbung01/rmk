#![no_std]

//! Compact keyboard status and a spaceship that flies faster with WPM.

use core::convert::Infallible;
use core::ops::Range;

use display_interface::{AsyncWriteOnlyDataCommand, DataFormat, DisplayError};
use embedded_graphics::pixelcolor::PixelColor;
use embedded_graphics::pixelcolor::raw::RawU8;
use embedded_graphics::prelude::*;
use embedded_hal_async::i2c::I2c;
use oled_async::display::DisplayVariant;
use oled_async::displays::sh1106::Sh1106_128_64;
use rmk::display::{DisplayDriver, DisplayRenderer, RenderContext};
use rmk::types::battery::{BatteryStatus, ChargeState};
use rmk::types::modifier::ModifierCombination;

/// Eight vertical pixels, top pixel in the lowest bit, as the SH1106 stores them.
/// Drawing one as a single "pixel" of a 128x8 target copies a whole byte at once.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Column(u8);

impl PixelColor for Column {
    type Raw = RawU8;
}

const PAGE_BYTES: usize = 128;

/// I2C link to an OLED at the usual 0x3C address. It sends up to a whole page per
/// transfer, where `display_interface_i2c` splits data into 16-byte transfers.
pub struct OledI2c<I2C> {
    i2c: I2C,
    buffer: [u8; 1 + PAGE_BYTES],
}

impl<I2C: I2c> OledI2c<I2C> {
    pub fn new(i2c: I2C) -> Self {
        Self {
            i2c,
            buffer: [0; 1 + PAGE_BYTES],
        }
    }

    async fn write(&mut self, control: u8, bytes: DataFormat<'_>) -> Result<(), DisplayError> {
        let DataFormat::U8(bytes) = bytes else {
            return Err(DisplayError::DataFormatNotImplemented);
        };
        self.buffer[0] = control;
        for chunk in bytes.chunks(PAGE_BYTES) {
            self.buffer[1..=chunk.len()].copy_from_slice(chunk);
            self.i2c
                .write(0x3C, &self.buffer[..=chunk.len()])
                .await
                .map_err(|_| DisplayError::BusWriteError)?;
        }
        Ok(())
    }
}

impl<I2C: I2c> AsyncWriteOnlyDataCommand for OledI2c<I2C> {
    async fn send_commands(&mut self, commands: DataFormat<'_>) -> Result<(), DisplayError> {
        self.write(0x00, commands).await
    }

    async fn send_data(&mut self, data: DataFormat<'_>) -> Result<(), DisplayError> {
        self.write(0x40, data).await
    }
}

/// Reversed, so the first changed column sets both ends.
#[allow(clippy::reversed_empty_ranges)]
const UNCHANGED: Range<usize> = PAGE_BYTES..0;

/// SH1106 driver that transmits only the changed column span of each 8-pixel page.
///
/// A byte counts as changed when a draw alters it, so a renderer that clears and
/// redraws the panel transmits everything it lights.
pub struct PartialSh1106<DI> {
    interface: DI,
    bytes: [u8; 8 * PAGE_BYTES],
    /// First to last changed column of each page.
    changed: [Range<usize>; 8],
    initialized: bool,
}

impl<DI: AsyncWriteOnlyDataCommand> PartialSh1106<DI> {
    pub fn new(interface: DI) -> Self {
        Self {
            interface,
            bytes: [0; 8 * PAGE_BYTES],
            changed: [UNCHANGED; 8],
            initialized: false,
        }
    }

    async fn flush_changed(&mut self) -> Result<(), DisplayError> {
        if !self.initialized {
            Sh1106_128_64::init_column_mode(&mut self.interface).await?;
            // Column 0 at the left and row 0 at the top.
            self.interface.send_commands(DataFormat::U8(&[0xA1, 0xC8])).await?;
            self.initialized = true;
            self.changed.fill(0..PAGE_BYTES);
        }
        for (page, changed) in self.changed.iter_mut().enumerate() {
            if changed.start >= changed.end {
                continue;
            }
            // The panel shows RAM columns 2..130.
            let column = changed.start as u8 + 2;
            let position = [0xB0 | page as u8, column & 0xF, 0x10 | column >> 4];
            self.interface.send_commands(DataFormat::U8(&position)).await?;
            let bytes = &self.bytes[page * PAGE_BYTES..][changed.clone()];
            self.interface.send_data(DataFormat::U8(bytes)).await?;
            *changed = UNCHANGED;
        }
        Ok(())
    }
}

impl<DI> OriginDimensions for PartialSh1106<DI> {
    fn size(&self) -> Size {
        Size::new(128, 8)
    }
}

impl<DI> DrawTarget for PartialSh1106<DI> {
    type Color = Column;
    type Error = Infallible;

    fn draw_iter<I: IntoIterator<Item = Pixel<Column>>>(&mut self, pixels: I) -> Result<(), Self::Error> {
        for Pixel(point, Column(bits)) in pixels {
            if !(0..128).contains(&point.x) || !(0..8).contains(&point.y) {
                continue;
            }
            let (column, page) = (point.x as usize, point.y as usize);
            let byte = &mut self.bytes[page * PAGE_BYTES + column];
            if *byte != bits {
                *byte = bits;
                let changed = &mut self.changed[page];
                *changed = changed.start.min(column)..changed.end.max(column + 1);
            }
        }
        Ok(())
    }
}

impl<DI: AsyncWriteOnlyDataCommand> DisplayDriver for PartialSh1106<DI> {
    async fn init(&mut self) {
        self.initialized = false;
    }

    async fn flush(&mut self) {
        // A failed page stays marked as changed and is retried next frame.
        self.flush_changed().await.ok();
    }
}

mod glyphs;

struct Glyph {
    advance: usize,
    offset: isize,
    columns: &'static [u16],
}

const BLOCK_BYTES: usize = 64;
const FRAME_BLOCKS: usize = 1024 / BLOCK_BYTES;
/// The top three pages hold the status strip.
const STATUS_BLOCKS: usize = 3 * 128 / BLOCK_BYTES;

struct Block {
    left: usize,
    top: usize,
    bytes: [u8; BLOCK_BYTES],
}

impl Block {
    // Project vertical bits into the current eight rows.
    fn column(&mut self, x: usize, y: usize, bits: u16, clear: bool) {
        let mask = if self.top >= y {
            bits.checked_shr((self.top - y) as u32).unwrap_or(0)
        } else {
            bits.checked_shl((y - self.top) as u32).unwrap_or(0)
        } as u8;
        if let Some(byte) = self.bytes.get_mut(x.wrapping_sub(self.left)) {
            if clear {
                *byte &= !mask;
            } else {
                *byte |= mask;
            }
        }
    }

    fn text(&mut self, mut x: usize, y: usize, text: &[u8], font: fn(u8) -> Glyph, inverted: bool) {
        for &ch in text {
            let glyph = font(ch);
            for (i, &bits) in glyph.columns.iter().enumerate() {
                if let Some(col) = (x + i).checked_add_signed(glyph.offset) {
                    self.column(col, y, bits, inverted);
                }
            }
            x += glyph.advance;
        }
    }
}

fn number(value: u8, percent: bool, bytes: &mut [u8; 4]) -> &[u8] {
    let end = if percent {
        bytes[3] = b'%';
        3
    } else {
        4
    };
    let mut start = end;
    let mut value = value;
    loop {
        start -= 1;
        bytes[start] = b'0' + value % 10;
        value /= 10;
        if value == 0 {
            break;
        }
    }
    &bytes[start..]
}

/// Columns of a ship frame, including the room for its flame.
const SHIP_WIDTH: usize = 64;
/// Per frame, the columns of each of the three pages the ship spans.
const SHIPS: &[u8; 4 * 32 * 3 * SHIP_WIDTH] = include_bytes!(concat!(env!("OUT_DIR"), "/ships.bin"));
const STARS: [(usize, usize); 10] = [
    (7, 24),
    (38, 33),
    (72, 26),
    (101, 29),
    (122, 48),
    (17, 56),
    (56, 60),
    (89, 53),
    (110, 61),
    (44, 44),
];

/// Everything the status strip is drawn from.
#[derive(PartialEq)]
struct Status {
    sleeping: bool,
    modifiers: ModifierCombination,
    layer: u8,
    batteries: [Option<BatteryStatus>; 2],
    caps_lock: bool,
    num_lock: bool,
}

impl Status {
    fn new(ctx: &RenderContext) -> Self {
        Self {
            sleeping: ctx.sleeping,
            modifiers: ctx.modifiers,
            layer: ctx.layer,
            batteries: core::array::from_fn(|id| {
                ctx.peripheral_batteries
                    .get(id)
                    .map(|b| b.0)
                    .filter(|_| ctx.peripherals_connected[id])
            }),
            caps_lock: ctx.caps_lock,
            num_lock: ctx.num_lock,
        }
    }
}

#[derive(Default)]
pub struct DongleRenderer {
    /// The status strip the display's framebuffer holds.
    drawn_status: Option<Status>,
    last_tick: Option<u64>,
    travel: u64,
    motion_wpm: u64,
}

impl DongleRenderer {
    fn advance(&mut self, ctx: &RenderContext, now_ms: u64) {
        if ctx.sleeping {
            self.last_tick = None;
            return;
        }
        let tick = now_ms / 33;
        let mut steps = tick - self.last_tick.replace(tick).unwrap_or(tick);
        let target = u64::from(ctx.wpm.min(160));
        while steps > 0 && self.motion_wpm != target {
            if self.motion_wpm < target {
                self.motion_wpm += 1;
            } else {
                self.motion_wpm -= 1;
            }
            self.travel += 33 * (10 + self.motion_wpm);
            steps -= 1;
        }
        self.travel += steps * 33 * (10 + self.motion_wpm);
    }

    fn draw_block<D: DrawTarget<Color = Column>>(&mut self, status: &Status, target: &mut D, index: usize) {
        let offset = index * BLOCK_BYTES;
        let row = offset / 128;
        let left_edge = offset % 128;
        let mut page = Block {
            left: left_edge,
            top: row * 8,
            bytes: [0; BLOCK_BYTES],
        };
        if !status.sleeping && row < 3 {
            if row < 2 {
                for (i, mask) in [0x11, 0x44, 0x88, 0x22].into_iter().enumerate() {
                    let ch = b"CAGS"[i];
                    let active = status.modifiers.into_bits() & mask != 0;
                    if active {
                        for x in i * 13..i * 13 + 12 {
                            page.column(x, 0, 0x1fff, false);
                        }
                    }
                    let x = i * 13 + (12 - glyphs::font_12(ch).advance) / 2;
                    page.text(x, 0, &[ch], glyphs::font_12, active);
                }
                let mut buf = [0; 4];
                let layer = number(status.layer, false, &mut buf);
                page.text(54, 0, layer, glyphs::font_12, false);
                for (battery, right) in status.batteries.into_iter().zip([98, 128]) {
                    let text = match battery {
                        Some(BatteryStatus::Available { level: Some(level), .. }) => number(level, true, &mut buf),
                        _ => b"--".as_slice(),
                    };
                    let charging = matches!(
                        battery,
                        Some(BatteryStatus::Available {
                            charge_state: ChargeState::Charging,
                            ..
                        })
                    );
                    let width: usize = text.iter().map(|&ch| glyphs::font_10(ch).advance).sum();
                    // "%" fills its last column, so charging text moves left to leave a box margin.
                    let x = right - width - usize::from(charging);
                    if charging {
                        for col in x - 1..right {
                            page.column(col, 0, 0x1fff, false);
                        }
                    }
                    page.text(x, 1, text, glyphs::font_10, charging);
                }
            }
            if status.caps_lock {
                page.text(2, 15, b"C", glyphs::font_10, false);
            }
            if status.num_lock {
                page.text(12, 15, b"N", glyphs::font_10, false);
            }
        }
        if !status.sleeping && row >= 3 {
            for (i, &(start, y)) in STARS.iter().enumerate() {
                if y / 8 != row {
                    continue;
                }
                let offset = (self.travel / (1000 * (2 + i as u64 % 3)) % 128) as usize;
                let x = (start + 128 - offset) % 128;
                for col in x.max(left_edge)..(x + 2 + self.motion_wpm as usize / 40).min(left_edge + BLOCK_BYTES) {
                    page.bytes[col - left_edge] |= 1 << (y % 8);
                }
            }
            let left = ((self.travel / 1000 + 40) % 196) as i32 - 68;
            let frame = ((self.motion_wpm / 50) * 32 + self.last_tick.unwrap_or(0) % 32) as usize;
            if (4..7).contains(&row) {
                let start = (frame * 3 + row - 4) * SHIP_WIDTH;
                for (col, &bits) in SHIPS[start..start + SHIP_WIDTH].iter().enumerate() {
                    let x = (left + col as i32) as usize;
                    if let Some(byte) = page.bytes.get_mut(x.wrapping_sub(left_edge)) {
                        *byte |= bits;
                    }
                }
            }
        }
        let columns = page.bytes.iter().enumerate();
        target
            .draw_iter(columns.map(|(x, &bits)| Pixel(Point::new((left_edge + x) as i32, row as i32), Column(bits))))
            .ok();
    }

    #[cfg(test)]
    fn render_at<D: DrawTarget<Color = Column>>(&mut self, ctx: &RenderContext, target: &mut D, ms: u64) {
        use core::future::Future;
        let mut task = core::pin::pin!(self.render_blocks(ctx, target, ms));
        let mut cx = core::task::Context::from_waker(core::task::Waker::noop());
        while task.as_mut().poll(&mut cx).is_pending() {}
    }

    async fn render_blocks<D: DrawTarget<Color = Column>>(&mut self, ctx: &RenderContext, target: &mut D, ms: u64) {
        self.advance(ctx, ms);
        let status = Status::new(ctx);
        let first = if self.drawn_status.as_ref() == Some(&status) {
            STATUS_BLOCKS
        } else {
            0
        };
        for index in first..FRAME_BLOCKS {
            // Input and USB tasks share this executor, so they only run between blocks.
            rmk::embassy_futures::yield_now().await;
            self.draw_block(&status, target, index);
        }
        self.drawn_status = Some(status);
    }
}

impl DisplayRenderer<Column> for DongleRenderer {
    async fn render<D: DrawTarget<Color = Column>>(&mut self, ctx: &RenderContext, target: &mut D) {
        self.render_blocks(ctx, target, embassy_time::Instant::now().as_millis())
            .await;
    }
}

#[cfg(test)]
mod tests {
    extern crate std;

    use super::*;

    /// SH1106 page-order framebuffer: one [`Column`] per byte.
    #[derive(Clone, Debug, PartialEq, Eq)]
    struct Framebuffer {
        bytes: [u8; 1024],
    }

    impl Default for Framebuffer {
        fn default() -> Self {
            Self { bytes: [0; 1024] }
        }
    }

    impl OriginDimensions for Framebuffer {
        fn size(&self) -> Size {
            Size::new(128, 8)
        }
    }

    impl DrawTarget for Framebuffer {
        type Color = Column;
        type Error = Infallible;

        fn draw_iter<I: IntoIterator<Item = Pixel<Column>>>(&mut self, pixels: I) -> Result<(), Self::Error> {
            for Pixel(point, Column(bits)) in pixels {
                if (0..128).contains(&point.x) && (0..8).contains(&point.y) {
                    self.bytes[point.y as usize * 128 + point.x as usize] = bits;
                }
            }
            Ok(())
        }
    }

    /// The transfers sent to a panel and what it shows after them.
    struct Transfers {
        commands: std::vec::Vec<std::vec::Vec<u8>>,
        data: std::vec::Vec<std::vec::Vec<u8>>,
        fail_next_data: bool,
        position: usize,
        panel: [u8; 1024],
    }

    impl Default for Transfers {
        fn default() -> Self {
            Self {
                commands: std::vec![],
                data: std::vec![],
                fail_next_data: false,
                position: 0,
                panel: [0xAA; 1024],
            }
        }
    }

    impl Transfers {
        fn clear_log(&mut self) {
            self.commands.clear();
            self.data.clear();
        }
    }

    struct RecordingInterface(std::rc::Rc<std::cell::RefCell<Transfers>>);

    impl AsyncWriteOnlyDataCommand for RecordingInterface {
        async fn send_commands(&mut self, commands: DataFormat<'_>) -> Result<(), DisplayError> {
            let DataFormat::U8(bytes) = commands else {
                panic!("unexpected format")
            };
            let mut transfers = self.0.borrow_mut();
            if let &[page @ 0xB0..=0xB7, low, high] = bytes {
                let column = (high & 0xF) << 4 | low;
                transfers.position = (page & 7) as usize * 128 + column as usize - 2;
            }
            transfers.commands.push(bytes.into());
            Ok(())
        }

        async fn send_data(&mut self, data: DataFormat<'_>) -> Result<(), DisplayError> {
            let DataFormat::U8(bytes) = data else {
                panic!("unexpected format")
            };
            let mut transfers = self.0.borrow_mut();
            let failed = core::mem::take(&mut transfers.fail_next_data);
            let received = if failed { &bytes[..bytes.len() / 2] } else { bytes };
            let start = transfers.position;
            transfers.panel[start..start + received.len()].copy_from_slice(received);
            if failed {
                return Err(DisplayError::BusWriteError);
            }
            transfers.data.push(bytes.into());
            Ok(())
        }
    }

    fn complete<F: core::future::Future>(future: F) -> F::Output {
        let mut future = core::pin::pin!(future);
        let mut context = core::task::Context::from_waker(std::task::Waker::noop());
        match future.as_mut().poll(&mut context) {
            core::task::Poll::Ready(value) => value,
            core::task::Poll::Pending => panic!("recording interface must complete immediately"),
        }
    }

    #[test]
    fn partial_transfers_address_edges_and_clear_pixels() {
        let transfers = std::rc::Rc::new(std::cell::RefCell::new(Transfers::default()));
        let mut display = PartialSh1106::new(RecordingInterface(transfers.clone()));
        complete(display.flush_changed()).unwrap();
        assert_eq!(
            transfers.borrow().data.iter().map(|bytes| bytes.len()).sum::<usize>(),
            1024
        );
        transfers.borrow_mut().clear_log();
        complete(display.flush_changed()).unwrap();
        assert!(transfers.borrow().commands.is_empty());
        for pixel in [
            Pixel(Point::new(0, 0), Column(1)),
            Pixel(Point::new(127, 7), Column(128)),
        ] {
            pixel.draw(&mut display).unwrap();
        }
        complete(display.flush_changed()).unwrap();
        assert_eq!(transfers.borrow().data, [std::vec![1], std::vec![128]]);
        assert_eq!(transfers.borrow().commands, [[0xb0, 2, 0x10], [0xb7, 1, 0x18]]);
        transfers.borrow_mut().clear_log();
        display.clear(Column(0)).unwrap();
        complete(display.flush_changed()).unwrap();
        assert_eq!(transfers.borrow().data, [std::vec![0], std::vec![0]]);
    }

    #[test]
    fn failed_partial_transfer_retries_and_sleep_clears_panel() {
        let transfers = std::rc::Rc::new(std::cell::RefCell::new(Transfers::default()));
        let mut display = PartialSh1106::new(RecordingInterface(transfers.clone()));
        let mut renderer = DongleRenderer::default();
        let mut ctx = context();
        renderer.render_at(&ctx, &mut display, 0);
        complete(display.flush_changed()).unwrap();
        transfers.borrow_mut().clear_log();
        renderer.render_at(&ctx, &mut display, 528);
        transfers.borrow_mut().fail_next_data = true;
        assert!(complete(display.flush_changed()).is_err());
        complete(display.flush_changed()).unwrap();
        let count = transfers.borrow().data.iter().map(|bytes| bytes.len()).sum::<usize>();
        assert!(count > 0 && count < 1024, "animation sent {count} bytes");
        assert_eq!(transfers.borrow().panel, display.bytes);
        ctx.sleeping = true;
        renderer.render_at(&ctx, &mut display, 1000);
        complete(display.flush_changed()).unwrap();
        assert_eq!(transfers.borrow().panel, [0; 1024]);
        transfers.borrow_mut().clear_log();
        complete(display.flush_changed()).unwrap();
        assert!(transfers.borrow().commands.is_empty());
    }

    #[test]
    fn i2c_sends_a_page_in_one_transfer() {
        struct Bus(std::vec::Vec<std::vec::Vec<u8>>);
        impl embedded_hal_async::i2c::ErrorType for Bus {
            type Error = Infallible;
        }
        impl I2c for Bus {
            async fn transaction(
                &mut self,
                address: u8,
                operations: &mut [embedded_hal_async::i2c::Operation<'_>],
            ) -> Result<(), Infallible> {
                assert_eq!(address, 0x3C);
                for operation in operations {
                    let embedded_hal_async::i2c::Operation::Write(bytes) = operation else {
                        panic!("unexpected read")
                    };
                    self.0.push(bytes.to_vec());
                }
                Ok(())
            }
        }
        let mut display = PartialSh1106::new(OledI2c::new(Bus(std::vec![])));
        complete(display.flush_changed()).unwrap();
        display.interface.i2c.0.clear();
        display.clear(Column(7)).unwrap();
        complete(display.flush_changed()).unwrap();
        let writes = &display.interface.i2c.0;
        assert_eq!(writes.len(), 2 * 8);
        assert_eq!(writes[0], [0x00, 0xB0, 2, 0x10]);
        assert_eq!(writes[1][0], 0x40);
        assert_eq!(writes[1][1..], [7; 128]);
    }

    fn context() -> RenderContext {
        let mut ctx = RenderContext::default();
        ctx.layer = 3;
        ctx.wpm = 64;
        ctx.modifiers = ctx.modifiers.with_left_ctrl(true).with_right_shift(true);
        for id in 0..ctx.peripheral_batteries.len().min(2) {
            ctx.peripherals_connected[id] = true;
            ctx.peripheral_batteries[id] = rmk::event::BatteryStatusEvent(BatteryStatus::Available {
                level: Some(if id == 0 { 73 } else { 42 }),
                charge_state: ChargeState::Unknown,
            });
        }
        ctx
    }

    #[test]
    fn percentages_have_no_side_or_charging_labels() {
        let mut renderer = DongleRenderer::default();
        let mut panel = Framebuffer::default();
        let mut ctx = context();
        renderer.render_at(&ctx, &mut panel, 0);
        let before = panel.clone();
        ctx.peripheral_batteries[0] = rmk::event::BatteryStatusEvent(BatteryStatus::Available {
            level: Some(100),
            charge_state: ChargeState::Charging,
        });
        renderer.render_at(&ctx, &mut panel, 0);
        assert_ne!(panel.bytes[..256], before.bytes[..256]);
        let before = panel.clone();
        ctx.peripherals_connected[0] = false;
        renderer.render_at(&ctx, &mut panel, 0);
        assert_ne!(panel.bytes[..256], before.bytes[..256]);
    }

    #[test]
    fn charging_inverts_only_that_side() {
        let mut renderer = DongleRenderer::default();
        let mut panel = Framebuffer::default();
        let mut ctx = context();
        renderer.render_at(&ctx, &mut panel, 0);
        let idle = panel.clone();
        ctx.peripheral_batteries[0] = rmk::event::BatteryStatusEvent(BatteryStatus::Available {
            level: Some(73),
            charge_state: ChargeState::Charging,
        });
        renderer.render_at(&ctx, &mut panel, 0);
        // "73%" is 20 columns wide, so its box spans columns 76..98 and rows 0..13.
        let in_box = |i: usize| i < 256 && (76..98).contains(&(i % 128));
        let lit = |panel: &Framebuffer| -> u32 {
            (0..256)
                .filter(|&i| in_box(i))
                .map(|i| panel.bytes[i].count_ones())
                .sum()
        };
        assert_eq!(lit(&panel), 22 * 13 - lit(&idle));
        for (i, (new, old)) in panel.bytes.iter().zip(idle.bytes).enumerate() {
            assert!(in_box(i) || *new == old, "byte {i} changed outside the box");
        }

        // A board that boots on the charger reports no level yet.
        ctx.peripheral_batteries[0] = rmk::event::BatteryStatusEvent(BatteryStatus::Available {
            level: None,
            charge_state: ChargeState::Charging,
        });
        renderer.render_at(&ctx, &mut panel, 0);
        let charging = panel.clone();
        ctx.peripherals_connected[0] = false;
        renderer.render_at(&ctx, &mut panel, 0);
        assert_ne!(panel.bytes[..256], charging.bytes[..256]);
    }

    #[test]
    fn physical_key_event_leaves_layer_label_unchanged() {
        let mut renderer = DongleRenderer::default();
        let mut panel = Framebuffer::default();
        let mut ctx = context();
        renderer.render_at(&ctx, &mut panel, 0);
        let idle = panel.clone();
        ctx.held_keys = 1;
        renderer.render_at(&ctx, &mut panel, 1);
        assert_eq!(panel.bytes[..256], idle.bytes[..256]);
        assert_eq!(panel.bytes[256..], idle.bytes[256..]);
        ctx.held_keys = 0;
        renderer.render_at(&ctx, &mut panel, 2);
        assert_eq!(panel, idle);
    }

    #[test]
    fn rocket_speed_tracks_wpm_and_wraps_across_screen() {
        let mut renderer = DongleRenderer::default();
        let mut panel = Framebuffer::default();
        let mut ctx = context();
        ctx.wpm = 0;
        renderer.render_at(&ctx, &mut panel, 0);
        renderer.render_at(&ctx, &mut panel, 1056);
        assert_eq!(renderer.travel, 10 * 1056);
        ctx.wpm = 100;
        renderer.render_at(&ctx, &mut panel, 2112);
        // Across 32 ticks the speed rises from 11 to 42 pixels/second.
        let accelerated = 10 * 1056 + 33 * 32 * (11 + 42) / 2;
        assert_eq!(renderer.travel, accelerated);
        ctx.wpm = 0;
        renderer.render_at(&ctx, &mut panel, 2145);
        assert_eq!(renderer.travel, accelerated + 33 * 41);
        ctx.wpm = 100;
        renderer.render_at(&ctx, &mut panel, 10000);
        assert!(renderer.travel > 160_000);
    }

    #[test]
    fn rocket_leaves_the_right_edge_before_wrapping() {
        let mut renderer = DongleRenderer::default();
        let mut panel = Framebuffer::default();
        let ctx = context();
        let mut previous = 0;
        for _ in 0..400 {
            renderer.render_at(&ctx, &mut panel, 0);
            let lit = (5..7)
                .flat_map(|page| &panel.bytes[page * 128 + 64..(page + 1) * 128])
                .map(|byte| byte.count_ones())
                .sum::<u32>();
            // One pixel of travel hides at most one 16-pixel column of the rocket and a few star pixels.
            assert!(previous <= lit + 20, "{previous} lit pixels dropped to {lit}");
            previous = lit;
            renderer.travel += 1000;
        }
    }

    #[test]
    fn motion_does_not_touch_status_strip_and_sleep_stays_black() {
        let mut renderer = DongleRenderer::default();
        let mut panel = Framebuffer::default();
        let mut ctx = context();
        renderer.render_at(&ctx, &mut panel, 0);
        let status: [u8; 256] = panel.bytes[..256].try_into().unwrap();
        renderer.render_at(&ctx, &mut panel, 1056);
        assert_eq!(panel.bytes[..256], status);
        let travel = renderer.travel;
        ctx.sleeping = true;
        renderer.render_at(&ctx, &mut panel, 2000);
        assert!(panel.bytes.iter().all(|byte| *byte == 0));
        ctx.sleeping = false;
        renderer.render_at(&ctx, &mut panel, 100000);
        assert_eq!(renderer.travel, travel);
        assert!(panel.bytes.iter().any(|byte| *byte != 0));
    }

    #[test]
    fn each_block_yields_before_drawing() {
        use core::future::Future;
        use core::task::{Context, Poll, Waker};

        let ctx = context();
        let mut expected = Framebuffer::default();
        DongleRenderer::default().render_at(&ctx, &mut expected, 528);
        let mut panel = Framebuffer::default();
        let mut renderer = DongleRenderer::default();
        {
            let mut task = core::pin::pin!(renderer.render_blocks(&ctx, &mut panel, 528));
            let mut cx = Context::from_waker(Waker::noop());
            for _ in 0..FRAME_BLOCKS {
                assert_eq!(task.as_mut().poll(&mut cx), Poll::Pending);
            }
            assert_eq!(task.as_mut().poll(&mut cx), Poll::Ready(()));
        }
        assert_eq!(panel, expected);
    }

    #[test]
    fn unchanged_status_strip_is_not_redrawn() {
        let mut renderer = DongleRenderer::default();
        let mut panel = Framebuffer::default();
        let mut ctx = context();
        renderer.render_at(&ctx, &mut panel, 0);
        let status = panel.bytes[..384].to_vec();
        panel.bytes[..384].fill(0);
        renderer.render_at(&ctx, &mut panel, 0);
        assert!(panel.bytes[..384].iter().all(|byte| *byte == 0));
        ctx.caps_lock = true;
        renderer.render_at(&ctx, &mut panel, 0);
        ctx.caps_lock = false;
        renderer.render_at(&ctx, &mut panel, 0);
        assert_eq!(panel.bytes[..384], status);
    }

    #[test]
    fn preview() {
        let mut renderer = DongleRenderer::default();
        let mut panel = Framebuffer::default();
        let ctx = context();
        renderer.render_at(&ctx, &mut panel, 0);
        renderer.render_at(&ctx, &mut panel, 528);
        assert!(
            panel.bytes[54..128].iter().any(|&byte| byte != 0),
            "status labels must be visible"
        );
        assert!(
            panel.bytes[4 * 128..].iter().any(|&byte| byte != 0),
            "rocket and stars must be visible"
        );
        let before = panel.clone();
        renderer.render_at(&ctx, &mut panel, 528);
        assert_eq!(panel, before);
        if let Some(path) = std::env::var_os("DONGLE_PREVIEW_PATH") {
            use std::io::Write as _;
            let mut file = std::fs::File::create(path).unwrap();
            write!(file, "P1\n128 64\n").unwrap();
            for y in 0..64usize {
                for x in 0..128usize {
                    let on = panel.bytes[y / 8 * 128 + x] & (1 << (y % 8)) != 0;
                    write!(file, "{} ", if on { 0 } else { 1 }).unwrap();
                }
                writeln!(file).unwrap();
            }
        }
    }
}
