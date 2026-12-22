//! Random programs.

use std::fmt;

/// One step.
#[derive(Clone, PartialEq, Eq)]
pub enum Op {
    Text(String),
    Control(u8),
    /// What comes after ESC.
    Escape(&'static str),
    Csi {
        /// One of `<=>?`, or empty.
        private: &'static str,
        params: String,
        last: char,
    },
    /// OSC, ended by BEL or by ST.
    Osc {
        text: String,
        bell: bool,
    },
    Resize(usize, usize),
}

impl Op {
    /// What to feed. Empty for a resize.
    #[must_use]
    pub fn bytes(&self) -> Vec<u8> {
        match self {
            Op::Text(text) => text.clone().into_bytes(),
            Op::Control(byte) => vec![*byte],
            Op::Escape(rest) => format!("\x1b{rest}").into_bytes(),
            Op::Csi {
                private,
                params,
                last,
            } => format!("\x1b[{private}{params}{last}").into_bytes(),
            Op::Osc { text, bell } => {
                format!("\x1b]{text}{}", if *bell { "\x07" } else { "\x1b\\" }).into_bytes()
            }
            Op::Resize(..) => Vec::new(),
        }
    }

    /// REP.
    #[must_use]
    pub fn repeat(count: usize) -> Op {
        csi(count.to_string(), 'b')
    }

    #[must_use]
    pub fn is_repeat(&self) -> bool {
        matches!(
            self,
            Op::Csi {
                private: "",
                last: 'b',
                ..
            }
        )
    }

    /// Parameter `index` of a control sequence, or 0.
    #[must_use]
    pub fn param(&self, index: usize) -> usize {
        match self {
            Op::Csi { params, .. } => params
                .split(';')
                .nth(index)
                .and_then(|param| param.parse().ok())
                .unwrap_or(0),
            _ => 0,
        }
    }
}

impl fmt::Debug for Op {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Op::Resize(cols, rows) => write!(f, "resize {cols}x{rows}"),
            _ => write!(f, "{:?}", String::from_utf8_lossy(&self.bytes())),
        }
    }
}

#[derive(Clone, Debug)]
pub struct Program {
    pub cols: usize,
    pub rows: usize,
    pub scrollback: usize,
    pub ops: Vec<Op>,
}

/// SplitMix64.
pub struct Random(u64);

impl Random {
    #[must_use]
    pub fn new(seed: u64) -> Random {
        Random(seed)
    }

    fn draw(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(0x9e37_79b9_7f4a_7c15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
        z ^ (z >> 31)
    }

    /// A number below `end`.
    pub fn below(&mut self, end: usize) -> usize {
        (self.draw() % end as u64) as usize
    }

    pub fn pick<'a, T: ?Sized>(&mut self, all: &[&'a T]) -> &'a T {
        all[self.below(all.len())]
    }
}

/// Which kinds of steps a program may have.
#[derive(Clone, Copy, Debug)]
pub struct Kinds {
    pub wide: bool,
    pub resize: bool,
    pub alt: bool,
    /// What only this library has, so nothing to compare.
    pub own: bool,
}

impl Kinds {
    pub const ALL: Kinds = Kinds {
        wide: true,
        resize: true,
        alt: true,
        own: false,
    };
    pub const OWN: Kinds = Kinds {
        own: true,
        ..Kinds::ALL
    };
}

/// Parts of clusters, and whole ones.
const CLUSTERS: [&str; 24] = [
    "\u{200d}",
    "\u{fe0f}",
    "\u{fe0e}",
    "\u{301}",
    "\u{93f}",
    "\u{94d}",
    "\u{ff9e}",
    "\u{600}",
    "\u{ad}",
    "🏽",
    "🇰",
    "🇷",
    "❤",
    "❤\u{fe0f}",
    "1\u{fe0f}\u{20e3}",
    "👩",
    "👩\u{200d}💻",
    "क",
    "\u{1112}",
    "\u{1161}",
    "\u{11ab}",
    "하",
    "a",
    "한",
];

/// A step that only this library knows.
fn own(random: &mut Random) -> Op {
    match random.below(22) {
        0 => Op::Csi {
            private: "?",
            params: String::from("2027"),
            last: if random.below(4) > 0 { 'h' } else { 'l' },
        },
        8 => mode(random, "?", &["2026"]),
        9 => Op::Escape(random.pick(&[
            "P$qm\x1b\\",
            "P$qr\x1b\\",
            "P$q q\x1b\\",
            "P$qx\x1b\\",
            "P+q436F;5\x1b\\",
            "[=c",
            "[>q",
            "[?2026$p",
            "[?2027$p",
        ])),
        15 | 16 => {
            if random.below(6) == 0 {
                mode(random, "?", &["69"])
            } else {
                Op::Csi {
                    private: "",
                    params: format!("{};{}", random.below(8), random.below(16)),
                    last: 's',
                }
            }
        }
        17 => Op::Csi {
            private: "?",
            params: String::from("69"),
            last: 'h',
        },
        18 => Op::Escape(random.pick(&["6", "9", "P$qs\x1b\\", "P$q*x\x1b\\", "[2*x", "[*x"])),
        19 => csi(format!("{}'", random.below(5)), *random.pick(&[&'}', &'~'])),
        20 | 21 => {
            // Four borders, or a character before them, or a place after them.
            let last = *random.pick(&[&'x', &'z', &'{', &'v', &'v', &'r', &'t']);
            let mut params = String::new();
            if last == 'x' {
                params.push_str(random.pick(&["42;", "42;", ";", "233;", "31;"]));
            }
            for _ in 0..2 {
                params.push_str(&format!("{};{};", random.below(5), random.below(8)));
            }
            match last {
                'v' => params.push_str(&format!("1;{};{}", random.below(9), random.below(16))),
                'r' | 't' => params.push_str(random.pick(&["", "0", "1", "4;7", "5;22", "24"])),
                _ => {
                    params.pop();
                }
            }
            csi(params + "$", last)
        }
        11 => Op::Escape(random.pick(&[
            "[\"q", "[1\"q", "[1\"q", "[2\"q", "(A", ")A", "[5;53m", "[25m", "[55m",
        ])),
        12 | 13 => Op::Csi {
            private: "?",
            params: random.pick(&["", "0", "1", "2", "3"]).to_owned(),
            last: *random.pick(&[&'J', &'K']),
        },
        14 => Op::Csi {
            private: "?",
            params: random
                .pick(&[
                    "1",
                    "6",
                    "7",
                    "1;6;7",
                    "1000;1002",
                    "1049",
                    "2027",
                    "25;9999",
                ])
                .to_owned(),
            last: *random.pick(&[&'s', &'r']),
        },
        10 => Op::Osc {
            text: random
                .pick(&[
                    "4;1;?",
                    "4;1;#123;2;?;1;?",
                    "10;?;?;?",
                    "11;rgb:1/2/3",
                    "12;#fedcba",
                    "104",
                    "104;1",
                    "110",
                    "111",
                    "133;A",
                    "133;L;x",
                    "133;B",
                ])
                .to_owned(),
            bell: random.below(2) == 0,
        },
        1 => csi(String::from("!"), 'p'),
        _ => {
            let len = 1 + random.below(8);
            Op::Text((0..len).map(|_| random.pick(&CLUSTERS)).collect())
        }
    }
}

fn text(random: &mut Random, kinds: Kinds) -> String {
    let most = if random.below(4) == 0 { 30 } else { 6 };
    let len = 1 + random.below(most);
    let mut text = String::new();
    for _ in 0..len {
        let ch = match random.below(if kinds.wide { 12 } else { 8 }) {
            0 => ' ',
            1..=7 => char::from(b'a' + random.below(26) as u8),
            8 | 9 => random
                .pick(&["한", "글", "漢", "😀", "Ａ"])
                .chars()
                .next()
                .unwrap_or(' '),
            10 => random
                .pick(&["\u{301}", "\u{200d}", "\u{fe0f}"])
                .chars()
                .next()
                .unwrap_or(' '),
            _ => 'é',
        };
        text.push(ch);
    }
    text
}

const SGR: [&str; 38] = [
    "",
    "0",
    "1",
    "2",
    "3",
    "4",
    "7",
    "8",
    "9",
    "22",
    "23",
    "24",
    "27",
    "28",
    "29",
    "31",
    "42",
    "95",
    "106",
    "39",
    "49",
    "38;5;200",
    "48;5;17",
    "38;2;1;2;3",
    "48;2;4;5;6",
    "38:5:9",
    "48:2::7:8:9",
    "38:2:7:8:9",
    "4:0",
    "4:1",
    "4:2",
    "4:3",
    "4:4",
    "4:5",
    "58;5;3",
    "58:2::1:1:1",
    "59",
    "1;31;44;4",
];

fn csi(params: String, last: char) -> Op {
    Op::Csi {
        private: "",
        params,
        last,
    }
}

fn mode(random: &mut Random, private: &'static str, all: &[&'static str]) -> Op {
    Op::Csi {
        private,
        params: random.pick(all).to_owned(),
        last: if random.below(2) == 0 { 'h' } else { 'l' },
    }
}

/// What the host hears of, and links.
fn host(random: &mut Random) -> Op {
    let (private, params, last) = match random.below(12) {
        0..=2 => {
            let text = random.pick(&["0;one", "2;two", "2;", "2;a;b", "0;제목", "1;icon", "2;x"]);
            return Op::Osc {
                text: text.to_owned(),
                bell: random.below(2) == 0,
            };
        }
        3..=6 => {
            let text = random.pick(&[
                "8;;",
                "8;;http://a",
                "8;;http://b;c",
                "8;id=1;http://a",
                "8;id=1;http://b",
                "8;x=y:id=2;http://a",
            ]);
            return Op::Osc {
                text: text.to_owned(),
                bell: random.below(2) == 0,
            };
        }
        7 => ("", *random.pick(&[&"5", &"6"]), "n"),
        8 => {
            let mode = random.pick(&[
                "1", "6", "7", "25", "1000", "1002", "1003", "1004", "1005", "1006", "1007",
                "1049", "2004", "9999",
            ]);
            ("?", mode, "$p")
        }
        9 => ("", random.pick(&["4", "20", "99"]), "$p"),
        10 if random.below(2) == 0 => ("?", "", "u"),
        10 => (
            "",
            random.pick(&["18", "22;0", "22;2", "23;0", "23;0"]),
            "t",
        ),
        _ => (
            "",
            random.pick(&["", "0", "1", "2", "3", "4", "5", "6"]),
            " q",
        ),
    };
    Op::Csi {
        private,
        params: params.to_owned() + &last[..last.len() - 1],
        last: char::from(last.as_bytes()[last.len() - 1]),
    }
}

fn step(random: &mut Random, kinds: Kinds, cols: usize, rows: usize) -> Op {
    let count = |random: &mut Random, most: usize| match random.below(5) {
        0 => String::new(),
        1 => String::from("0"),
        2 => String::from("1"),
        _ => (1 + random.below(most + 2)).to_string(),
    };
    if kinds.own && random.below(3) == 0 {
        return own(random);
    }
    match random.below(100) {
        0..=5 => host(random),
        6..=29 => Op::Text(text(random, kinds)),
        30..=39 => Op::Control(*random.pick(&[
            &b'\n', &b'\n', &b'\r', &b'\r', &0x08, &b'\t', &0x0b, &0x0e, &0x0f, &0x07,
        ])),
        40..=46 => csi(
            format!("{};{}", count(random, rows), count(random, cols)),
            'H',
        ),
        47..=54 => {
            let last = *random.pick(&[&'A', &'B', &'E', &'F', &'d', &'e']);
            csi(count(random, rows), last)
        }
        55..=60 => {
            let last = *random.pick(&[&'C', &'D', &'G', &'`', &'a', &'I', &'Z']);
            csi(count(random, cols), last)
        }
        61..=66 => {
            let last = *random.pick(&[&'@', &'P', &'X', &'b']);
            csi(count(random, cols), last)
        }
        67..=71 => {
            let last = *random.pick(&[&'L', &'M', &'S', &'T']);
            csi(count(random, rows), last)
        }
        72..=75 => {
            let last = *random.pick(&[&'J', &'K']);
            csi(random.pick(&["", "0", "1", "2", "3"]).to_owned(), last)
        }
        76..=81 => csi(random.pick(&SGR.each_ref().map(|sgr| *sgr)).to_owned(), 'm'),
        82..=84 => csi(
            format!("{};{}", count(random, rows), count(random, rows)),
            'r',
        ),
        85..=87 => Op::Escape(random.pick(&[
            "7", "8", "D", "E", "M", "H", "=", ">", "(0", "(B", ")0", ")B", "#8", "c",
        ])),
        88 => csi(random.pick(&["0", "3"]).to_owned(), 'g'),
        89 => csi(String::new(), *random.pick(&[&'s', &'u'])),
        90 | 91 => mode(random, "", &["4", "20"]),
        92 | 93 => mode(
            random,
            "?",
            &[
                "1", "6", "6", "7", "7", "25", "1000", "1002", "1003", "1004", "1005", "1006",
                "1007", "2004",
            ],
        ),
        94 => Op::Csi {
            private: random.pick(&[">", "<", "="]),
            params: random.pick(&["", "1", "3", "5;1", "8;2", "1;3"]).to_owned(),
            last: 'u',
        },
        95 | 96 if kinds.alt => mode(random, "?", &["1049"]),
        97..=99 if kinds.resize => Op::Resize(2 + random.below(14), 1 + random.below(8)),
        _ => Op::Text(text(random, kinds)),
    }
}

/// The program for a seed.
#[must_use]
pub fn random(seed: u64, kinds: Kinds, len: usize) -> Program {
    let mut random = Random::new(seed);
    let cols = 2 + random.below(14);
    let rows = 1 + random.below(8);
    let scrollback = *random.pick(&[&0, &3, &crate::LARGE]);
    let mut size = (cols, rows);
    let mut ops = Vec::new();
    for _ in 0..1 + random.below(len) {
        let op = step(&mut random, kinds, size.0, size.1);
        if let Op::Resize(cols, rows) = op {
            size = (cols, rows);
        }
        ops.push(op);
    }
    Program {
        cols,
        rows,
        scrollback,
        ops,
    }
}
