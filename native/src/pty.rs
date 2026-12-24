//! Programs on a terminal of this machine, for Unix. `include/yeoul.h` says how to use it.

use std::ffi::{CStr, CString, OsStr, c_char, c_int, c_ulong};
use std::fs::File;
use std::io::{Error, Read, Result, Write};
use std::os::fd::{AsRawFd, FromRawFd, OwnedFd};
use std::os::unix::ffi::OsStrExt;
use std::os::unix::process::{CommandExt, ExitStatusExt};
use std::process::{Child, Command, Stdio};
use std::sync::Mutex;
use std::sync::mpsc::{Sender, channel};

// A dependency on `libc` for these few would be the only one.
unsafe extern "C" {
    fn posix_openpt(flags: c_int) -> c_int;
    fn grantpt(fd: c_int) -> c_int;
    fn unlockpt(fd: c_int) -> c_int;
    fn ptsname(fd: c_int) -> *mut c_char;
    fn open(path: *const c_char, flags: c_int, ...) -> c_int;
    fn ioctl(fd: c_int, request: c_ulong, ...) -> c_int;
    fn fcntl(fd: c_int, command: c_int, ...) -> c_int;
    fn setsid() -> c_int;
    fn kill(pid: c_int, signal: c_int) -> c_int;
}

const O_RDWR: c_int = 2;
#[cfg(target_vendor = "apple")]
const O_NOCTTY: c_int = 0x20000;
#[cfg(not(target_vendor = "apple"))]
const O_NOCTTY: c_int = 0o400;
#[cfg(target_vendor = "apple")]
const TIOCSWINSZ: c_ulong = 0x8008_7467;
#[cfg(not(target_vendor = "apple"))]
const TIOCSWINSZ: c_ulong = 0x5414;
#[cfg(target_vendor = "apple")]
const TIOCSCTTY: c_ulong = 0x2000_7461;
#[cfg(not(target_vendor = "apple"))]
const TIOCSCTTY: c_ulong = 0x540e;
const F_SETFD: c_int = 2;
const FD_CLOEXEC: c_int = 1;
const SIGHUP: c_int = 1;

#[repr(C)]
struct Size {
    rows: u16,
    cols: u16,
    x: u16,
    y: u16,
}

/// A program and its terminal.
pub struct Pty {
    master: File,
    /// None after it was waited for: then another process can have its number.
    child: Mutex<Option<Child>>,
    input: Sender<Vec<u8>>,
}

fn check(result: c_int) -> Result<c_int> {
    if result < 0 {
        Err(Error::last_os_error())
    } else {
        Ok(result)
    }
}

fn private(fd: c_int) -> Result<OwnedFd> {
    check(fd)?;
    // SAFETY: it was just opened, and nobody else has it.
    let owned = unsafe { OwnedFd::from_raw_fd(fd) };
    // SAFETY: a plain call with a descriptor that is open.
    check(unsafe { fcntl(fd, F_SETFD, FD_CLOEXEC) })?;
    Ok(owned)
}

/// Both ends of a new terminal.
fn pair() -> Result<(OwnedFd, OwnedFd)> {
    // `ptsname` has one place for its answer.
    static NAMES: Mutex<()> = Mutex::new(());
    // SAFETY: plain calls; the name is copied before anybody else can ask for one.
    unsafe {
        let master = private(posix_openpt(O_RDWR | O_NOCTTY))?;
        check(grantpt(master.as_raw_fd()))?;
        check(unlockpt(master.as_raw_fd()))?;
        let guard = NAMES
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        let name = ptsname(master.as_raw_fd());
        if name.is_null() {
            return Err(Error::last_os_error());
        }
        let name: CString = CStr::from_ptr(name).into();
        drop(guard);
        let slave = private(open(name.as_ptr(), O_RDWR | O_NOCTTY))?;
        Ok((master, slave))
    }
}

impl Pty {
    /// Starts a program.
    ///
    /// # Errors
    ///
    /// There is no such program, or the system gives no terminal or no process.
    pub fn new(
        words: &[&OsStr],
        settings: &[(&OsStr, &OsStr)],
        folder: Option<&OsStr>,
        cols: u16,
        rows: u16,
    ) -> Result<Pty> {
        let shell = std::env::var_os("SHELL").unwrap_or_else(|| "/bin/sh".into());
        let mut command = Command::new(words.first().copied().unwrap_or(&shell));
        if words.is_empty() {
            // A name that starts with a dash makes a login shell.
            let mut name = std::ffi::OsString::from("-");
            name.push(std::path::Path::new(&shell).file_name().unwrap_or(&shell));
            command.arg0(name);
        } else {
            command.args(&words[1..]);
        }
        command
            .env("TERM", "xterm-256color")
            .env("COLORTERM", "truecolor");
        // An app that wasn't started from a terminal has no language, and programs then take text for bytes.
        if ["LANG", "LC_ALL", "LC_CTYPE"]
            .iter()
            .all(|name| std::env::var_os(name).is_none())
        {
            command.env(
                "LC_CTYPE",
                if cfg!(target_vendor = "apple") {
                    "UTF-8"
                } else {
                    "C.UTF-8"
                },
            );
        }
        command.envs(settings.iter().copied());
        if let Some(folder) = folder
            .map(OsStr::to_owned)
            .or_else(|| std::env::var_os("HOME"))
        {
            command.current_dir(folder);
        }
        let (master, slave) = pair()?;
        command.stdin(Stdio::from(slave.try_clone()?));
        command.stdout(Stdio::from(slave.try_clone()?));
        command.stderr(Stdio::from(slave));
        // SAFETY: both calls may be made between `fork` and `exec`, and it uses nothing else.
        unsafe {
            command.pre_exec(|| {
                check(setsid())?;
                check(ioctl(0, TIOCSCTTY, 0 as c_int))?;
                Ok(())
            });
        }
        let master = File::from(master);
        resize(&master, cols, rows);
        let child = command.spawn()?;
        // What is typed can wait for a program that doesn't read, and the app must not.
        let (input, waiting) = channel::<Vec<u8>>();
        let mut to = master.try_clone()?;
        std::thread::Builder::new()
            .name("yeoul input".into())
            .spawn(move || {
                for data in waiting {
                    if to.write_all(&data).is_err() {
                        break;
                    }
                }
            })?;
        Ok(Pty {
            master,
            child: Mutex::new(Some(child)),
            input,
        })
    }

    /// Waits for output. 0 after the last.
    pub fn read(&self, buffer: &mut [u8]) -> usize {
        loop {
            match (&self.master).read(buffer) {
                Err(error) if error.kind() == std::io::ErrorKind::Interrupted => {}
                // Linux has an error for it that nobody has the other end any more.
                result => return result.unwrap_or(0),
            }
        }
    }

    /// Gives it input, some time.
    pub fn write(&self, data: &[u8]) {
        // Without anybody at the other end there is nothing to do.
        let _ = self.input.send(data.to_vec());
    }

    /// Tells it the new size.
    pub fn resize(&self, cols: u16, rows: u16) {
        resize(&self.master, cols, rows);
    }

    /// Tells the program that its terminal is gone.
    pub fn hang_up(&self) {
        let child = self
            .child
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        if let Some(pid) = child
            .as_ref()
            .and_then(|child| c_int::try_from(child.id()).ok())
        {
            // SAFETY: a plain call. The process wasn't waited for, so the number is still its own, and that of its group.
            unsafe { kill(-pid, SIGHUP) };
        }
    }

    /// Waits for its end: its status, or 128 and the signal that ended it.
    pub fn wait(&self) -> i32 {
        loop {
            // Not `wait`, which would keep `hang_up` waiting too.
            let mut child = self
                .child
                .lock()
                .unwrap_or_else(|poisoned| poisoned.into_inner());
            match child.as_mut().map(Child::try_wait) {
                None | Some(Err(_)) => return -1,
                Some(Ok(Some(status))) => {
                    *child = None;
                    return status
                        .code()
                        .unwrap_or_else(|| 128 + status.signal().unwrap_or(0));
                }
                Some(Ok(None)) => {}
            }
            drop(child);
            std::thread::sleep(std::time::Duration::from_millis(5));
        }
    }
}

fn resize(master: &File, cols: u16, rows: u16) {
    let size = Size {
        rows,
        cols,
        x: 0,
        y: 0,
    };
    // SAFETY: the descriptor is open, and the call reads a struct of this form.
    unsafe { ioctl(master.as_raw_fd(), TIOCSWINSZ, &raw const size) };
}

/// # Safety
///
/// `list` is null or an array of texts that ends in a null.
unsafe fn texts<'a>(list: *const *const c_char) -> Vec<&'a OsStr> {
    let mut all = Vec::new();
    // SAFETY: the caller sees to it.
    unsafe {
        while !list.is_null() && !(*list.add(all.len())).is_null() {
            all.push(OsStr::from_bytes(
                CStr::from_ptr(*list.add(all.len())).to_bytes(),
            ));
        }
    }
    all
}

/// # Safety
///
/// The texts end in zeros and the arrays in nulls, or they are null; `error` is null or can be written.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn yeoul_pty_new(
    arguments: *const *const c_char,
    environment: *const *const c_char,
    folder: *const c_char,
    cols: u32,
    rows: u32,
    error: *mut i32,
) -> *mut Pty {
    let side = |value: u32| u16::try_from(value).unwrap_or(u16::MAX);
    // SAFETY: the caller sees to it.
    let (words, settings, folder) = unsafe {
        let folder =
            (!folder.is_null()).then(|| OsStr::from_bytes(CStr::from_ptr(folder).to_bytes()));
        (texts(arguments), texts(environment), folder)
    };
    let settings: Vec<(&OsStr, &OsStr)> = settings
        .into_iter()
        .filter_map(|text| {
            let at = text.as_bytes().iter().position(|&byte| byte == b'=')?;
            let (name, value) = text.as_bytes().split_at(at);
            Some((OsStr::from_bytes(name), OsStr::from_bytes(&value[1..])))
        })
        .collect();
    let (pty, code) = match Pty::new(&words, &settings, folder, side(cols), side(rows)) {
        Ok(pty) => (Box::into_raw(Box::new(pty)), 0),
        Err(error) => (std::ptr::null_mut(), error.raw_os_error().unwrap_or(-1)),
    };
    if !error.is_null() {
        // SAFETY: the caller sees to it.
        unsafe { error.write(code) };
    }
    pty
}

/// # Safety
///
/// `pty` is from [`yeoul_pty_new`] and not freed, and `length` bytes can be written at `bytes`.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn yeoul_pty_read(pty: *const Pty, bytes: *mut u8, length: usize) -> usize {
    if length == 0 {
        return 0;
    }
    // SAFETY: the caller sees to it.
    unsafe { (*pty).read(std::slice::from_raw_parts_mut(bytes, length)) }
}

/// # Safety
///
/// `pty` is from [`yeoul_pty_new`] and not freed, and `length` bytes can be read at `bytes`.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn yeoul_pty_write(pty: *const Pty, bytes: *const u8, length: usize) {
    if length > 0 {
        // SAFETY: the caller sees to it.
        unsafe { (*pty).write(std::slice::from_raw_parts(bytes, length)) }
    }
}

/// # Safety
///
/// `pty` is from [`yeoul_pty_new`] and not freed.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn yeoul_pty_resize(pty: *const Pty, cols: u32, rows: u32) {
    let side = |value: u32| u16::try_from(value).unwrap_or(u16::MAX);
    // SAFETY: the caller sees to it.
    unsafe { (*pty).resize(side(cols), side(rows)) }
}

/// # Safety
///
/// `pty` is from [`yeoul_pty_new`] and not freed.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn yeoul_pty_hang_up(pty: *const Pty) {
    // SAFETY: the caller sees to it.
    unsafe { (*pty).hang_up() }
}

/// # Safety
///
/// `pty` is from [`yeoul_pty_new`] and not freed.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn yeoul_pty_wait(pty: *const Pty) -> i32 {
    // SAFETY: the caller sees to it.
    unsafe { (*pty).wait() }
}

/// # Safety
///
/// `pty` is null or from [`yeoul_pty_new`], no other call with it runs, and it isn't used again.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn yeoul_pty_free(pty: *mut Pty) {
    if !pty.is_null() {
        // SAFETY: `yeoul_pty_new` made it from a box, and the caller sees to the rest.
        drop(unsafe { Box::from_raw(pty) });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn run(script: &str, input: &[u8]) -> (String, i32) {
        let words = ["/bin/sh", "-c", script].map(OsStr::new);
        let settings = [(OsStr::new("NAME"), OsStr::new("a=b"))];
        let pty = Pty::new(&words, &settings, Some(OsStr::new("/")), 33, 7).unwrap();
        pty.write(input);
        let mut out = Vec::new();
        let mut buffer = [0; 100];
        loop {
            let count = pty.read(&mut buffer);
            if count == 0 {
                break;
            }
            out.extend(&buffer[..count]);
        }
        (String::from_utf8(out).unwrap(), pty.wait())
    }

    #[test]
    fn a_program_has_a_terminal() {
        let (out, status) = run(
            "stty size; pwd; echo $NAME $TERM; read line; echo got $line; tty >/dev/null && echo yes; exit 3",
            "여울\n".as_bytes(),
        );
        for part in ["7 33\r\n/\r\na=b xterm-256color\r\n", "got 여울", "yes"] {
            assert!(out.contains(part), "{out}");
        }
        assert_eq!(status, 3);
        assert_eq!(run("kill -9 $$", b"").1, 137);
        assert!(Pty::new(&[OsStr::new("/no/such/program")], &[], None, 1, 1).is_err());
    }

    #[test]
    fn hanging_up_ends_it() {
        let pty = Pty::new(&["sleep", "100"].map(OsStr::new), &[], None, 80, 24).unwrap();
        pty.hang_up();
        assert_eq!(pty.read(&mut [0; 10]), 0);
        assert_eq!(pty.wait(), 129);
        // Its number may be another's now.
        pty.hang_up();
        assert_eq!(pty.wait(), -1);
    }

    #[test]
    fn a_program_that_does_not_read_keeps_nobody_waiting() {
        let pty = Pty::new(&["sleep", "100"].map(OsStr::new), &[], None, 80, 24).unwrap();
        for _ in 0..100 {
            pty.write(&[b'a'; 10000]);
        }
        pty.hang_up();
        assert_eq!(pty.wait(), 129);
    }
}
