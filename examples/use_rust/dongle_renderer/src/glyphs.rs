// Monochrome subset of the bundled LVGL Montserrat 10/12 fonts.
// Copyright 2011 The Montserrat Project Authors (https://github.com/JulietaUla/Montserrat).
// Licensed under the SIL Open Font License, Version 1.1 (https://openfontlicense.org).
use super::Glyph;
pub(super) fn font_10(ch: u8) -> Glyph {
    match ch {
        b'0' => Glyph {
            advance: 7,
            offset: 0,
            columns: &[0, 248, 260, 260, 260, 248, 0],
        },
        b'1' => Glyph {
            advance: 4,
            offset: 0,
            columns: &[4, 4, 508],
        },
        b'2' => Glyph {
            advance: 6,
            offset: 0,
            columns: &[256, 388, 452, 356, 312, 0],
        },
        b'3' => Glyph {
            advance: 6,
            offset: 0,
            columns: &[4, 260, 308, 316, 228, 0],
        },
        b'4' => Glyph {
            advance: 7,
            offset: 0,
            columns: &[64, 96, 80, 72, 484, 64, 0],
        },
        b'5' => Glyph {
            advance: 6,
            offset: 0,
            columns: &[0, 316, 292, 292, 452, 0],
        },
        b'6' => Glyph {
            advance: 6,
            offset: 0,
            columns: &[0, 248, 292, 292, 292, 192],
        },
        b'7' => Glyph {
            advance: 6,
            offset: 0,
            columns: &[12, 4, 388, 100, 28, 4],
        },
        b'8' => Glyph {
            advance: 6,
            offset: 0,
            columns: &[0, 504, 292, 292, 292, 216],
        },
        b'9' => Glyph {
            advance: 6,
            offset: 0,
            columns: &[24, 292, 292, 292, 248, 112],
        },
        b'%' => Glyph {
            advance: 8,
            offset: 0,
            columns: &[24, 36, 420, 88, 32, 456, 292, 192, 0],
        },
        b'-' => Glyph {
            advance: 4,
            offset: 0,
            columns: &[0, 64, 64, 0],
        },
        b'C' => Glyph {
            advance: 7,
            offset: 0,
            columns: &[0, 248, 260, 260, 260, 260, 0],
        },
        b'N' => Glyph {
            advance: 8,
            offset: 1,
            columns: &[508, 8, 48, 96, 128, 508, 0],
        },
        _ => unreachable!(),
    }
}
pub(super) fn font_12(ch: u8) -> Glyph {
    match ch {
        b'0' => Glyph {
            advance: 8,
            offset: 0,
            columns: &[0, 2032, 3096, 2056, 2056, 3096, 2032, 0],
        },
        b'1' => Glyph {
            advance: 4,
            offset: 0,
            columns: &[8, 8, 4088, 0],
        },
        b'2' => Glyph {
            advance: 7,
            offset: 0,
            columns: &[2064, 3096, 3592, 2824, 2200, 2160, 0],
        },
        b'3' => Glyph {
            advance: 7,
            offset: 0,
            columns: &[1032, 3080, 2056, 2280, 3256, 1944, 0],
        },
        b'4' => Glyph {
            advance: 8,
            offset: 0,
            columns: &[512, 768, 704, 608, 536, 3976, 512, 512],
        },
        b'5' => Glyph {
            advance: 7,
            offset: 0,
            columns: &[1024, 3192, 2120, 2120, 3272, 1928, 0],
        },
        b'6' => Glyph {
            advance: 7,
            offset: 0,
            columns: &[0, 2032, 3216, 2120, 2120, 3272, 1920, 0],
        },
        b'7' => Glyph {
            advance: 7,
            offset: 0,
            columns: &[24, 24, 2056, 3592, 456, 120, 8],
        },
        b'8' => Glyph {
            advance: 8,
            offset: 0,
            columns: &[0, 1904, 2200, 2184, 2184, 3544, 1904, 0],
        },
        b'9' => Glyph {
            advance: 7,
            offset: 0,
            columns: &[32, 2288, 2184, 2184, 3208, 2032, 480],
        },
        b'C' => Glyph {
            advance: 9,
            offset: 0,
            columns: &[0, 992, 1040, 3096, 2056, 2056, 3096, 1040, 0],
        },
        b'A' => Glyph {
            advance: 9,
            offset: -1,
            columns: &[0, 2048, 1792, 960, 624, 536, 624, 896, 3584, 2048],
        },
        b'G' => Glyph {
            advance: 9,
            offset: 0,
            columns: &[0, 992, 1040, 3096, 2056, 2056, 2072, 1936, 0],
        },
        b'S' => Glyph {
            advance: 7,
            offset: 0,
            columns: &[0, 3184, 2248, 2184, 2184, 3336, 1792],
        },
        _ => unreachable!(),
    }
}
