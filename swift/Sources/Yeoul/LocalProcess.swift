#if os(macOS)
import Darwin
import Foundation

/// A program on a terminal of this Mac, a shell for one.
public final class LocalProcess {
    /// What it printed, on the main thread.
    public var onOutput: ((Data) -> Void)?
    /// It ended, with this status, after its last output.
    public var onExit: ((Int32) -> Void)?
    public private(set) var pid: pid_t = 0

    private let master: Int32
    private let reading = DispatchQueue(label: "yeoul.read", qos: .userInitiated)
    private let writing = DispatchQueue(label: "yeoul.write", qos: .userInitiated)

    public struct Failure: Error, CustomStringConvertible {
        public let doing: String
        public let code: Int32
        public var description: String { "\(doing): \(String(cString: strerror(code)))" }
    }

    /// Starts it. Without `arguments` it is the user's shell, as a login shell.
    public init(_ arguments: [String]? = nil, directory: String? = nil, environment: [String: String] = [:], cols: Int = 80, rows: Int = 24) throws {
        func fail(_ doing: String, _ code: Int32 = errno) -> Failure { Failure(doing: doing, code: code) }
        master = posix_openpt(O_RDWR | O_NOCTTY | O_CLOEXEC)
        guard master >= 0 else { throw fail("a new terminal") }
        guard grantpt(master) == 0, unlockpt(master) == 0, let name = ptsname(master) else {
            throw fail("the terminal's other end")
        }
        let tty = String(cString: name)
        let shell = ProcessInfo.processInfo.environment["SHELL"] ?? "/bin/zsh"
        let path = arguments?.first ?? shell
        // A name that starts with a dash makes a login shell.
        let arguments = arguments ?? ["-" + (shell as NSString).lastPathComponent]
        var variables = ProcessInfo.processInfo.environment
        variables["TERM"] = "xterm-256color"
        variables["COLORTERM"] = "truecolor"
        if variables["LANG"] == nil && variables["LC_ALL"] == nil { variables["LC_CTYPE"] = "UTF-8" }
        variables.merge(environment) { $1 }

        var actions: posix_spawn_file_actions_t?
        var attributes: posix_spawnattr_t?
        posix_spawn_file_actions_init(&actions)
        posix_spawnattr_init(&attributes)
        defer {
            posix_spawn_file_actions_destroy(&actions)
            posix_spawnattr_destroy(&attributes)
        }
        // As the first process of a session, what it opens first becomes its terminal.
        posix_spawn_file_actions_addopen(&actions, 0, tty, O_RDWR, 0)
        posix_spawn_file_actions_adddup2(&actions, 0, 1)
        posix_spawn_file_actions_adddup2(&actions, 0, 2)
        posix_spawn_file_actions_addchdir_np(&actions, directory ?? NSHomeDirectory())
        var none = sigset_t()
        var all = sigset_t()
        sigemptyset(&none)
        sigfillset(&all)
        posix_spawnattr_setsigmask(&attributes, &none)
        posix_spawnattr_setsigdefault(&attributes, &all)
        posix_spawnattr_setflags(&attributes, Int16(POSIX_SPAWN_SETSID | POSIX_SPAWN_SETSIGDEF | POSIX_SPAWN_SETSIGMASK | POSIX_SPAWN_CLOEXEC_DEFAULT))
        var size = winsize(ws_row: UInt16(clamping: rows), ws_col: UInt16(clamping: cols), ws_xpixel: 0, ws_ypixel: 0)
        _ = ioctl(master, TIOCSWINSZ, &size)

        var words: [UnsafeMutablePointer<CChar>?] = arguments.map { strdup($0) } + [nil]
        var settings: [UnsafeMutablePointer<CChar>?] = variables.map { strdup("\($0)=\($1)") } + [nil]
        defer { (words + settings).forEach { free($0) } }
        let code = posix_spawnp(&pid, path, &actions, &attributes, &words, &settings)
        // `deinit` runs also after this, and closes the terminal.
        guard code == 0 else { throw fail(path, code) }
        life.pid = pid
        read()
    }

    private func read() {
        let (master, life) = (master, life)
        // So much can wait for the main thread. Then the program waits, and memory stays small.
        let room = DispatchSemaphore(value: 8)
        reading.async { [weak self] in
            let size = 128 * 1024
            let buffer = UnsafeMutableRawBufferPointer.allocate(byteCount: size, alignment: 16)
            defer { buffer.deallocate() }
            while true {
                let count = Darwin.read(master, buffer.baseAddress, size)
                if count < 0 && errno == EINTR { continue }
                if count <= 0 { break }
                let data = Data(bytes: buffer.baseAddress!, count: count)
                room.wait()
                DispatchQueue.main.async {
                    self?.onOutput?(data)
                    room.signal()
                }
            }
            let status = life.end()
            let signal = status & 0x7f
            let code = signal == 0 ? (status >> 8) & 0xff : 128 + signal
            DispatchQueue.main.async {
                self?.onExit?(code)
            }
        }
    }

    /// The process, for as long as its number is its own: after `waitpid` another one can get it.
    private final class Life: @unchecked Sendable {
        private let lock = NSLock()
        var pid: pid_t = 0

        func hangUp() {
            lock.withLock {
                // 0 would be this app itself, and all that it was started with.
                if pid > 0 { kill(-pid, SIGHUP) }
            }
        }

        func end() -> Int32 {
            var info = siginfo_t()
            while waitid(P_PID, id_t(pid), &info, WEXITED | WNOWAIT) < 0 && errno == EINTR {}
            return lock.withLock {
                var status: Int32 = 0
                while waitpid(pid, &status, 0) < 0 && errno == EINTR {}
                pid = 0
                return status
            }
        }
    }
    private let life = Life()

    /// Gives it input. Returns at once, also if the program doesn't read.
    public func write(_ data: Data) {
        guard !data.isEmpty else { return }
        let master = master
        writing.async {
            data.withUnsafeBytes { bytes in
                var at = 0
                while at < bytes.count {
                    let count = Darwin.write(master, bytes.baseAddress! + at, bytes.count - at)
                    if count < 0 && errno == EINTR { continue }
                    if count <= 0 { return }
                    at += count
                }
            }
        }
    }

    public func resize(cols: Int, rows: Int) {
        var size = winsize(ws_row: UInt16(clamping: rows), ws_col: UInt16(clamping: cols), ws_xpixel: 0, ws_ypixel: 0)
        _ = ioctl(master, TIOCSWINSZ, &size)
    }

    /// Tells it that its terminal is gone, as when a window closes.
    public func hangUp() { life.hangUp() }

    deinit {
        hangUp()
        // The thread that reads ends when the program does, and only then its number may be used again.
        let master = master
        reading.async { [writing] in writing.async { close(master) } }
    }
}
#endif
