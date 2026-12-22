//! Single-instance lock and the small Unix-socket control channel used by
//! `statusbar --quit`.

use std::env;
use std::fs::{self, File, OpenOptions};
use std::io::{self, BufRead, BufReader, Write};
use std::os::unix::fs::{OpenOptionsExt, PermissionsExt};
use std::os::unix::io::AsRawFd;
use std::os::unix::net::{UnixListener, UnixStream};
use std::path::PathBuf;
use std::sync::mpsc::Sender;
use std::thread;
use std::time::Duration;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Command {
    Quit,
    /// Internal notification that the session's StatusNotifierWatcher
    /// appeared or disappeared (not exposed through the control socket).
    WatcherAvailable(bool),
}

pub struct InstanceGuard {
    _lock: File,
    socket_path: PathBuf,
}

impl Drop for InstanceGuard {
    fn drop(&mut self) {
        let _ = fs::remove_file(&self.socket_path);
    }
}

fn runtime_dir() -> io::Result<PathBuf> {
    if let Some(dir) = env::var_os("XDG_RUNTIME_DIR").filter(|value| !value.is_empty()) {
        let dir = PathBuf::from(dir);
        if dir.is_dir() {
            return Ok(dir);
        }
    }
    let dir = PathBuf::from(format!("/tmp/statusbar-{}", unsafe { libc::getuid() }));
    fs::create_dir_all(&dir)?;
    let _ = fs::set_permissions(&dir, fs::Permissions::from_mode(0o700));
    Ok(dir)
}

fn paths() -> io::Result<(PathBuf, PathBuf)> {
    let dir = runtime_dir()?;
    Ok((dir.join("statusbar.lock"), dir.join("statusbar.sock")))
}

/// Try to take the per-user instance lock.
///
/// Returns `Ok(None)` when another StatusBar instance already holds it.
pub fn acquire() -> io::Result<Option<InstanceGuard>> {
    let (lock_path, socket_path) = paths()?;
    let lock = OpenOptions::new()
        .create(true)
        .read(true)
        .write(true)
        .truncate(false)
        .mode(0o600)
        .open(&lock_path)?;
    let result = unsafe { libc::flock(lock.as_raw_fd(), libc::LOCK_EX | libc::LOCK_NB) };
    if result != 0 {
        let error = io::Error::last_os_error();
        if error.kind() == io::ErrorKind::WouldBlock || error.raw_os_error() == Some(libc::EAGAIN) {
            return Ok(None);
        }
        return Err(error);
    }
    Ok(Some(InstanceGuard {
        _lock: lock,
        socket_path,
    }))
}

/// Bind the control socket for the running instance and answer `--quit`.
///
/// The caller must hold the instance lock and call this before spawning the
/// tray, so the lock also guarantees there is no stale live socket.
pub fn start_listener(guard: &InstanceGuard, tx: Sender<Command>) -> io::Result<()> {
    let _ = fs::remove_file(&guard.socket_path);
    let listener = UnixListener::bind(&guard.socket_path)?;
    let _ = fs::set_permissions(&guard.socket_path, fs::Permissions::from_mode(0o600));

    thread::Builder::new()
        .name("statusbar-control".into())
        .spawn(move || {
            for stream in listener.incoming() {
                let Ok(mut stream) = stream else {
                    continue;
                };
                let _ = stream.set_read_timeout(Some(Duration::from_secs(2)));
                let _ = stream.set_write_timeout(Some(Duration::from_secs(2)));
                let mut line = String::new();
                let mut reader = BufReader::new(match stream.try_clone() {
                    Ok(clone) => clone,
                    Err(_) => continue,
                });
                if reader.read_line(&mut line).is_err() {
                    continue;
                }
                match line.trim() {
                    "quit" => {
                        let _ = stream.write_all(b"ok\n");
                        let _ = stream.flush();
                        let _ = tx.send(Command::Quit);
                        break;
                    }
                    "ping" => {
                        let _ = stream.write_all(b"ok\n");
                        let _ = stream.flush();
                    }
                    _ => {
                        let _ = stream.write_all(b"unknown\n");
                        let _ = stream.flush();
                    }
                }
            }
        })?;
    Ok(())
}

/// Ask the running instance to quit.
///
/// Returns `Ok(true)` when the request was delivered, `Ok(false)` when no
/// instance is listening, and an error for unexpected socket failures.
pub fn send_quit() -> io::Result<bool> {
    let (_, socket_path) = paths()?;
    let mut stream = match UnixStream::connect(&socket_path) {
        Ok(stream) => stream,
        Err(error)
            if matches!(
                error.kind(),
                io::ErrorKind::NotFound | io::ErrorKind::ConnectionRefused
            ) =>
        {
            return Ok(false);
        }
        Err(error) => return Err(error),
    };
    let _ = stream.set_read_timeout(Some(Duration::from_secs(2)));
    let _ = stream.set_write_timeout(Some(Duration::from_secs(2)));
    stream.write_all(b"quit\n")?;
    stream.flush()?;
    let mut reply = String::new();
    let mut reader = BufReader::new(stream);
    let _ = reader.read_line(&mut reply);
    Ok(true)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn control_roundtrip_with_isolated_temp_dir() {
        let temp = env::temp_dir().join(format!(
            "statusbar-control-test-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        fs::create_dir_all(&temp).unwrap();
        let lock_path = temp.join("statusbar.lock");
        let socket_path = temp.join("statusbar.sock");

        let lock = OpenOptions::new()
            .create(true)
            .truncate(false)
            .read(true)
            .write(true)
            .open(&lock_path)
            .unwrap();
        let result = unsafe { libc::flock(lock.as_raw_fd(), libc::LOCK_EX | libc::LOCK_NB) };
        assert_eq!(result, 0);
        let guard = InstanceGuard {
            _lock: lock,
            socket_path: socket_path.clone(),
        };
        let (tx, rx) = std::sync::mpsc::channel();
        start_listener(&guard, tx).unwrap();

        // Bind the same socket path through a second test-local guard.
        let mut stream = UnixStream::connect(&socket_path).unwrap();
        stream.write_all(b"ping\n").unwrap();
        let mut reply = String::new();
        BufReader::new(stream).read_line(&mut reply).unwrap();
        assert_eq!(reply, "ok\n");

        let mut stream = UnixStream::connect(&socket_path).unwrap();
        stream.write_all(b"quit\n").unwrap();
        let mut reply = String::new();
        BufReader::new(stream).read_line(&mut reply).unwrap();
        assert_eq!(reply, "ok\n");
        assert_eq!(
            rx.recv_timeout(Duration::from_secs(2)).unwrap(),
            Command::Quit
        );

        // The same lock file refuses a second exclusive lock.
        let second = OpenOptions::new()
            .read(true)
            .write(true)
            .truncate(false)
            .open(&lock_path)
            .unwrap();
        let result = unsafe { libc::flock(second.as_raw_fd(), libc::LOCK_EX | libc::LOCK_NB) };
        assert_ne!(result, 0);
        drop(guard);
        let _ = fs::remove_dir_all(&temp);
    }
}
