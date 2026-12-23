//! Bytes to text, controls and sequences.
//!
//! The state machine is the one of DEC's terminals as described at <https://vt100.net/emu/dec_ansi_parser>, with
//! these changes: text is UTF-8, so C1 controls exist only in their 7-bit form; a colon separates subparameters; CAN and
//! SUB drop an OSC or DCS string; of the DCS strings only those that start with `$q` or `+q` are kept; and the other
//! strings (SOS, PM, APC) are skipped. Those with pictures are kept too if the host wants them: DCS with `q`, APC with
//! `G` and OSC 1337.
//!
//! All state between bytes is in [`Parser`], so it makes no difference how the input is cut into chunks.

/// How many parameters of a sequence are kept. The rest are dropped, and the sequence still runs.
pub(crate) const MAX_PARAMS: usize = 32;
const MAX_INTERMEDIATES: usize = 2;
/// How many bytes of an OSC or DCS string are kept.
pub(crate) const MAX_STRING: usize = 4096;
/// The same for OSC 52, whose string is what a program wants on the clipboard.
pub(crate) const MAX_COPY: usize = 1 << 20;
/// The same for a string with a picture.
pub(crate) const MAX_PICTURE: usize = 16 << 20;
/// How many bytes later lines that can pass are looked for again, as output with colours may never have them.
const PASS_AGAIN: usize = 16 << 10;
/// The most bytes that a sixel string can have before its `q`.
const MAX_SIXEL_PARAMS: usize = 32;

/// The parameters of a control sequence. A missing one is 0.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Params {
    values: [u16; MAX_PARAMS],
    /// Bit `i` is set if a colon, not a semicolon, comes before parameter `i`.
    colons: u32,
    len: usize,
    /// A separator has asked for one more parameter than fits.
    full: bool,
}

impl Params {
    fn new() -> Params {
        Params {
            values: [0; MAX_PARAMS],
            colons: 0,
            len: 0,
            full: false,
        }
    }

    /// Starts anew. A value is set to 0 when its parameter starts, so what the last sequence left stays for now.
    fn clear(&mut self) {
        self.values[0] = 0;
        self.colons = 0;
        self.len = 0;
        self.full = false;
    }

    fn digit(&mut self, digit: u8) {
        if self.full {
            return;
        }
        self.len = self.len.max(1);
        let value = &mut self.values[self.len - 1];
        *value = value.saturating_mul(10).saturating_add(u16::from(digit));
    }

    fn separator(&mut self, colon: bool) {
        let index = self.len.max(1);
        if index >= MAX_PARAMS {
            self.len = index;
            self.full = true;
            return;
        }
        if colon {
            self.colons |= 1 << index;
        }
        self.values[index] = 0;
        self.len = index + 1;
    }

    /// How many parameters there are, counting subparameters.
    pub(crate) fn len(&self) -> usize {
        self.len
    }

    /// Parameter `index`, or 0.
    pub(crate) fn get(&self, index: usize) -> u16 {
        if index < self.len {
            self.values[index]
        } else {
            0
        }
    }

    /// Parameter `index` as a count or a position that starts at 1.
    pub(crate) fn at_least_1(&self, index: usize) -> usize {
        usize::from(self.get(index).max(1))
    }

    /// The index after the last subparameter of the parameter at `start`.
    pub(crate) fn group_end(&self, start: usize) -> usize {
        let mut end = start + 1;
        while end < self.len && self.colons & (1 << end) != 0 {
            end += 1;
        }
        end
    }

    /// Whether any of them is a subparameter.
    pub(crate) fn has_groups(&self) -> bool {
        self.colons != 0
    }

    /// All of them, counting subparameters.
    #[inline]
    pub(crate) fn all(&self) -> &[u16] {
        &self.values[..self.len]
    }

    /// The parameters from `start` up to `end`.
    pub(crate) fn slice(&self, start: usize, end: usize) -> &[u16] {
        &self.values[start..end.min(self.len)]
    }
}

/// The bytes between the parameters and the final byte, or between ESC and the final byte.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Intermediates {
    bytes: [u8; MAX_INTERMEDIATES],
    len: usize,
    overflow: bool,
}

impl Intermediates {
    fn new() -> Intermediates {
        Intermediates {
            bytes: [0; MAX_INTERMEDIATES],
            len: 0,
            overflow: false,
        }
    }

    fn push(&mut self, byte: u8) {
        if self.len == MAX_INTERMEDIATES {
            self.overflow = true;
        } else {
            self.bytes[self.len] = byte;
            self.len += 1;
        }
    }

    pub(crate) fn as_slice(&self) -> &[u8] {
        &self.bytes[..self.len]
    }
}

/// What the parser finds.
pub(crate) trait Actions {
    /// Prints the text that `bytes` starts with, or some of it, and returns its length. That is 0 if they start with a
    /// C0 control, DEL or what isn't a whole well-formed character.
    fn print(&mut self, bytes: &[u8]) -> usize;
    /// A C0 control.
    fn control(&mut self, byte: u8);
    /// CR and LF, which end most lines, as one call.
    fn new_line(&mut self);
    /// Takes the lines at the start of `bytes`, after such a call, that would have left the screen again by the end of
    /// them. Returns their length and how far it looked.
    fn pass_lines(&mut self, bytes: &[u8]) -> (usize, usize);
    /// An escape sequence.
    fn escape(&mut self, intermediates: &[u8], last: u8);
    /// A control sequence. `private` is one of `<=>?`, or 0.
    fn csi(&mut self, private: u8, params: &Params, intermediates: &[u8], last: u8);
    /// SGR 0, which ends most colours, as a call of its own.
    fn plain(&mut self);
    /// An OSC string without its controls. `cut` says that more came than was kept.
    /// `bell` says that BEL ended it, not ESC.
    fn osc(&mut self, text: &[u8], cut: bool, bell: bool);
    /// A DCS string without its controls, if it starts with `$q` or `+q`.
    fn dcs(&mut self, text: &[u8]);
    /// What comes after the `q` of a DCS string without anything but numbers before it, without its controls.
    fn sixel(&mut self, text: &[u8], cut: bool);
    /// An APC string without its controls, if it starts with `G`.
    fn graphics(&mut self, text: &[u8], cut: bool);
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum State {
    Ground,
    Escape,
    EscapeIntermediate,
    CsiEntry,
    CsiParam,
    CsiIntermediate,
    CsiIgnore,
    /// OSC, which xterm also lets BEL end.
    Osc,
    /// DCS for as long as it can be one of those that count.
    Dcs,
    /// An OSC with a picture.
    File,
    Sixel,
    /// APC, before its first byte.
    Apc,
    Graphics,
    /// Another DCS, SOS, PM or APC.
    OtherString,
}

/// A character that is not complete yet.
#[derive(Clone, Copy, Debug)]
struct Partial {
    /// How many more bytes it needs. 0 if there is none.
    missing: u8,
    bits: u32,
    /// The range that the next byte has to be in.
    low: u8,
    high: u8,
}

const NO_PARTIAL: Partial = Partial {
    missing: 0,
    bits: 0,
    low: 0x80,
    high: 0xbf,
};

#[derive(Clone, Debug)]
pub(crate) struct Parser {
    state: State,
    partial: Partial,
    private: u8,
    params: Params,
    intermediates: Intermediates,
    /// What is kept of an OSC or DCS string.
    string: Vec<u8>,
    string_cut: bool,
    /// Whether strings with pictures are kept.
    pub(crate) pictures: bool,
}

impl Parser {
    pub(crate) fn new() -> Parser {
        Parser {
            state: State::Ground,
            partial: NO_PARTIAL,
            private: 0,
            params: Params::new(),
            intermediates: Intermediates::new(),
            string: Vec::new(),
            string_cut: false,
            pictures: false,
        }
    }

    pub(crate) fn feed<A: Actions>(&mut self, actions: &mut A, bytes: &[u8]) {
        let mut rest = bytes;
        // Lines that can pass are looked for when no more than this is left.
        let mut look = usize::MAX;
        while let [first, ..] = rest {
            if matches!(self.state, State::Ground) && self.partial.missing == 0 {
                let used = match *first {
                    0x1b => match rest {
                        [_, b'[', b'm', ..] => {
                            self.clear();
                            actions.plain();
                            3
                        }
                        [_, b'[', b'0', b'm', ..] => {
                            self.clear();
                            self.params.len = 1;
                            actions.plain();
                            4
                        }
                        _ => self.whole_csi(actions, rest),
                    },
                    0x20.. => actions.print(rest),
                    0x0d if matches!(rest, [_, 0x0a, ..]) => {
                        actions.new_line();
                        let after = &rest[2..];
                        if after.len() <= look {
                            let (passed, seen) = actions.pass_lines(after);
                            look = after.len().saturating_sub(seen.max(PASS_AGAIN));
                            2 + passed
                        } else {
                            2
                        }
                    }
                    control => {
                        actions.control(control);
                        1
                    }
                };
                if used > 0 {
                    rest = &rest[used..];
                    continue;
                }
            } else if matches!(self.state, State::File | State::Sixel | State::Graphics) {
                let used = self.picture(rest);
                if used > 0 {
                    rest = &rest[used..];
                    continue;
                }
            }
            self.byte(actions, *first);
            rest = &rest[1..];
        }
    }

    /// Keeps what is before the next control, as far as there is room, and returns its length.
    #[inline(never)]
    fn picture(&mut self, bytes: &[u8]) -> usize {
        let len = bytes.iter().position(|&byte| byte < 0x20);
        let len = len.unwrap_or(bytes.len());
        let kept = len.min(MAX_PICTURE.saturating_sub(self.string.len()));
        self.string.extend_from_slice(&bytes[..kept]);
        self.string_cut |= kept < len;
        len
    }

    /// Runs the control sequence that `bytes` starts with and returns its length, if all of it is there and it has
    /// nothing but parameters, no more than are kept. Otherwise 0: [`Parser::byte`] takes any sequence, and starts anew.
    fn whole_csi<A: Actions>(&mut self, actions: &mut A, bytes: &[u8]) -> usize {
        let [0x1b, b'[', after @ ..] = bytes else {
            return 0;
        };
        let mut rest = after;
        let mut private = 0;
        if let [first @ 0x3c..=0x3f, more @ ..] = rest {
            private = *first;
            rest = more;
        }
        let whole = rest.len();
        // The parameter that is being read, and how many are before it. In locals, as this runs for each byte.
        let mut value = 0u64;
        let mut index = 0;
        let mut colons = 0u32;
        while let [byte, more @ ..] = rest {
            let byte = *byte;
            let digit = u64::from(byte).wrapping_sub(u64::from(b'0'));
            if digit < 10 {
                // It fits, as the value before has 16 bits.
                value = value.wrapping_mul(10).wrapping_add(digit).min(0xffff);
                rest = more;
                continue;
            }
            let Some(place) = self.params.values.get_mut(index) else {
                return 0;
            };
            *place = value as u16;
            match byte {
                b';' => {}
                // After the last one that is kept this is lost, but then so is all the rest.
                b':' => colons |= 2u32.wrapping_shl(index as u32),
                0x40..=0x7e => {
                    // Without a single byte before the last one there is no parameter.
                    self.params.len = if rest.len() == whole { 0 } else { index + 1 };
                    self.params.colons = colons;
                    // As if it had come byte by byte.
                    self.private = private;
                    self.intermediates = Intermediates::new();
                    self.params.full = false;
                    actions.csi(private, &self.params, &[], byte);
                    return bytes.len() - more.len();
                }
                _ => return 0,
            }
            index += 1;
            value = 0;
            rest = more;
        }
        0
    }

    fn byte<A: Actions>(&mut self, actions: &mut A, byte: u8) {
        if self.state == State::Ground {
            self.ground(actions, byte);
            return;
        }
        match byte {
            0x1b => {
                // It starts ST, and any other sequence ends the string too.
                match self.state {
                    State::Osc | State::File => self.end_osc(actions, false),
                    State::Dcs => self.end_dcs(actions),
                    State::Sixel => {
                        actions.sixel(&self.string, self.string_cut);
                        self.drop_string();
                    }
                    State::Graphics => {
                        actions.graphics(&self.string, self.string_cut);
                        self.drop_string();
                    }
                    _ => {}
                }
                self.enter_escape();
            }
            // CAN and SUB end any sequence.
            0x18 | 0x1a => {
                self.state = State::Ground;
                self.drop_string();
                actions.control(byte);
            }
            _ => self.in_sequence(actions, byte),
        }
    }

    fn enter_escape(&mut self) {
        self.state = State::Escape;
        self.clear();
    }

    /// Forgets the last sequence.
    fn clear(&mut self) {
        self.private = 0;
        self.params.clear();
        self.intermediates = Intermediates::new();
    }

    /// Decodes UTF-8. Ill-formed input gives one U+FFFD for each maximal subpart, as the Unicode Standard recommends
    /// in section 3.9.
    fn ground<A: Actions>(&mut self, actions: &mut A, byte: u8) {
        if self.partial.missing > 0 {
            if byte >= self.partial.low && byte <= self.partial.high {
                let bits = (self.partial.bits << 6) | u32::from(byte & 0x3f);
                if self.partial.missing == 1 {
                    self.partial = NO_PARTIAL;
                    print_char(actions, char::from_u32(bits));
                } else {
                    self.partial = Partial {
                        missing: self.partial.missing - 1,
                        bits,
                        ..NO_PARTIAL
                    };
                }
                return;
            }
            self.partial = NO_PARTIAL;
            print_char(actions, None);
        }
        let (missing, bits, low, high) = match byte {
            0x1b => return self.enter_escape(),
            0x00..=0x1f => return actions.control(byte),
            0x20..=0x7e => return print_char(actions, Some(char::from(byte))),
            0x7f => return,
            0xc2..=0xdf => (1, byte & 0x1f, 0x80, 0xbf),
            0xe0 => (2, 0, 0xa0, 0xbf),
            0xed => (2, 0x0d, 0x80, 0x9f),
            0xe1..=0xef => (2, byte & 0x0f, 0x80, 0xbf),
            0xf0 => (3, 0, 0x90, 0xbf),
            0xf1..=0xf3 => (3, byte & 0x07, 0x80, 0xbf),
            0xf4 => (3, 4, 0x80, 0x8f),
            _ => return print_char(actions, None),
        };
        self.partial = Partial {
            missing,
            bits: u32::from(bits),
            low,
            high,
        };
    }

    /// A byte other than CAN, SUB and ESC, in any state but ground.
    fn in_sequence<A: Actions>(&mut self, actions: &mut A, byte: u8) {
        match self.state {
            State::Ground => {}
            State::Osc | State::File if byte == 0x07 => {
                self.end_osc(actions, true);
                self.state = State::Ground;
            }
            // `picture` takes all but the controls.
            State::File | State::Sixel | State::Graphics => {}
            State::Apc => {
                self.state = match byte {
                    0x00..=0x1f => State::Apc,
                    b'G' => State::Graphics,
                    _ => State::OtherString,
                };
            }
            State::Osc => match byte {
                0x00..=0x1f => {}
                _ if self.string.len() < MAX_STRING => {
                    self.string.push(byte);
                    if byte == b'=' && self.pictures && is_file(&self.string) {
                        self.state = State::File;
                    }
                }
                _ if self.string.len() < MAX_COPY && self.string.starts_with(b"52;") => {
                    self.string.push(byte);
                }
                _ => self.string_cut = true,
            },
            State::Dcs => {
                if byte >= 0x20 && self.string.len() < MAX_STRING {
                    self.string.push(byte);
                    match self.string[..] {
                        [b'$' | b'+'] | [b'$' | b'+', b'q', ..] => {}
                        [.., b'q'] if self.pictures => {
                            self.string.clear();
                            self.string_cut = false;
                            self.state = State::Sixel;
                        }
                        [b'0'..=b'9' | b';', .., b'0'..=b'9' | b';'] | [b'0'..=b'9' | b';']
                            if self.pictures && self.string.len() < MAX_SIXEL_PARAMS => {}
                        _ => {
                            self.string.clear();
                            self.state = State::OtherString;
                        }
                    }
                }
            }
            State::OtherString => {}
            _ if byte < 0x20 => actions.control(byte),
            // DEL and what isn't ASCII have no meaning inside a sequence.
            _ if byte >= 0x7f => {}
            State::Escape => match byte {
                0x20..=0x2f => {
                    self.intermediates.push(byte);
                    self.state = State::EscapeIntermediate;
                }
                b'[' => self.state = State::CsiEntry,
                b']' => {
                    self.string.clear();
                    self.string_cut = false;
                    self.state = State::Osc;
                }
                b'P' => {
                    self.string.clear();
                    self.state = State::Dcs;
                }
                b'_' if self.pictures => {
                    self.string.clear();
                    self.string_cut = false;
                    self.state = State::Apc;
                }
                b'X' | b'^' | b'_' => self.state = State::OtherString,
                _ => self.end_escape(actions, byte),
            },
            State::EscapeIntermediate => match byte {
                0x20..=0x2f => self.intermediates.push(byte),
                _ => self.end_escape(actions, byte),
            },
            State::CsiEntry | State::CsiParam => match byte {
                b'0'..=b'9' => {
                    self.params.digit(byte - b'0');
                    self.state = State::CsiParam;
                }
                b':' | b';' => {
                    self.params.separator(byte == b':');
                    self.state = State::CsiParam;
                }
                0x3c..=0x3f if self.state == State::CsiEntry => {
                    self.private = byte;
                    self.state = State::CsiParam;
                }
                0x3c..=0x3f => self.state = State::CsiIgnore,
                0x20..=0x2f => {
                    self.intermediates.push(byte);
                    self.state = State::CsiIntermediate;
                }
                _ => self.end_csi(actions, byte),
            },
            State::CsiIntermediate => match byte {
                0x20..=0x2f => self.intermediates.push(byte),
                0x30..=0x3f => self.state = State::CsiIgnore,
                _ => self.end_csi(actions, byte),
            },
            State::CsiIgnore => {
                if byte >= 0x40 {
                    self.state = State::Ground;
                }
            }
        }
    }

    fn end_escape<A: Actions>(&mut self, actions: &mut A, last: u8) {
        self.state = State::Ground;
        if !self.intermediates.overflow {
            actions.escape(self.intermediates.as_slice(), last);
        }
    }

    fn end_osc<A: Actions>(&mut self, actions: &mut A, bell: bool) {
        actions.osc(&self.string, self.string_cut, bell);
        self.drop_string();
        self.string_cut = false;
    }

    /// Empties the string, without the room that a long one took.
    fn drop_string(&mut self) {
        self.string.clear();
        self.string.shrink_to(MAX_STRING);
    }

    fn end_dcs<A: Actions>(&mut self, actions: &mut A) {
        if matches!(self.string[..], [b'$' | b'+', b'q', ..]) {
            actions.dcs(&self.string);
        }
        self.string.clear();
    }

    fn end_csi<A: Actions>(&mut self, actions: &mut A, last: u8) {
        self.state = State::Ground;
        if !self.intermediates.overflow {
            actions.csi(
                self.private,
                &self.params,
                self.intermediates.as_slice(),
                last,
            );
        }
    }
}

/// Whether an OSC string that starts like this has the bytes of a file.
fn is_file(start: &[u8]) -> bool {
    matches!(
        start,
        b"1337;File=" | b"1337;MultipartFile=" | b"1337;FilePart="
    )
}

/// Prints `ch`, or U+FFFD in place of what is none.
fn print_char<A: Actions>(actions: &mut A, ch: Option<char>) {
    let ch = ch.unwrap_or(char::REPLACEMENT_CHARACTER);
    actions.print(ch.encode_utf8(&mut [0; 4]).as_bytes());
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::utf8;

    #[derive(Default)]
    struct Log(String);

    impl Actions for Log {
        fn print(&mut self, bytes: &[u8]) -> usize {
            let mut at = 0;
            while let Some((ch, len)) = utf8::decode(&bytes[at..]) {
                self.0.push(ch);
                at += len;
            }
            at
        }

        fn new_line(&mut self) {
            self.control(0x0d);
            self.control(0x0a);
        }

        fn pass_lines(&mut self, _: &[u8]) -> (usize, usize) {
            (0, 0)
        }

        fn control(&mut self, byte: u8) {
            self.0.push_str(&format!("<{byte:02x}>"));
        }

        fn escape(&mut self, intermediates: &[u8], last: u8) {
            self.0
                .push_str(&format!("<ESC {intermediates:?} {}>", char::from(last)));
        }

        fn csi(&mut self, private: u8, params: &Params, intermediates: &[u8], last: u8) {
            if matches!(
                (private, params.all(), intermediates, last),
                (0, [] | [0], [], b'm')
            ) {
                return self.plain();
            }
            let mut text = String::new();
            for index in 0..params.len() {
                if index > 0 {
                    text.push(if params.colons & (1 << index) != 0 {
                        ':'
                    } else {
                        ';'
                    });
                }
                text.push_str(&params.get(index).to_string());
            }
            self.0.push_str(&format!(
                "<CSI {private} {text} {intermediates:?} {}>",
                char::from(last)
            ));
        }

        fn plain(&mut self) {
            self.0.push_str("<plain>");
        }

        fn osc(&mut self, text: &[u8], cut: bool, bell: bool) {
            let text = String::from_utf8_lossy(text);
            let (cut, bell) = (if cut { " cut" } else { "" }, if bell { "" } else { " ST" });
            self.0.push_str(&format!("<OSC {text}{cut}{bell}>"));
        }

        fn dcs(&mut self, text: &[u8]) {
            self.0
                .push_str(&format!("<DCS {}>", String::from_utf8_lossy(text)));
        }

        fn sixel(&mut self, text: &[u8], cut: bool) {
            let text = String::from_utf8_lossy(text);
            self.0.push_str(&format!("<sixel {text} {cut}>"));
        }

        fn graphics(&mut self, text: &[u8], cut: bool) {
            let text = String::from_utf8_lossy(text);
            self.0.push_str(&format!("<graphics {text} {cut}>"));
        }
    }

    fn log(bytes: &[u8]) -> String {
        log_with(bytes, false)
    }

    /// The log, checked to be the same for every way to cut the input in two and for single bytes.
    fn log_with(bytes: &[u8], pictures: bool) -> String {
        let run = |chunks: &[&[u8]]| {
            let mut parser = Parser::new();
            parser.pictures = pictures;
            let mut log = Log::default();
            for chunk in chunks {
                parser.feed(&mut log, chunk);
            }
            log.0
        };
        let whole = run(&[bytes]);
        for at in 0..=bytes.len() {
            assert_eq!(run(&[&bytes[..at], &bytes[at..]]), whole, "cut at {at}");
        }
        assert_eq!(run(&bytes.chunks(1).collect::<Vec<_>>()), whole);
        whole
    }

    #[test]
    fn text_and_ill_formed_text() {
        assert_eq!(log("aé한😀\u{7f}b".as_bytes()), "aé한😀b");
        // The example of table 3-8 in the Unicode Standard.
        assert_eq!(
            log(b"\x61\xf1\x80\x80\xe1\x80\xc2\x62\x80\x63\x80\xbf\x64"),
            "a\u{fffd}\u{fffd}\u{fffd}b\u{fffd}c\u{fffd}\u{fffd}d"
        );
        assert_eq!(log(b"\xc0\xaf"), "\u{fffd}\u{fffd}");
        assert_eq!(log(b"\xed\xa0\x80"), "\u{fffd}\u{fffd}\u{fffd}");
        assert_eq!(log(b"\xe2\x82\x1b[m"), "\u{fffd}<plain>");
        assert_eq!(log(b"\xe2\x82\n"), "\u{fffd}<0a>");
    }

    #[test]
    fn long_text() {
        for (ch, count) in [("é", 400), ("한", 300), ("😀", 200)] {
            for before in 0..4 {
                let text = "a".repeat(before) + &ch.repeat(count) + "\n";
                let mut log = Log::default();
                Parser::new().feed(&mut log, text.as_bytes());
                assert_eq!(log.0, text.replace('\n', "<0a>"));
            }
        }
        // Longer than any run, and all of it ill-formed.
        assert_eq!(log(&[0x80; 600]), "\u{fffd}".repeat(600));
    }

    #[test]
    fn sequences() {
        assert_eq!(log(b"\x1b[m\x1b[;m"), "<plain><CSI 0 0;0 [] m>");
        assert_eq!(log(b"\x1b[38:2::1:2:3;4m"), "<CSI 0 38:2:0:1:2:3;4 [] m>");
        assert_eq!(log(b"\x1b[?25$p"), "<CSI 63 25 [36] p>");
        assert_eq!(log(b"\x1b[99999A"), "<CSI 0 65535 [] A>");
        assert_eq!(log(b"\x1b(0\x1b7"), "<ESC [40] 0><ESC [] 7>");
        // A control inside a sequence runs at once.
        assert_eq!(log(b"\x1b[3\n1m"), "<0a><CSI 0 31 [] m>");
        // CAN and ESC cancel.
        assert_eq!(log(b"\x1b[3\x18m"), "<18>m");
        assert_eq!(log(b"\x1b[3\x1b[4m"), "<CSI 0 4 [] m>");
        // Malformed: a private marker or a digit where it can't be, and three intermediates.
        assert_eq!(log(b"\x1b[1?2mx\x1b[1 2mx\x1b[   qx\x1b   Fx"), "xxxx");
    }

    #[test]
    fn strings() {
        assert_eq!(log(b"\x1b]0;title\x07x"), "<OSC 0;title>x");
        assert_eq!(
            log("\x1b]0;제\n목\x1b\\x".as_bytes()),
            "<OSC 0;제목 ST><ESC [] \\>x"
        );
        // Another sequence ends it, and CAN drops it.
        assert_eq!(log(b"\x1b]0;a\x1b[mx"), "<OSC 0;a ST><plain>x");
        assert_eq!(log(b"\x1b]0;a\x18x\x1b]b\x07"), "<18>x<OSC b>");
        assert_eq!(log("\x1bPq\x07한\n\x1b\\x".as_bytes()), "<ESC [] \\>x");
        assert_eq!(log(b"\x1b_Gi=1\x18x"), "<18>x");
        // Of DCS strings, only two kinds.
        assert_eq!(log(b"\x1bP$q\nm\x07\x1b\\x"), "<DCS $qm><ESC [] \\>x");
        assert_eq!(log(b"\x1bP+q41;42\x1b[m"), "<DCS +q41;42><plain>");
        assert_eq!(log(b"\x1bP$qm\x18x"), "<18>x");
        assert_eq!(
            log(b"\x1bP$\x1b\\\x1bP1$qm\x1b\\x"),
            "<ESC [] \\><ESC [] \\>x"
        );
        assert_eq!(log(b"\x1bP$q\x1b\\x"), "<DCS $q><ESC [] \\>x");
    }

    #[test]
    fn strings_with_pictures() {
        let log = |bytes: &[u8]| log_with(bytes, true);
        assert_eq!(
            log(b"\x1b_Ga=T;QU\nJD\x1b\\x"),
            "<graphics a=T;QUJD false><ESC [] \\>x"
        );
        assert_eq!(log(b"\x1b_G\x18x\x1b_\x1b_Xa\x1b\\y"), "<18>x<ESC [] \\>y");
        assert_eq!(
            log(b"\x1bPq#1~-\x07\x1b\\"),
            "<sixel #1~- false><ESC [] \\>"
        );
        assert_eq!(log(b"\x1bP0;1;0q~\x1b[m"), "<sixel ~ false><plain>");
        // Not only numbers before the `q`, or too many.
        assert_eq!(
            log(b"\x1bP1$q~\x1b\\\x1bP1;1|q\x1b\\"),
            "<ESC [] \\><ESC [] \\>"
        );
        let long = "1".repeat(MAX_SIXEL_PARAMS);
        assert_eq!(
            log(format!("\x1bP{long}q~\x1b\\").as_bytes()),
            "<ESC [] \\>"
        );
        assert_eq!(log(b"\x1bP$qm\x1b\\"), "<DCS $qm><ESC [] \\>");
        assert_eq!(
            log(b"\x1b]1337;File=inline=1:QQ==\x07x\x1b]1337;FilePart=a\x1b\\"),
            "<OSC 1337;File=inline=1:QQ==>x<OSC 1337;FilePart=a ST><ESC [] \\>"
        );
        // Not without the host's word.
        assert_eq!(
            log_with(b"\x1bPq~\x1b\\\x1b_Ga=T\x1b\\", false),
            "<ESC [] \\><ESC [] \\>"
        );
    }

    #[test]
    fn a_picture_without_an_end() {
        for start in ["\x1b_G", "\x1bPq", "\x1b]1337;File="] {
            let mut parser = Parser::new();
            parser.pictures = true;
            let mut log = Log::default();
            parser.feed(&mut log, start.as_bytes());
            let part = [b'~'; 1 << 16];
            for _ in 0..(MAX_PICTURE >> 16) + 10 {
                parser.feed(&mut log, &part);
            }
            assert_eq!(parser.string.len(), MAX_PICTURE);
            parser.feed(&mut log, b"\x1b\\");
            assert!(log.0.contains(" true>") || log.0.contains(" cut ST>"));
            assert!(parser.string.capacity() <= MAX_STRING);
        }
    }

    #[test]
    fn long_strings_are_cut() {
        let kept = "a".repeat(MAX_STRING);
        for more in ["", "b", "bcd"] {
            let mut parser = Parser::new();
            let mut log = Log::default();
            parser.feed(&mut log, format!("\x1b]{kept}{more}").as_bytes());
            assert_eq!(parser.string.len(), MAX_STRING);
            parser.feed(&mut log, b"\x07\x1b]e\x07");
            let cut = if more.is_empty() { "" } else { " cut" };
            assert_eq!(log.0, format!("<OSC {kept}{cut}><OSC e>"));
        }
        let mut parser = Parser::new();
        let mut log = Log::default();
        parser.feed(&mut log, format!("\x1bP$q{kept}{kept}").as_bytes());
        assert_eq!(parser.string.len(), MAX_STRING);
        // One that doesn't count takes no room.
        parser.feed(&mut log, format!("\x18\x1bPq{kept}").as_bytes());
        assert_eq!((parser.string.len(), log.0.as_str()), (0, "<18>"));
    }

    #[test]
    fn a_long_string_leaves_no_room_behind() {
        let long = format!("\x1b]52;c;{}", "a".repeat(MAX_COPY * 2));
        for end in ["\x07", "\x1b\\", "\x18"] {
            let mut parser = Parser::new();
            parser.feed(&mut Log::default(), long.as_bytes());
            assert_eq!(parser.string.len(), MAX_COPY);
            parser.feed(&mut Log::default(), end.as_bytes());
            assert!(parser.string.capacity() <= MAX_STRING, "{end:?}");
        }
    }

    #[test]
    fn extra_parameters_are_dropped() {
        let mut input = String::from("\x1b[");
        for index in 1..=40 {
            input.push_str(&format!("{index};"));
        }
        input.push('m');
        let kept: Vec<String> = (1..=MAX_PARAMS).map(|value| value.to_string()).collect();
        assert_eq!(
            log(input.as_bytes()),
            format!("<CSI 0 {} [] m>", kept.join(";"))
        );
    }
}
