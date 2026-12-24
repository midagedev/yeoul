//! Characters that have to meet the ones in the next cells: lines, blocks, braille and the arrows of prompts. A font's own glyphs
//! leave seams, because no font knows how high a cell is.
//!
//! The same shapes as in `web/view/src/boxes.ts`, as rectangles of whole pixels that a view only has to fill. What isn't made of
//! rectangles, such as a round corner, comes in many small ones, with the edges less opaque.

/// A rectangle in a cell, from its left upper corner.
#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Part {
    /// Its sides.
    pub left: u16,
    pub top: u16,
    pub right: u16,
    pub bottom: u16,
    /// How opaque it is, up to 255.
    pub alpha: u32,
}

/// U+2500 to U+257F: the arms up, right, down and left. 0 is none, 1 light, 2 heavy, 3 double. What has no arms is drawn in another
/// way.
const ARMS: &[u8; 512] = b"\
0101020210102020--------------------------------0110021001200220\
0011001200210022110012002100220010011002200120021110121021101120\
2120221012202220101110122011102120212012102220220111011202110212\
0121012202210222110111021201120221012102220122021111111212111212\
2111112121212112221111221221221212222122222122220000000000000000\
0303303003100130033000130031003313003100330010033001300313103130\
3330101330313033031301310333130331013303131331313333000000000000\
0000000000000000000110000100001000022000020000200201102001022010";

/// U+2596 to U+259F: which quarters are filled. 1 and 2 are the upper ones, 4 and 8 the lower ones.
const QUARTERS: [u8; 10] = [4, 8, 1, 13, 9, 7, 11, 2, 6, 14];

/// The largest cell, in pixels. A larger one gets the glyph of the font.
const LARGEST: u32 = 512;

/// Whether a character is drawn here.
#[must_use]
pub fn is_box(code: u32) -> bool {
    matches!(code, 0x2500..=0x259f | 0x2800..=0x28ff | 0xe0b0..=0xe0b3 | 0x1fb00..=0x1fb3b)
}

/// How opaque each pixel of the cell is.
struct Mask {
    w: i32,
    h: i32,
    pixels: Vec<u8>,
}

impl Mask {
    fn fill(&mut self, left: i32, top: i32, right: i32, bottom: i32, alpha: u8) {
        let (left, right) = (left.clamp(0, self.w), right.clamp(0, self.w));
        for y in top.clamp(0, self.h)..bottom.clamp(0, self.h) {
            for x in left..right {
                self.pixels[(y * self.w + x) as usize] = alpha;
            }
        }
    }

    /// Fills by a test of points, 16 in each pixel.
    fn shape(&mut self, inside: impl Fn(f32, f32) -> bool) {
        for y in 0..self.h {
            for x in 0..self.w {
                let mut hits = 0;
                for part in 0..16 {
                    let (px, py) = (part % 4, part / 4);
                    let at = |pixel: i32, part: i32| pixel as f32 + (part as f32 + 0.5) / 4.0;
                    hits += u32::from(inside(at(x, px), at(y, py)));
                }
                if hits > 0 {
                    self.pixels[(y * self.w + x) as usize] = (hits * 255 / 16) as u8;
                }
            }
        }
    }

    /// The rectangles, each as wide and then as high as it can be.
    fn parts(&self, out: &mut Vec<Part>) {
        let (w, h) = (self.w as usize, self.h as usize);
        // Of the row above: those that can still grow.
        let mut open: Vec<usize> = Vec::new();
        for y in 0..h {
            let row = &self.pixels[y * w..(y + 1) * w];
            let mut next = Vec::new();
            let mut x = 0;
            while x < w {
                let alpha = row[x];
                let left = x;
                while x < w && row[x] == alpha {
                    x += 1;
                }
                if alpha == 0 {
                    continue;
                }
                let part = Part {
                    left: left as u16,
                    top: y as u16,
                    right: x as u16,
                    bottom: y as u16 + 1,
                    alpha: u32::from(alpha),
                };
                let above = open.iter().copied().find(|&at| {
                    let it: &Part = &out[at];
                    it.left == part.left && it.right == part.right && it.alpha == part.alpha
                });
                if let Some(at) = above {
                    out[at].bottom += 1;
                    next.push(at);
                } else {
                    next.push(out.len());
                    out.push(part);
                }
            }
            open = next;
        }
    }
}

/// `n / d` to the nearest, up from the middle, as JavaScript's `Math.round`.
fn round(n: i32, d: i32) -> i32 {
    (2 * n + d).div_euclid(2 * d)
}

/// Writes the parts of `code` in a cell of `w` by `h` pixels, where a light line has `light`. False if the font has to draw it.
pub fn draw(code: u32, w: u32, h: u32, light: u32, out: &mut Vec<Part>) -> bool {
    out.clear();
    if !is_box(code) || w == 0 || h == 0 || w > LARGEST || h > LARGEST {
        return false;
    }
    let (w, h, light) = (w as i32, h as i32, light.clamp(1, LARGEST) as i32);
    let mut mask = Mask {
        w,
        h,
        pixels: vec![0; (w * h) as usize],
    };
    match code {
        0x2500..=0x257f => lines(&mut mask, code, light),
        0x2580..=0x259f => blocks(&mut mask, code as i32 - 0x2580),
        0x2800..=0x28ff => {
            // The dots are numbered down the left column, down the right one, and then the two at the bottom.
            let size = if 2 * w < h { round(w, 4) } else { round(h, 8) }.max(1);
            for dot in 0..8 {
                if code & (1 << dot) == 0 {
                    continue;
                }
                let (col, row) = if dot < 6 {
                    (dot / 3, dot % 3)
                } else {
                    (dot - 6, 3)
                };
                let left = round(w * (1 + 2 * col) - 2 * size, 4);
                let top = round(h * (1 + 2 * row) - 4 * size, 8);
                mask.fill(left, top, left + size, top + size, 255);
            }
        }
        0xe0b0..=0xe0b3 => {
            let (width, height, thick) = (w as f32, h as f32, light as f32);
            let right = code < 0xe0b2;
            mask.shape(|x, y| {
                let x = if right { x } else { width - x };
                // From the line between the flat side and the tip, to the inside.
                let slope = 2.0 * width / height;
                let edge = slope * y.min(height - y);
                if code & 1 == 0 {
                    x <= edge
                } else {
                    (x - edge).abs() / (1.0 + slope * slope).sqrt() <= thick / 2.0
                }
            });
        }
        _ => {
            // Two by three parts. The empty one, the left half, the right half and the full one are other characters.
            let mut bits = code - 0x1fb00 + 1;
            bits += u32::from(bits >= 21);
            bits += u32::from(bits >= 42);
            let cols = [0, round(w, 2), w];
            let rows = [0, round(h, 3), round(2 * h, 3), h];
            for part in 0..6 {
                let (col, row) = (part % 2, part / 2);
                if bits & (1 << part) != 0 {
                    mask.fill(cols[col], rows[row], cols[col + 1], rows[row + 1], 255);
                }
            }
        }
    }
    mask.parts(out);
    true
}

fn blocks(mask: &mut Mask, n: i32) {
    let (w, h) = (mask.w, mask.h);
    let (half_w, half_h) = (round(w, 2), round(h, 2));
    match n {
        0 => mask.fill(0, 0, w, half_h, 255),
        1..=8 => mask.fill(0, h - round(h * n, 8), w, h, 255),
        9..=15 => mask.fill(0, 0, round(w * (16 - n), 8).max(1), h, 255),
        16 => mask.fill(half_w, 0, w, h, 255),
        17..=19 => mask.fill(0, 0, w, h, (64 * (n - 16) - i32::from(n > 17)) as u8),
        20 => mask.fill(0, 0, w, round(h, 8).max(1), 255),
        21 => mask.fill(w - round(w, 8).max(1), 0, w, h, 255),
        _ => {
            let quarters = QUARTERS[n as usize - 22];
            for (bit, left, top, right, bottom) in [
                (1, 0, 0, half_w, half_h),
                (2, half_w, 0, w, half_h),
                (4, 0, half_h, half_w, h),
                (8, half_w, half_h, w, h),
            ] {
                if quarters & bit != 0 {
                    mask.fill(left, top, right, bottom, 255);
                }
            }
        }
    }
}

fn lines(mask: &mut Mask, code: u32, light: i32) {
    let (w, h) = (mask.w, mask.h);
    // Where a light line lies. Every line has its middle there, so all of them meet.
    let (mx, my) = ((w - light) >> 1, (h - light) >> 1);
    // Odd or even like the light one, so that both have the same middle.
    let heavy = light * 3;
    let n = code as usize - 0x2500;
    let arms = &ARMS[n * 4..n * 4 + 4];
    match code {
        0x2504..=0x250b | 0x254c..=0x254f => {
            // Dashes: 2504 to 250B have 3 and 4 of them, 254C to 254F have 2.
            let count = if n >= 0x4c {
                2
            } else if n < 8 {
                3
            } else {
                4
            };
            let size = if n & 1 != 0 { heavy } else { light };
            let upright = n & 2 != 0;
            let long = if upright { h } else { w };
            // In two steps, as there.
            let gap = (f64::from(long) / f64::from(count) / 3.0 + 0.5)
                .floor()
                .max(1.0) as i32;
            for at in 0..count {
                let from = round(long * at, count) + (gap >> 1);
                let to = round(long * (at + 1), count) - (gap - (gap >> 1));
                let middle = (if upright { mx } else { my }) - ((size - light) >> 1);
                if upright {
                    mask.fill(middle, from, middle + size, to, 255);
                } else {
                    mask.fill(from, middle, to, middle + size, 255);
                }
            }
        }
        0x256d..=0x2570 => {
            // A quarter of a circle between the middles of two sides.
            let half = light as f32 / 2.0;
            let (cx, cy) = (mx as f32 + half, my as f32 + half);
            let to_right = matches!(code, 0x256d | 0x2570);
            let to_bottom = code <= 0x256e;
            let long =
                |middle: f32, size: i32, far: bool| if far { size as f32 - middle } else { middle };
            let radius = long(cx, w, to_right).min(long(cy, h, to_bottom));
            mask.shape(|x, y| {
                let u = if to_right { x - cx } else { cx - x };
                let v = if to_bottom { y - cy } else { cy - y };
                let away = if u >= radius {
                    v.abs()
                } else if v >= radius {
                    u.abs()
                } else {
                    ((u - radius).hypot(v - radius) - radius).abs()
                };
                away <= half
            });
        }
        0x2571..=0x2573 => {
            let (width, height) = (w as f32, h as f32);
            let long = width.hypot(height);
            mask.shape(|x, y| {
                let falls = (x * height - y * width).abs() / long;
                let rises = (x * height + y * width - width * height).abs() / long;
                let half = light as f32 / 2.0;
                (code != 0x2572 && rises <= half) || (code != 0x2571 && falls <= half)
            });
        }
        _ => {
            let arm = |at: usize| i32::from(arms[at] - b'0');
            crossing(mask, [arm(0), arm(1), arm(2), arm(3)], mx, my, light);
        }
    }
}

fn crossing(mask: &mut Mask, [up, right, down, left]: [i32; 4], mx: i32, my: i32, light: i32) {
    let (w, h) = (mask.w, mask.h);
    let thickness = |arm: i32| match arm {
        0 => 0,
        2 => light * 3,
        _ => light,
    };
    // A double line is one of three times the width with nothing in the middle. It starts where a single line across it is, or as far as
    // the other rail of a double one across it.
    let alone = |a: i32, b: i32| a != 3 && b != 3 && (a > 0 || b > 0);
    let rail_x = if alone(up, down) { 0 } else { light };
    let rail_y = if alone(left, right) { 0 } else { light };
    if left == 3 {
        mask.fill(0, my - light, mx + light + rail_x, my + 2 * light, 255);
    }
    if right == 3 {
        mask.fill(mx - rail_x, my - light, w, my + 2 * light, 255);
    }
    if up == 3 {
        mask.fill(mx - light, 0, mx + 2 * light, my + light + rail_y, 255);
    }
    if down == 3 {
        mask.fill(mx - light, my - rail_y, mx + 2 * light, h, 255);
    }
    let gap_x = light - rail_x;
    let gap_y = light - rail_y;
    if left == 3 {
        mask.fill(0, my, mx + light - gap_x, my + light, 0);
    }
    if right == 3 {
        mask.fill(mx + gap_x, my, w, my + light, 0);
    }
    if up == 3 {
        mask.fill(mx, 0, mx + light, my + light - gap_y, 0);
    }
    if down == 3 {
        mask.fill(mx, my + gap_y, mx + light, h, 0);
    }
    // A single line starts in the middle and covers the lines across it. Among double ones it goes on through the gap if there is one on
    // the other side, and starts at the near rail if they pass, or at the far one if they end here.
    let across_x = thickness(up).max(thickness(down)).max(light);
    let across_y = thickness(left).max(thickness(right)).max(light);
    let start = |middle: i32, size: i32, a: i32, b: i32, opposite: i32| {
        if a != 3 && b != 3 {
            middle - ((size - light) >> 1)
        } else if opposite != 0 {
            middle
        } else if a == b {
            middle + light
        } else {
            middle - light
        }
    };
    // The same from the other side.
    let end = |middle: i32, size: i32, a: i32, b: i32, opposite: i32| {
        2 * middle + light - start(middle, size, a, b, opposite)
    };
    let single = |arm: i32| arm == 1 || arm == 2;
    let edge = |middle: i32, arm: i32| middle - ((thickness(arm) - light) >> 1);
    if single(up) {
        let at = edge(mx, up);
        mask.fill(
            at,
            0,
            at + thickness(up),
            end(my, across_y, left, right, down),
            255,
        );
    }
    if single(down) {
        let at = edge(mx, down);
        mask.fill(
            at,
            start(my, across_y, left, right, up),
            at + thickness(down),
            h,
            255,
        );
    }
    if single(left) {
        let at = edge(my, left);
        mask.fill(
            0,
            at,
            end(mx, across_x, up, down, right),
            at + thickness(left),
            255,
        );
    }
    if single(right) {
        let at = edge(my, right);
        mask.fill(
            start(mx, across_x, up, down, left),
            at,
            w,
            at + thickness(right),
            255,
        );
    }
}

/// The parts of the characters drawn last, as each comes many times.
#[derive(Default)]
pub struct Boxes {
    size: (u32, u32, u32),
    known: std::collections::HashMap<u32, Vec<Part>>,
}

impl Boxes {
    /// The parts of a character, or none if the font has to draw it.
    pub fn get(&mut self, code: u32, w: u32, h: u32, light: u32) -> Option<&[Part]> {
        if !is_box(code) || w == 0 || h == 0 || w > LARGEST || h > LARGEST {
            return None;
        }
        // Cells of one row can differ by a pixel, so sizes are part of the key, all but the height and the line.
        if (self.size.1, self.size.2) != (h, light) {
            self.known.clear();
            self.size = (w, h, light);
        }
        // There are 480 characters, and few widths.
        if self.known.len() > 4096 {
            self.known.clear();
        }
        Some(self.known.entry(code << 10 | w).or_insert_with(|| {
            let mut parts = Vec::new();
            draw(code, w, h, light, &mut parts);
            parts
        }))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn area(parts: &[Part]) -> u32 {
        parts
            .iter()
            .map(|it| u32::from(it.right - it.left) * u32::from(it.bottom - it.top))
            .sum()
    }

    #[test]
    fn halves_fill_a_cell() {
        let (mut upper, mut lower) = (Vec::new(), Vec::new());
        for (w, h) in [(1, 1), (7, 15), (8, 16), (17, 33)] {
            assert!(draw(0x2580, w, h, 1, &mut upper));
            assert!(draw(0x2584, w, h, 1, &mut lower));
            // Of an odd height the row in the middle is in both.
            assert_eq!(area(&upper) + area(&lower), w * (h + h % 2), "{w} {h}");
            assert_eq!(upper.len() + lower.len(), 2);
        }
    }

    #[test]
    fn all_stay_in_the_cell_and_none_overlap() {
        let mut parts = Vec::new();
        for code in (0x2500..0x2600)
            .chain(0x2800..0x2900)
            .chain(0xe0b0..0xe0b4)
            .chain(0x1fb00..0x1fb3c)
        {
            for (w, h, light) in [
                (1, 1, 1),
                (2, 3, 4),
                (7, 15, 1),
                (16, 33, 2),
                (40, 80, 5),
                (512, 512, 9),
            ] {
                if !draw(code, w, h, light, &mut parts) {
                    assert!((0x25a0..0x2600).contains(&code));
                    continue;
                }
                let mut seen = vec![false; (w * h) as usize];
                for part in &parts {
                    assert!(
                        u32::from(part.right) <= w
                            && u32::from(part.bottom) <= h
                            && (1..=255).contains(&part.alpha)
                    );
                    for y in part.top..part.bottom {
                        for x in part.left..part.right {
                            let at = usize::from(y) * w as usize + usize::from(x);
                            assert!(!std::mem::replace(&mut seen[at], true), "{code:x} {w} {h}");
                        }
                    }
                }
                assert!(
                    !parts.is_empty() || code == 0x2800 || w < 7,
                    "{code:x} {w} {h}"
                );
            }
        }
        assert!(!draw(0xac00, 8, 16, 1, &mut parts));
        assert!(!draw(0x2500, 0, 16, 1, &mut parts));
        assert!(!draw(0x2500, 513, 16, 1, &mut parts));
    }

    #[test]
    fn neighbours_meet() {
        let mut parts = Vec::new();
        // Each of these goes to all of the sides that it names: up, right, down, left.
        for (code, sides) in [
            (0x253c, [1, 1, 1, 1]),
            (0x256d, [0, 1, 1, 0]),
            (0x2557, [0, 0, 1, 1]),
            (0x2503, [1, 0, 1, 0]),
        ] {
            draw(code, 9, 18, 1, &mut parts);
            let touches = [
                parts.iter().any(|it| it.top == 0),
                parts.iter().any(|it| it.right == 9),
                parts.iter().any(|it| it.bottom == 18),
                parts.iter().any(|it| it.left == 0),
            ];
            assert_eq!(touches.map(u8::from), sides, "{code:x}");
        }
    }
}
