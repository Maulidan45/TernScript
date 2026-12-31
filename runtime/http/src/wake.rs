//! Unix readiness wake-up for the original application-thread dispatcher.
//! Each worker queues a bounded mpsc event first, then signals a nonblocking
//! socket pair. Saturation coalesces signals, never loses queued events.
//! Readiness is a hint only: existing nonblocking accept and event queue
//! remain authoritative. A short fallback timeout preserves graceful flags.
use std::{
    io::{self, Read, Write},
    net::TcpListener,
    os::{fd::AsRawFd, unix::net::UnixStream},
};
pub(super) struct Wake {
    reader: UnixStream,
    writer: UnixStream,
}
impl Wake {
    pub(super) fn new() -> io::Result<Self> {
        let (reader, writer) = UnixStream::pair()?;
        reader.set_nonblocking(true)?;
        writer.set_nonblocking(true)?;
        Ok(Self { reader, writer })
    }
    pub(super) fn signal(&self) {
        // Nonblocking; full channel already has readable bytes. Failure also
        // has the existing bounded timeout fallback.
        let _ = (&self.writer).write(&[1]);
    }
    pub(super) fn wait(&self, listener: Option<&TcpListener>) -> bool {
        let mut fds = [
            libc::pollfd {
                fd: self.reader.as_raw_fd(),
                events: libc::POLLIN,
                revents: 0,
            },
            libc::pollfd {
                fd: listener.map(AsRawFd::as_raw_fd).unwrap_or(-1),
                events: libc::POLLIN,
                revents: 0,
            },
        ];
        let n = unsafe { libc::poll(fds.as_mut_ptr(), fds.len() as libc::nfds_t, 2) };
        if n < 0 {
            return io::Error::last_os_error().kind() == io::ErrorKind::Interrupted;
        }
        if fds
            .iter()
            .any(|fd| fd.revents & (libc::POLLERR | libc::POLLHUP | libc::POLLNVAL) != 0)
        {
            return false;
        }
        // Bound drain work per iteration; stale notifications may coalesce.
        let mut bytes = [0u8; 256];
        for _ in 0..8 {
            match (&self.reader).read(&mut bytes) {
                Ok(0) | Err(_) => break,
                Ok(_) => {}
            }
        }
        true
    }
}
pub(super) fn enabled() -> bool {
    std::env::var("TERN_HTTP_WAKE_POLL").as_deref() == Ok("1")
}
pub(super) fn wait_listener(listener: &TcpListener) -> bool {
    let mut fd = libc::pollfd {
        fd: listener.as_raw_fd(),
        events: libc::POLLIN,
        revents: 0,
    };
    let n = unsafe { libc::poll(&mut fd, 1, 2) };
    if n < 0 {
        return io::Error::last_os_error().kind() == io::ErrorKind::Interrupted;
    }
    fd.revents & (libc::POLLERR | libc::POLLHUP | libc::POLLNVAL) == 0
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn saturating_signals_are_nonblocking() {
        let wake = Wake::new().unwrap();
        for _ in 0..65536 {
            wake.signal();
        }
        // Wake readiness remains available even when queued notification
        // bytes exceed a bounded drain. Event queue is authoritative.
        assert!(wake.wait(None));
        wake.signal();
        assert!(wake.wait(None));
    }
    #[test]
    fn coalesced_signal_and_listener() {
        let wake = Wake::new().unwrap();
        wake.signal();
        wake.signal();
        assert!(wake.wait(None));
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let client = std::net::TcpStream::connect(listener.local_addr().unwrap()).unwrap();
        assert!(wake.wait(Some(&listener)));
        let _ = listener.accept().unwrap();
        drop(client);
        assert!(wait_listener(&listener));
    }
}
