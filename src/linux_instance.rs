//! Linux single instance: a Unix socket in XDG_RUNTIME_DIR. The first
//! process binds it and serves toggles; later launches connect, ask for
//! a Bar toggle and exit. When no socket can be created, a lock file in
//! the same folder is the fallback: the second instance exits with a
//! notice instead of starting a duplicate.

use std::path::PathBuf;

#[cfg(unix)]
use crate::ShellEvent;

/// What a launch found at the socket path.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Existing {
    /// A live process answered: signal it and exit.
    Reachable,
    /// A stale socket file from a dead process: bind over it.
    StaleFile,
    /// Nothing there yet.
    Absent,
}

/// What this launch should do.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Decision {
    /// This process becomes the resident one, serving the socket.
    PrimarySocket,
    /// Another process is resident: it got the toggle, this one exits.
    SignalExisting,
    /// No socket possible: this process is resident behind a lock file.
    PrimaryLockOnly,
    /// Another process holds the lock: exit without starting.
    ExitSecond,
}

/// The single-instance decision from the probe outcomes.
pub fn decide(existing: Existing, socket_bindable: bool, lock_taken: bool) -> Decision {
    match existing {
        Existing::Reachable => Decision::SignalExisting,
        Existing::StaleFile | Existing::Absent => {
            if socket_bindable {
                Decision::PrimarySocket
            } else if lock_taken {
                Decision::ExitSecond
            } else {
                Decision::PrimaryLockOnly
            }
        }
    }
}

/// The socket path: $XDG_RUNTIME_DIR/toolkit.sock, else the temp folder.
pub fn socket_path() -> PathBuf {
    std::env::var_os("XDG_RUNTIME_DIR")
        .filter(|value| !value.is_empty())
        .map(PathBuf::from)
        .unwrap_or_else(std::env::temp_dir)
        .join("toolkit.sock")
}

#[cfg(unix)]
fn lock_path() -> PathBuf {
    socket_path().with_file_name("toolkit.lock")
}

/// Outcome of trying to become the one resident process.
pub enum AcquireOutcome {
    Primary(InstanceGuard),
    SecondInstance,
}

/// Keeps the listener thread and the lock file alive for the process.
pub struct InstanceGuard {
    #[cfg(unix)]
    _thread: Option<std::thread::JoinHandle<()>>,
    #[cfg(unix)]
    _lock: Option<std::fs::File>,
}

#[cfg(unix)]
impl InstanceGuard {
    fn socket(thread: std::thread::JoinHandle<()>) -> Self {
        Self {
            _thread: Some(thread),
            _lock: None,
        }
    }
    fn lock_only(file: std::fs::File) -> Self {
        Self {
            _thread: None,
            _lock: Some(file),
        }
    }
}

/// Tries to become the single resident process. A reachable socket gets
/// one toggle byte and this launch reports SecondInstance.
#[cfg(unix)]
pub fn acquire(events: std::sync::mpsc::Sender<ShellEvent>) -> AcquireOutcome {
    use std::io::Write;
    use std::os::unix::net::{UnixListener, UnixStream};

    let path = socket_path();
    let mut existing = Existing::Absent;
    if let Ok(mut stream) = UnixStream::connect(&path) {
        let _ = stream.write_all(b"toggle\n");
        return AcquireOutcome::SecondInstance;
    }
    if path.exists() {
        existing = Existing::StaleFile;
        let _ = std::fs::remove_file(&path);
    }
    let listener = UnixListener::bind(&path).ok();
    let lock_taken = lock_path().exists();
    match decide(existing, listener.is_some(), lock_taken) {
        Decision::SignalExisting | Decision::ExitSecond => AcquireOutcome::SecondInstance,
        Decision::PrimarySocket => {
            let listener = listener.expect("bindable decided this");
            let thread = std::thread::Builder::new()
                .name("toolkit-instance".into())
                .spawn(move || {
                    for connection in listener.incoming() {
                        if connection.is_ok() {
                            let _ = events.send(ShellEvent::Hotkey);
                        }
                    }
                })
                .ok();
            match thread {
                Some(thread) => AcquireOutcome::Primary(InstanceGuard::socket(thread)),
                None => AcquireOutcome::SecondInstance,
            }
        }
        Decision::PrimaryLockOnly => {
            let file = std::fs::OpenOptions::new()
                .write(true)
                .create_new(true)
                .open(lock_path());
            match file {
                Ok(file) => AcquireOutcome::Primary(InstanceGuard::lock_only(file)),
                Err(_) => AcquireOutcome::SecondInstance,
            }
        }
    }
}

/// The notice for a second launch that could only exit.
pub fn second_instance_notice() -> String {
    "Toolkit is already running; the Bar was reopened.".to_string()
}

#[cfg(test)]
mod tests {
    use super::{decide, second_instance_notice, Decision, Existing};

    #[test]
    fn a_reachable_resident_is_signalled_never_duplicated() {
        assert_eq!(
            decide(Existing::Reachable, true, false),
            Decision::SignalExisting
        );
        assert_eq!(
            decide(Existing::Reachable, false, true),
            Decision::SignalExisting
        );
    }

    #[test]
    fn the_first_launch_binds_the_socket() {
        assert_eq!(
            decide(Existing::Absent, true, false),
            Decision::PrimarySocket
        );
        assert_eq!(
            decide(Existing::StaleFile, true, false),
            Decision::PrimarySocket
        );
    }

    #[test]
    fn without_a_socket_the_lock_file_decides() {
        assert_eq!(
            decide(Existing::Absent, false, false),
            Decision::PrimaryLockOnly
        );
        assert_eq!(
            decide(Existing::StaleFile, false, true),
            Decision::ExitSecond
        );
        assert!(second_instance_notice().contains("already running"));
    }
}
