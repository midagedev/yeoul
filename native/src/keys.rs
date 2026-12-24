//! What a key, a paste and the mouse send to the program. The same rules as `web/view/src/keys.ts`, which has the sources;
//! `web/tools/compare-keys.mjs` compares the two.
//!
//! A key has two names, those of the web: `key` is what it does ("a", "Enter", "ArrowUp") and `code` where it is ("KeyA").

use yeoul::Modes;

/// Modifiers of a key, as bits. The first four are also those of the protocols.
pub const SHIFT: u32 = 1;
/// Alt, or Option on a Mac.
pub const ALT: u32 = 2;
/// Ctrl.
pub const CTRL: u32 = 4;
/// Command, or the Windows key.
pub const META: u32 = 8;
/// AltGr.
pub const ALT_GRAPH: u32 = 16;
/// Caps Lock is on.
pub const CAPS_LOCK: u32 = 32;
/// Num Lock is on.
pub const NUM_LOCK: u32 = 64;

/// What happened to a key.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    /// It went down.
    Down,
    /// It is held.
    Repeat,
    /// It went up.
    Up,
}

/// A key event.
#[derive(Clone, Copy, Debug)]
pub struct Key<'a> {
    /// What it does.
    pub key: &'a str,
    /// Where it is.
    pub code: &'a str,
    /// The bits above.
    pub modifiers: u32,
    /// What happened.
    pub kind: Kind,
}

/// What the program has asked for, and what the keyboard is like.
#[derive(Clone, Copy, Debug, Default)]
pub struct Settings {
    /// The arrows and Home and End send other sequences.
    pub application_cursor: bool,
    /// Enter sends a line feed too.
    pub linefeed_newline: bool,
    /// xterm's modifyOtherKeys, 0 to 2.
    pub modify_other_keys: u8,
    /// The flags of kitty's protocol.
    pub kitty: u8,
    /// A Mac's keyboard.
    pub mac: bool,
    /// On a Mac: Option is Alt and types nothing.
    pub option_is_meta: bool,
}

impl Settings {
    /// Those of a terminal.
    #[must_use]
    pub fn of(modes: Modes, kitty: u8, mac: bool, option_is_meta: bool) -> Settings {
        Settings {
            application_cursor: modes.application_cursor,
            linefeed_newline: modes.linefeed_newline,
            modify_other_keys: modes.modify_other_keys,
            kitty,
            mac,
            option_is_meta,
        }
    }
}

/// What to do with a key.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Encoded {
    /// Nothing.
    None,
    /// It types text, which comes from the platform: so dead keys and input methods have one way only.
    Text,
    /// Send this.
    Send(String),
}

/// Keys that end in a letter: CSI 1 ; modifiers letter.
fn letter(key: &str) -> Option<char> {
    Some(match key {
        "ArrowUp" => 'A',
        "ArrowDown" => 'B',
        "ArrowRight" => 'C',
        "ArrowLeft" => 'D',
        "Home" => 'H',
        "End" => 'F',
        "F1" => 'P',
        "F2" => 'Q',
        "F3" => 'R',
        "F4" => 'S',
        _ => return None,
    })
}

/// Keys that end in a tilde: CSI number ; modifiers ~.
fn number(key: &str) -> Option<u32> {
    Some(match key {
        "Insert" => 2,
        "Delete" => 3,
        "PageUp" => 5,
        "PageDown" => 6,
        "F5" => 15,
        "F6" => 17,
        "F7" => 18,
        "F8" => 19,
        "F9" => 20,
        "F10" => 21,
        "F11" => 23,
        "F12" => 24,
        "F13" => 25,
        "F14" => 26,
        "F15" => 28,
        "F16" => 29,
        "F17" => 31,
        "F18" => 32,
        "F19" => 33,
        "F20" => 34,
        _ => return None,
    })
}

/// Keys that have a character of their own.
fn control_key(key: &str) -> Option<char> {
    Some(match key {
        "Escape" => '\x1b',
        "Enter" => '\r',
        "Tab" => '\t',
        "Backspace" => '\x7f',
        _ => return None,
    })
}

/// Numbers that only kitty's protocol has.
fn kitty_key(key: &str) -> Option<u32> {
    if let Some(at) = key.strip_prefix('F').and_then(|at| at.parse::<u32>().ok()) {
        return (13..=24).contains(&at).then(|| 57376 + at - 13);
    }
    let all = [
        "CapsLock",
        "ScrollLock",
        "NumLock",
        "PrintScreen",
        "Pause",
        "ContextMenu",
    ];
    all.iter()
        .position(|&name| name == key)
        .map(|at| 57358 + at as u32)
}

fn kitty_modifier(key: &str, code: &str) -> Option<u32> {
    if !matches!(
        key,
        "Shift" | "Control" | "Alt" | "AltGraph" | "Meta" | "OS"
    ) {
        return None;
    }
    Some(match code {
        "ShiftLeft" => 57441,
        "ControlLeft" => 57442,
        "AltLeft" => 57443,
        "MetaLeft" => 57444,
        "ShiftRight" => 57447,
        "ControlRight" => 57448,
        "AltRight" => 57449,
        "MetaRight" => 57450,
        _ => return None,
    })
}

/// Keys of the number block by what they do.
fn kitty_pad(key: &str) -> Option<u32> {
    if let [digit @ b'0'..=b'9'] = key.as_bytes() {
        return Some(57399 + u32::from(digit - b'0'));
    }
    Some(match key {
        "." | "," => 57409,
        "/" => 57410,
        "*" => 57411,
        "-" => 57412,
        "+" => 57413,
        "Enter" => 57414,
        "=" => 57415,
        "ArrowLeft" => 57417,
        "ArrowRight" => 57418,
        "ArrowUp" => 57419,
        "ArrowDown" => 57420,
        "PageUp" => 57421,
        "PageDown" => 57422,
        "Home" => 57423,
        "End" => 57424,
        "Insert" => 57425,
        "Delete" => 57426,
        "Clear" => 57427,
        _ => return None,
    })
}

/// What a key of a US keyboard types, without and with Shift.
fn us(code: &str) -> Option<(char, char)> {
    if let Some([letter @ b'A'..=b'Z']) = code.strip_prefix("Key").map(str::as_bytes) {
        return Some((char::from(letter.to_ascii_lowercase()), char::from(*letter)));
    }
    if let Some([digit @ b'0'..=b'9']) = code.strip_prefix("Digit").map(str::as_bytes) {
        return Some((
            char::from(*digit),
            char::from(b")!@#$%^&*("[usize::from(digit - b'0')]),
        ));
    }
    Some(match code {
        "Backquote" => ('`', '~'),
        "Minus" => ('-', '_'),
        "Equal" => ('=', '+'),
        "BracketLeft" => ('[', '{'),
        "BracketRight" => (']', '}'),
        "Backslash" => ('\\', '|'),
        "Semicolon" => (';', ':'),
        "Quote" => ('\'', '"'),
        "Comma" => (',', '<'),
        "Period" => ('.', '>'),
        "Slash" => ('/', '?'),
        "Space" => (' ', ' '),
        _ => return None,
    })
}

fn only(text: &str) -> Option<char> {
    let mut chars = text.chars();
    let first = chars.next()?;
    chars.next().is_none().then_some(first)
}

fn lower(ch: char) -> char {
    ch.to_lowercase().next().unwrap_or(ch)
}

impl Key<'_> {
    fn has(&self, modifier: u32) -> bool {
        self.modifiers & modifier != 0
    }

    /// The character of a key for a shortcut. In a layout of another script, Hangul for one, it is that of a US keyboard.
    fn character(&self) -> Option<char> {
        let typed = only(self.key);
        if typed.is_some_and(|ch| ch < '\u{250}') {
            return typed;
        }
        us(self.code)
            .map(|(plain, shifted)| if self.has(SHIFT) { shifted } else { plain })
            .or(typed)
    }

    /// The same without Shift.
    fn plain_character(&self) -> Option<char> {
        let typed = self.character()?;
        let small = lower(typed);
        if !self.has(SHIFT) || small != typed {
            return Some(small);
        }
        // The other character of the key, if the keyboard is like a US one there.
        Some(
            us(self.code)
                .filter(|&(_, shifted)| shifted == typed)
                .map_or(typed, |(plain, _)| plain),
        )
    }

    /// Whether AltGr, or Ctrl with Alt in its place, types this character.
    fn is_alt_graph(&self, mac: bool) -> bool {
        if mac {
            return false;
        }
        // Windows reports AltGr as both. What it types isn't what the key alone would.
        let other = only(self.key).is_some_and(|ch| !ch.is_ascii_alphanumeric() && ch != ' ');
        self.has(ALT_GRAPH) || (self.has(CTRL) && self.has(ALT) && other)
    }
}

/// The control character of Ctrl with a character.
fn control(ch: char) -> Option<char> {
    let upper = ch.to_uppercase().next().unwrap_or(ch);
    if ('@'..='_').contains(&upper) {
        return char::from_u32(upper as u32 - 64);
    }
    // As a VT220 has them, whose keyboard couldn't type all of these otherwise.
    Some(match ch {
        ' ' | '2' => '\0',
        '3' => '\x1b',
        '4' => '\x1c',
        '5' => '\x1d',
        '6' => '\x1e',
        '7' | '/' | '-' => '\x1f',
        '8' | '?' => '\x7f',
        _ => return None,
    })
}

/// What a key sends.
#[must_use]
pub fn key(key: Key, settings: &Settings) -> Encoded {
    // An input method has the key, or a dead key waits for the next one.
    if matches!(key.key, "Process" | "Dead" | "Unidentified") {
        return Encoded::Text;
    }
    let types = only(key.key).is_some();
    let alt_graph = types && key.is_alt_graph(settings.mac);
    let mods = if alt_graph {
        key.modifiers & SHIFT
    } else {
        key.modifiers & 15
    };
    // Option types characters of its own.
    let option =
        settings.mac && !settings.option_is_meta && types && key.has(ALT) && !key.has(CTRL);
    if (option || alt_graph) && settings.kitty & 8 == 0 {
        return if key.kind == Kind::Up {
            Encoded::None
        } else {
            Encoded::Text
        };
    }
    if settings.kitty != 0 {
        return kitty(key, mods, settings, types);
    }
    // Shortcuts of the system are not for the program.
    if key.kind == Kind::Up || mods & META != 0 {
        return Encoded::None;
    }
    legacy(key, mods, settings, types)
}

fn legacy(key: Key, mods: u32, settings: &Settings, types: bool) -> Encoded {
    let send = |text: String| Encoded::Send(text);
    let level = settings.modify_other_keys;
    let other = |code: char| send(format!("\x1b[27;{};{}~", mods + 1, u32::from(code)));
    let alt = if mods & ALT != 0 { "\x1b" } else { "" };

    if let Some(letter) = letter(key.key) {
        if mods == ALT && matches!(key.key, "ArrowLeft" | "ArrowRight") {
            let word = if key.key == "ArrowLeft" { 'b' } else { 'f' };
            return send(if settings.mac {
                format!("\x1b{word}")
            } else {
                format!("\x1b[1;5{letter}")
            });
        }
        if mods != 0 {
            return send(format!("\x1b[1;{}{letter}", mods + 1));
        }
        let single = key.key.starts_with('F') || settings.application_cursor;
        return send(format!("\x1b{}{letter}", if single { 'O' } else { '[' }));
    }
    if let Some(number) = number(key.key) {
        return send(if mods == 0 {
            format!("\x1b[{number}~")
        } else {
            format!("\x1b[{number};{}~", mods + 1)
        });
    }
    if let Some(code) = control_key(key.key) {
        if key.key == "Tab" && mods == SHIFT {
            return send("\x1b[Z".into());
        }
        if mods != 0 && (level == 2 || (level == 1 && key.key == "Enter")) {
            return other(code);
        }
        return send(match key.key {
            "Backspace" if mods & CTRL != 0 => format!("{alt}\x08"),
            "Enter" if settings.linefeed_newline => format!("{alt}\r\n"),
            _ => format!("{alt}{code}"),
        });
    }
    if !types {
        return Encoded::None;
    }
    if mods & (ALT | CTRL) == 0 {
        return Encoded::Text;
    }
    let place = if settings.mac && mods & ALT != 0 {
        us(key.code)
    } else {
        None
    };
    let place = place.map(|(plain, shifted)| if mods & SHIFT != 0 { shifted } else { plain });
    let Some(ch) = place.or_else(|| key.character()) else {
        return Encoded::None;
    };
    let byte = if mods & CTRL != 0 { control(ch) } else { None };
    if level == 2 || (level == 1 && mods & CTRL != 0 && byte.is_none()) {
        return other(ch);
    }
    if mods & CTRL != 0 {
        return send(format!("{alt}{}", byte.unwrap_or(ch)));
    }
    send(format!("\x1b{ch}"))
}

fn kitty(key: Key, mods: u32, settings: &Settings, types: bool) -> Encoded {
    let flag = |bit: u8| settings.kitty & bit != 0;
    let (events, alternates, all, texts) = (flag(2), flag(4), flag(8), flag(16));
    if key.kind == Kind::Up && !events {
        return Encoded::None;
    }
    // Shortcuts of the system stay its own unless the program wants every key.
    if mods & META != 0 && !all {
        return Encoded::None;
    }
    let mut bits = mods;
    if all {
        bits |= if key.has(CAPS_LOCK) { 64 } else { 0 } | if key.has(NUM_LOCK) { 128 } else { 0 };
    }
    let kind = match key.kind {
        Kind::Repeat if events => ":2",
        Kind::Up if events => ":3",
        _ => "",
    };
    let suffix = if bits != 0 || !kind.is_empty() {
        format!(";{}{kind}", bits + 1)
    } else {
        String::new()
    };
    let functional = |first: u32, last: char| Encoded::Send(format!("\x1b[{first}{suffix}{last}"));

    if let Some(modifier) = kitty_modifier(key.key, key.code) {
        return if all {
            functional(modifier, 'u')
        } else {
            Encoded::None
        };
    }
    if key.code.starts_with("Numpad")
        && let Some(pad) = kitty_pad(key.key)
        && (all || !types || mods & (ALT | CTRL) != 0)
    {
        return functional(pad, 'u');
    }
    // F3 has a number here, as its letter is that of the answer about the cursor.
    if key.key == "F3" {
        return functional(13, '~');
    }
    if let Some(letter) = letter(key.key) {
        if suffix.is_empty() {
            let single = settings.application_cursor && !key.key.starts_with('F');
            return Encoded::Send(format!("\x1b{}{letter}", if single { 'O' } else { '[' }));
        }
        return Encoded::Send(format!("\x1b[1{suffix}{letter}"));
    }
    if let Some(code) = kitty_key(key.key) {
        return if all || !key.key.ends_with("Lock") {
            functional(code, 'u')
        } else {
            Encoded::None
        };
    }
    if let Some(number) = number(key.key) {
        return functional(number, '~');
    }
    if let Some(code) = control_key(key.key) {
        // These three stay usable in a shell that a program left without cleaning up.
        if key.key != "Escape" && !all && mods == 0 {
            return if key.kind == Kind::Up {
                Encoded::None
            } else {
                Encoded::Send(code.into())
            };
        }
        return functional(u32::from(code), 'u');
    }
    if !types {
        return Encoded::None;
    }
    // Without the first flag only the kind of event was asked for.
    if !all && mods & (ALT | CTRL) == 0 && key.kind != Kind::Up {
        return Encoded::Text;
    }
    let (Some(plain), Some(typed)) = (key.plain_character(), key.character()) else {
        return Encoded::None;
    };
    let mut first = u32::from(plain).to_string();
    if alternates {
        let shifted = (key.has(SHIFT) && typed != plain).then(|| u32::from(typed).to_string());
        let base = us(key.code)
            .map(|(base, _)| base)
            .filter(|&base| base != plain);
        if shifted.is_some() || base.is_some() {
            first.push(':');
            first.push_str(&shifted.unwrap_or_default());
        }
        if let Some(base) = base {
            first.push(':');
            first.push_str(&u32::from(base).to_string());
        }
    }
    let mut rest = suffix;
    if all && texts && key.kind != Kind::Up && mods & (ALT | CTRL | META) == 0 {
        if rest.is_empty() {
            rest.push(';');
        }
        let text: Vec<String> = key
            .key
            .chars()
            .map(|ch| u32::from(ch).to_string())
            .collect();
        rest.push(';');
        rest.push_str(&text.join(":"));
    }
    Encoded::Send(format!("\x1b[{first}{rest}u"))
}

/// What a paste sends.
#[must_use]
pub fn paste(text: &str, bracketed: bool) -> String {
    // As if typed: Enter is a carriage return.
    let typed = text.replace("\r\n", "\r").replace('\n', "\r");
    if !bracketed {
        return typed;
    }
    // The text could end the brackets itself and go on as commands.
    format!("\x1b[200~{}\x1b[201~", typed.replace('\x1b', ""))
}

/// What the mouse did.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Pointer {
    /// A button went down, or the wheel turned.
    Down,
    /// A button went up.
    Up,
    /// It moved.
    Move,
}

/// How a program wants to hear of the mouse.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Encoding {
    /// A byte for each number.
    Default,
    /// The same as a character.
    Utf8,
    /// Decimal numbers.
    Sgr,
}

/// What a mouse event sends, or nothing. `button` is 0 to 2, 3 for none, and 64 to 67 for the wheel. The cell counts from 0.
#[must_use]
pub fn mouse(
    pointer: Pointer,
    button: u32,
    col: u32,
    row: u32,
    modifiers: u32,
    encoding: Encoding,
) -> String {
    let mut code = button | (modifiers & (SHIFT | ALT | CTRL)) << 2;
    if pointer == Pointer::Move {
        code += 32;
    }
    if encoding == Encoding::Sgr {
        let last = if pointer == Pointer::Up { 'm' } else { 'M' };
        return format!(
            "\x1b[<{code};{};{}{last}",
            u64::from(col) + 1,
            u64::from(row) + 1
        );
    }
    // The older ways don't say which button it was.
    if pointer == Pointer::Up {
        code |= 3;
    }
    let limit = if encoding == Encoding::Utf8 { 2015 } else { 95 };
    // In the oldest way a byte has a coordinate, but a character over U+007F would become two of them.
    if col >= limit || row >= limit {
        return String::new();
    }
    let mut out = String::from("\x1b[M");
    out.extend(
        [code + 32, col + 33, row + 33]
            .into_iter()
            .filter_map(char::from_u32),
    );
    out
}
