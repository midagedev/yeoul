//! Programs in pseudo terminals, and their output on its way to the page.
//!
//! Three things make this fast and keep it from filling the memory. Output goes as bytes and not as JSON. What comes within a few
//! milliseconds goes in one message, but the first bytes after a rest go at once, so that a key's echo doesn't wait. And when the
//! page is behind, nothing more is read, so that the program waits as it would for any slow terminal.

use portable_pty::{CommandBuilder, MasterPty, PtySize, native_pty_system};
use std::collections::HashMap;
use std::io::{Read, Write};
use std::sync::mpsc::{Sender, channel};
use std::sync::{Arc, Condvar, Mutex, MutexGuard, PoisonError};
use std::thread;
use std::time::Duration;
use tauri::ipc::{Channel, InvokeResponseBody};

/// The most bytes that are on their way to the page, and the most that wait here for it.
const AHEAD: usize = 1 << 20;
/// The least time between two messages.
const PAUSE: Duration = Duration::from_millis(4);

#[derive(Default)]
struct Pending {
    bytes: Vec<u8>,
    /// Sent, but the page hasn't said yet that the terminal has them.
    sent: usize,
    ended: bool,
}

#[derive(Default)]
struct Output {
    pending: Mutex<Pending>,
    changed: Condvar,
}

impl Output {
    fn change(&self, change: impl FnOnce(&mut Pending)) {
        change(&mut lock(&self.pending));
        self.changed.notify_all();
    }

    /// Waits until `ready`.
    fn when(&self, ready: impl Fn(&Pending) -> bool) -> MutexGuard<'_, Pending> {
        self.changed.wait_while(lock(&self.pending), |pending| !ready(pending)).unwrap_or_else(PoisonError::into_inner)
    }
}

struct Session {
    master: Box<dyn MasterPty + Send>,
    /// To a thread of its own, as a program that doesn't read would hold up the window.
    input: Sender<String>,
    output: Arc<Output>,
}

#[derive(Default)]
struct Table {
    last: u32,
    open: HashMap<u32, Session>,
}

#[derive(Clone, Default)]
pub struct Sessions(Arc<Mutex<Table>>);

fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}

fn size(cols: u16, rows: u16) -> PtySize {
    PtySize { cols, rows, pixel_width: 0, pixel_height: 0 }
}

/// Runs the user's shell. An empty message says that it ended.
#[tauri::command]
pub fn open(cols: u16, rows: u16, output: Channel<InvokeResponseBody>, sessions: tauri::State<Sessions>) -> Result<u32, String> {
    start(cols, rows, output, &sessions).map_err(|error| error.to_string())
}

fn start(cols: u16, rows: u16, page: Channel<InvokeResponseBody>, sessions: &Sessions) -> Result<u32, Box<dyn std::error::Error>> {
    let pair = native_pty_system().openpty(size(cols, rows))?;
    let mut command = CommandBuilder::new_default_prog();
    command.env("TERM", "xterm-256color");
    command.env("COLORTERM", "truecolor");
    let mut child = pair.slave.spawn_command(command)?;
    // The program has its own. While this one is open, there would be no end of the output.
    drop(pair.slave);
    let mut reader = pair.master.try_clone_reader()?;
    let mut writer = pair.master.take_writer()?;

    let (input, texts) = channel::<String>();
    thread::spawn(move || {
        for text in texts {
            if writer.write_all(text.as_bytes()).and_then(|()| writer.flush()).is_err() {
                break;
            }
        }
    });

    let output = Arc::new(Output::default());
    let from = output.clone();
    thread::spawn(move || {
        let mut block = vec![0; 1 << 16];
        // An error is the end too: that is how Linux says that the program is gone.
        while let Ok(count @ 1..) = reader.read(&mut block) {
            from.when(|pending| pending.bytes.len() < AHEAD).bytes.extend_from_slice(&block[..count]);
            from.changed.notify_all();
        }
        from.change(|pending| pending.ended = true);
    });

    let id = {
        let mut table = lock(&sessions.0);
        table.last += 1;
        let id = table.last;
        table.open.insert(id, Session { master: pair.master, input, output: output.clone() });
        id
    };
    let sessions = sessions.clone();
    thread::spawn(move || {
        loop {
            let mut pending = output.when(|pending| pending.sent < AHEAD && (pending.ended || !pending.bytes.is_empty()));
            let bytes = std::mem::take(&mut pending.bytes);
            pending.sent += bytes.len();
            drop(pending);
            output.changed.notify_all();
            let last = bytes.is_empty();
            if page.send(InvokeResponseBody::Raw(bytes)).is_err() || last {
                break;
            }
            thread::sleep(PAUSE);
        }
        lock(&sessions.0).open.remove(&id);
        let _ = child.wait();
    });
    Ok(id)
}

#[tauri::command]
pub fn write(id: u32, text: String, sessions: tauri::State<Sessions>) {
    if let Some(session) = lock(&sessions.0).open.get(&id) {
        let _ = session.input.send(text);
    }
}

#[tauri::command]
pub fn resize(id: u32, cols: u16, rows: u16, sessions: tauri::State<Sessions>) {
    if let Some(session) = lock(&sessions.0).open.get(&id) {
        let _ = session.master.resize(size(cols, rows));
    }
}

#[tauri::command]
pub fn acknowledge(id: u32, bytes: usize, sessions: tauri::State<Sessions>) {
    if let Some(session) = lock(&sessions.0).open.get(&id) {
        session.output.change(|pending| pending.sent = pending.sent.saturating_sub(bytes));
    }
}
