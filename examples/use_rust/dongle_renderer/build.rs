use std::path::PathBuf;
use std::{env, fs};

fn main() {
    println!("cargo:rerun-if-changed=build.rs");
    let mut assets = Vec::new();
    // Project a side view. X is the nose-to-tail axis in every roll phase.
    let radii = [
        2, 3, 3, 2, 4, 4, 4, 5, 5, 5, 5, 5, 5, 5, 5, 5, 4, 4, 4, 3, 3, 2, 2, 1, 1, 0,
    ];
    for thrust in 0..4 {
        for phase in 0..32 {
            let angle = std::f64::consts::TAU * f64::from(phase) / 32.0;
            // Page-order bytes like the panel's. The rocket's axis is display row 43, 11 below the top of page 4.
            let mut pixels = [0u8; 3 * 40];
            let mut plot = |x: usize, y: i32, on: bool| {
                let row = (11 + y) as usize;
                let byte = &mut pixels[row / 8 * 40 + x];
                let bit = 1 << (row % 8);
                if on {
                    *byte |= bit;
                } else {
                    *byte &= !bit;
                }
            };
            for x in (4 - thrust)..9 {
                let radius = (x + thrust - 4) as i32 / 2;
                for y in -radius..=radius {
                    plot(x, y, true);
                }
            }
            for (column, &radius) in radii.iter().enumerate() {
                for y in -radius..=radius {
                    plot(9 + column, y, column != 3 || y.abs() == radius);
                }
            }
            for fin in 0..3 {
                let (side, depth) = (angle + std::f64::consts::TAU * fin as f64 / 3.0).sin_cos();
                for x in 8..20 {
                    let outer = ((20 - x) as f64 * 0.5 + 3.5) * side;
                    let inner = 3.0 * side;
                    for y in inner.min(outer).round() as i32..=inner.max(outer).round() as i32 {
                        plot(x, y, true);
                    }
                    if depth > 0.0 {
                        plot(x, inner.round() as i32, false);
                    }
                }
            }
            if angle.cos() > 0.0 {
                let window_y = (angle.sin() * 4.0).round() as i32;
                for x in 23..26 {
                    plot(x, window_y, false);
                }
            }
            assets.extend_from_slice(&pixels);
        }
    }
    fs::write(
        PathBuf::from(env::var_os("OUT_DIR").unwrap()).join("rockets.bin"),
        assets,
    )
    .unwrap();
}
