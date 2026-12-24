//! For `web/tools/compare-boxes.mjs`: reads lines of a character, a width, a height and the thickness of a line, and prints how opaque
//! each pixel is.
use std::io::{BufRead, Write};
use yeoul_native::boxes;

fn main() {
    let mut out = std::io::BufWriter::new(std::io::stdout().lock());
    let mut parts = Vec::new();
    for line in std::io::stdin().lock().lines() {
        let line = line.expect("a line");
        let it: Vec<u32> = line
            .split(' ')
            .map(|text| text.parse().expect("a number"))
            .collect();
        assert!(boxes::draw(it[0], it[1], it[2], it[3], &mut parts));
        let mut mask = vec![0; (it[1] * it[2]) as usize];
        for part in &parts {
            for y in part.top..part.bottom {
                for x in part.left..part.right {
                    mask[usize::from(y) * it[1] as usize + usize::from(x)] = part.alpha;
                }
            }
        }
        let text: String = mask.iter().map(|alpha| format!("{alpha:02x}")).collect();
        writeln!(out, "{text}").expect("a pipe");
    }
}
