//! For `web/tools/compare-keys.mjs`: reads events, one in a line, and prints what each sends.
use std::io::{BufRead, Write};
use yeoul_native::keys::{self, Encoded, Encoding, Key, Kind, Pointer, Settings};

fn main() {
    let mut out = std::io::BufWriter::new(std::io::stdout().lock());
    for line in std::io::stdin().lock().lines() {
        let line = line.expect("a line");
        let at: Vec<&str> = line.split('\t').collect();
        let number = |index: usize| at[index].parse::<u32>().expect("a number");
        let answer = if at[0] == "mouse" {
            let pointer = [Pointer::Down, Pointer::Up, Pointer::Move][number(1) as usize];
            let encoding = [Encoding::Default, Encoding::Utf8, Encoding::Sgr][number(6) as usize];
            Encoded::Send(keys::mouse(
                pointer,
                number(2),
                number(3),
                number(4),
                number(5),
                encoding,
            ))
        } else {
            let bits = number(5);
            let settings = Settings {
                application_cursor: bits & 1 != 0,
                linefeed_newline: bits & 2 != 0,
                mac: bits & 4 != 0,
                option_is_meta: bits & 8 != 0,
                modify_other_keys: number(6) as u8,
                kitty: number(7) as u8,
            };
            let kind = [Kind::Down, Kind::Repeat, Kind::Up][number(4) as usize];
            keys::key(
                Key {
                    key: at[1],
                    code: at[2],
                    modifiers: number(3),
                    kind,
                },
                &settings,
            )
        };
        let answer = match answer {
            Encoded::None => "none".to_owned(),
            Encoded::Text => "text".to_owned(),
            Encoded::Send(text) => format!(
                "send {}",
                text.chars()
                    .map(|ch| u32::from(ch).to_string())
                    .collect::<Vec<_>>()
                    .join(" ")
            ),
        };
        writeln!(out, "{answer}").expect("the output");
    }
}
