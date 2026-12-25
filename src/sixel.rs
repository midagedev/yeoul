//! Sixel pictures, as DEC's terminals have them: <https://vt100.net/docs/vt3xx-gp/chapter14.html>.
//!
//! The string is read twice. The first time finds out how large the picture is, so the second one can put the pixels
//! where they belong.

use crate::image::{Image, ImageFormat, MAX_SIDE};

const COLORS: usize = 1024;
/// The colours that a VT340 starts with, in percent.
const FIRST: [(u32, u32, u32); 16] = [
    (0, 0, 0),
    (20, 20, 80),
    (80, 13, 13),
    (20, 80, 20),
    (80, 20, 80),
    (20, 80, 80),
    (80, 80, 20),
    (53, 53, 53),
    (26, 26, 26),
    (33, 33, 60),
    (60, 26, 26),
    (33, 60, 33),
    (60, 33, 60),
    (33, 60, 60),
    (60, 60, 33),
    (80, 80, 80),
];

fn color((r, g, b): (u32, u32, u32)) -> [u8; 4] {
    let part = |percent: u32| ((percent.min(100) * 255 + 50) / 100) as u8;
    [part(r), part(g), part(b), 255]
}

/// Hue in degrees, with blue at 0, then lightness and saturation in percent.
fn hls(hue: u32, light: u32, saturation: u32) -> (u32, u32, u32) {
    let (light, saturation) = (light.min(100), saturation.min(100));
    let spread = (100 - (2 * light).abs_diff(100)) * saturation / 100;
    let low = light - spread / 2;
    // At 0 only blue is full, at 120 red, at 240 green.
    (
        low + part(spread, hue, 60),
        low + part(spread, hue, 300),
        low + part(spread, hue, 180),
    )
}

/// What one colour has of `spread`, which is at most 100.
fn part(spread: u32, hue: u32, shift: u32) -> u32 {
    let at = (hue % 360 + shift) % 360;
    let up = 120u32.saturating_sub(at.abs_diff(180)).min(60);
    spread * up / 60
}

/// What the string is made of.
enum Part {
    /// `count` columns, each with the six bits of `bits`.
    Dots {
        bits: u8,
        count: usize,
    },
    Color {
        index: usize,
        new: Option<[u8; 4]>,
    },
    /// The height that the picture says it has.
    Height(usize),
    Return,
    NewLine,
}

struct Parts<'a> {
    text: &'a [u8],
    at: usize,
}

impl Parts<'_> {
    /// The numbers from here on, and how many there are. Those after the fifth are dropped.
    fn numbers(&mut self) -> ([u32; 5], usize) {
        let mut values = [0u32; 5];
        let mut index = 0;
        while let Some(&byte) = self.text.get(self.at) {
            match byte {
                b'0'..=b'9' if index < 5 => {
                    values[index] = (values[index] * 10 + u32::from(byte - b'0')).min(100_000);
                }
                b'0'..=b'9' => {}
                b';' => index += 1,
                _ => break,
            }
            self.at += 1;
        }
        (values, (index + 1).min(5))
    }

    #[inline]
    fn next(&mut self) -> Option<Part> {
        loop {
            let byte = *self.text.get(self.at)?;
            self.at += 1;
            return Some(match byte {
                b'?'..=b'~' => Part::Dots {
                    bits: byte - b'?',
                    count: 1,
                },
                b'!' => {
                    let count = self.numbers().0[0].max(1) as usize;
                    let Some(&byte @ b'?'..=b'~') = self.text.get(self.at) else {
                        continue;
                    };
                    self.at += 1;
                    Part::Dots {
                        bits: byte - b'?',
                        count,
                    }
                }
                b'#' => {
                    let ([index, kind, a, b, c], count) = self.numbers();
                    let new = match (count, kind) {
                        (5, 1) => Some(color(hls(a, b, c))),
                        (5, 2) => Some(color((a, b, c))),
                        _ => None,
                    };
                    Part::Color {
                        index: index as usize % COLORS,
                        new,
                    }
                }
                b'"' => {
                    let ([_, _, _, height, _], _) = self.numbers();
                    Part::Height(height as usize)
                }
                b'$' => Part::Return,
                b'-' => Part::NewLine,
                _ => continue,
            });
        }
    }
}

/// The size, or None if there is nothing or too much to see.
fn measure(text: &[u8], most: usize) -> Option<(usize, usize)> {
    let mut parts = Parts { text, at: 0 };
    let (mut col, mut width, mut top, mut height) = (0usize, 0usize, 0usize, 0usize);
    let mut said = 0;
    let mut drawn = 0;
    while let Some(part) = parts.next() {
        match part {
            Part::Dots { bits, count } => {
                col = (col + count).min(MAX_SIDE);
                if bits != 0 {
                    width = width.max(col);
                    height = height.max(top + 8 - bits.leading_zeros() as usize);
                    drawn += count.min(MAX_SIDE);
                    // A picture draws each of its dots about once. This is one that only takes time.
                    if drawn > 4096 + width * (top / 6 + 1) * 64 {
                        return None;
                    }
                }
            }
            Part::Height(height) => said = height.min(MAX_SIDE),
            Part::Return => col = 0,
            Part::NewLine => {
                col = 0;
                top = (top + 6).min(MAX_SIDE);
            }
            Part::Color { .. } => {}
        }
        if height > MAX_SIDE {
            return None;
        }
    }
    // A height that isn't a multiple of six can only be said.
    if said > height && said < height.next_multiple_of(6) {
        height = said;
    }
    (width > 0 && width * height * 4 <= most).then_some((width, height))
}

/// The picture that `text`, which is what comes after the `q`, draws. What it doesn't draw is transparent. None if there
/// is nothing in it, or more than `most` bytes.
pub(crate) fn decode(text: &[u8], most: usize) -> Option<Image> {
    let (width, height) = measure(text, most)?;
    let mut colors = vec![color((0, 0, 0)); COLORS];
    for (to, from) in colors.iter_mut().zip(FIRST) {
        *to = color(from);
    }
    let mut data = vec![0; width * height * 4];
    let (mut col, mut top) = (0, 0);
    let mut pen = colors[0];
    let mut parts = Parts { text, at: 0 };
    while let Some(part) = parts.next() {
        match part {
            Part::Dots { bits, count } => {
                let end = (col + count).min(MAX_SIDE);
                // Mostly it's one, and which one can't be foreseen.
                let mut left = bits;
                while left != 0 {
                    // Such a row is in the picture, as it was measured with it.
                    let row = (top + left.trailing_zeros() as usize) * width * 4;
                    left &= left - 1;
                    if let Some(dots) = data.get_mut(row + col * 4..row + end * 4) {
                        let (dots, _) = dots.as_chunks_mut::<4>();
                        for dot in dots {
                            *dot = pen;
                        }
                    }
                }
                col = end;
            }
            Part::Color { index, new } => {
                if let Some(new) = new {
                    colors[index] = new;
                }
                pen = colors[index];
            }
            Part::Return => col = 0,
            Part::NewLine => {
                col = 0;
                top = (top + 6).min(MAX_SIDE);
            }
            Part::Height(_) => {}
        }
    }
    Some(Image {
        format: ImageFormat::Rgba,
        width: width as u32,
        height: height as u32,
        data,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn dots(text: &str) -> Option<(u32, u32, Vec<u8>)> {
        decode(text.as_bytes(), 1 << 20).map(|it| (it.width, it.height, it.data))
    }

    #[test]
    fn dots_and_colors() {
        // `@` is the top dot, `A` the one below it.
        let (width, height, data) = dots("#1;2;100;0;0@A$#2;2;0;0;100A@").unwrap();
        let (red, blue) = ([255, 0, 0, 255], [0, 0, 255, 255]);
        assert_eq!((width, height), (2, 2));
        assert_eq!(data, [red, blue, blue, red].concat());
        let (width, height, data) = dots("!3~-!2@").unwrap();
        assert_eq!((width, height), (3, 7));
        assert_eq!(
            data[6 * 3 * 4..][..12],
            [0, 0, 0, 255, 0, 0, 0, 255, 0, 0, 0, 0]
        );
        assert_eq!(dots("\"1;1;3;5!3^").unwrap().1, 5);
        assert_eq!(dots("\"1;1;9999;9999~").unwrap().1, 6, "it says too much");
        assert_eq!(dots("\"1;1;9;9??-?"), None);
        assert_eq!(dots(""), None);
    }

    #[test]
    fn hue_starts_at_blue() {
        assert_eq!(hls(0, 50, 100), (0, 0, 100));
        assert_eq!(hls(120, 50, 100), (100, 0, 0));
        assert_eq!(hls(240, 50, 100), (0, 100, 0));
        assert_eq!(hls(180, 50, 100), (100, 100, 0));
        assert_eq!(hls(77, 40, 0), (40, 40, 40));
    }

    #[test]
    fn what_asks_for_too_much() {
        assert_eq!(decode(b"!9999~", 1000), None);
        // The six rows of the last line can end past the limit, but the picture doesn't.
        let last = "\"1;1;1;10001".to_string() + &"-".repeat(1666) + "@";
        assert_eq!(dots(&last).unwrap().1, MAX_SIDE as u32);
        let tall = "-".repeat(3000) + "~";
        assert_eq!(dots(&tall), None);
        let wide = dots("!99999999999999~").unwrap();
        assert_eq!((wide.0, wide.1), (MAX_SIDE as u32, 6));
        // The same dots again and again.
        assert_eq!(dots(&"!10000~$".repeat(1000)), None);
        assert!(dots(&"!100~$".repeat(40)).is_some());
        for text in [
            "!",
            "!5",
            "#",
            "#1;2",
            "\"",
            "!5#1~",
            "#9999999;2;999;999;999~",
        ] {
            let _ = dots(text);
        }
    }
}
