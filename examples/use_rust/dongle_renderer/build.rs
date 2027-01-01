use std::path::PathBuf;
use std::{env, fs};

const WIDTH: usize = 64;
/// Empty columns behind the ship, for its flame.
const FLAME_ROOM: usize = 24;
const HEIGHT: usize = 24;

/// Draws every frame of the ship: 32 animation phases for each of the four flame sizes.
fn main() {
    println!("cargo:rerun-if-changed=build.rs");
    println!("cargo:rerun-if-changed=ships");
    let ship = if env::var_os("CARGO_FEATURE_FIGHTER").is_some() {
        "ships/fighter.txt"
    } else {
        "ships/retro_rocket.txt"
    };
    let art = fs::read_to_string(ship).unwrap();
    let mut frames = Vec::new();
    for thrust in 0..4usize {
        for phase in 0..32 {
            // The ship hovers up and down by one pixel.
            let hover = usize::from(phase % 16 >= 8);
            // Page-order bytes like the panel's.
            let mut pixels = [0u8; HEIGHT / 8 * WIDTH];
            let mut light = |x: i32, y: i32| {
                let (x, y) = (x as usize, y as usize);
                if x < WIDTH && y < HEIGHT {
                    pixels[y / 8 * WIDTH + x] |= 1 << (y % 8);
                }
            };
            for (y, line) in art.lines().enumerate() {
                for (x, pixel) in line.chars().enumerate() {
                    let (x, y) = ((FLAME_ROOM + x) as i32, (y + hover) as i32);
                    match pixel {
                        '#' => light(x, y),
                        // Three lights that go dark in turn.
                        '0'..='2' if phase / 4 % 4 != pixel as i32 - '0' as i32 => light(x, y),
                        '@' => flame(thrust, phase, |dx, dy| light(x - dx, y + dy)),
                        _ => (),
                    }
                }
            }
            frames.extend_from_slice(&pixels);
        }
    }
    fs::write(PathBuf::from(env::var_os("OUT_DIR").unwrap()).join("ships.bin"), frames).unwrap();
}

/// Lights a flickering flame by its distance behind the nozzle and its height.
fn flame(thrust: usize, phase: i32, mut light: impl FnMut(i32, i32)) {
    let flicker = [0, 1, 0, 2, 1, 0, 2, 0][phase as usize % 8];
    let (length, radius) = [(10, 3.0), (16, 3.8), (21, 4.5), (27, 5.2)][thrust];
    let length = length - flicker * (thrust as i32 + 2) / 2;
    for x in 0..length {
        let along = f64::from(x) / f64::from(length);
        let half = radius * (1.0 - along.powf(1.6));
        for y in -5i32..=5 {
            let core = f64::from(y.abs()) <= half * 0.5 && along < 0.6;
            let edge = f64::from(y.abs()) <= half + 0.3 && (x + y + phase) % 2 == 0;
            if core || edge {
                light(x, y);
            }
        }
    }
    if thrust > 1 {
        for spark in 0..2 {
            light(
                length + 1 + (phase * 3 + spark * 5) % 4,
                (phase * 3 + spark * 7) % 5 - 2,
            );
        }
    }
}
