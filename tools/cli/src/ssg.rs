//! Restricted static site generation from a compiled, effect-checked TernScript
//! data program. This is not a sandbox for untrusted programs or a live SSR host.
use std::{
    fs,
    io::{self, Read, Write},
    os::{
        fd::AsRawFd,
        unix::fs::{DirBuilderExt, OpenOptionsExt},
    },
    path::{Path, PathBuf},
    process::{Command, Stdio},
    time::{Duration, Instant},
};
const MAX_STDOUT: usize = 64 * 1024;
const TIMEOUT: Duration = Duration::from_secs(10);

fn invalid() -> io::Error {
    io::Error::other("invalid static site document: expected bounded unique pages with index, safe slugs and text-only content")
}
/// Destination must be new, with an existing real parent. Canonicalize the
/// parent only, never follow a final output symlink or adopt an existing path.
pub fn destination(path: &Path) -> io::Result<PathBuf> {
    let name = path
        .file_name()
        .ok_or_else(|| io::Error::other("ssg requires a new output directory"))?;
    let parent = path
        .parent()
        .filter(|p| !p.as_os_str().is_empty())
        .unwrap_or(Path::new("."));
    let parent = fs::canonicalize(parent)?;
    if !parent.is_dir() {
        return Err(io::Error::other("ssg output parent must be a directory"));
    }
    let dest = parent.join(name);
    match fs::symlink_metadata(&dest) {
        Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(dest),
        Ok(_) => Err(io::Error::new(
            io::ErrorKind::AlreadyExists,
            "ssg refuses existing output paths",
        )),
        Err(e) => Err(e),
    }
}
fn run_renderer(bin: &Path) -> io::Result<Vec<u8>> {
    let mut child = Command::new(bin)
        .current_dir(bin.parent().ok_or_else(invalid)?)
        .env_clear()
        .stdin(Stdio::null())
        .stderr(Stdio::null())
        .stdout(Stdio::piped())
        .spawn()?;
    let result = (|| -> io::Result<Vec<u8>> {
        let mut pipe = child
            .stdout
            .take()
            .ok_or_else(|| io::Error::other("ssg output unavailable"))?;
        let fd = pipe.as_raw_fd();
        // SAFETY: fd is owned and live for the duration of this capture;
        // setting nonblocking on the read side allows deadline supervision.
        let flags = unsafe { libc::fcntl(fd, libc::F_GETFL) };
        if flags < 0 || unsafe { libc::fcntl(fd, libc::F_SETFL, flags | libc::O_NONBLOCK) } < 0 {
            return Err(io::Error::last_os_error());
        }
        let until = Instant::now() + TIMEOUT;
        let mut output = Vec::with_capacity(MAX_STDOUT);
        let mut buffer = [0u8; 8192];
        let mut eof = false;
        loop {
            if Instant::now() >= until {
                return Err(io::Error::other("ssg renderer timed out"));
            }
            let mut progress = false;
            if !eof {
                // Read at most one byte over budget, not an unbounded drain.
                let limit = (MAX_STDOUT + 1 - output.len()).min(buffer.len());
                match pipe.read(&mut buffer[..limit]) {
                    Ok(0) => eof = true,
                    Ok(n) => {
                        output.extend_from_slice(&buffer[..n]);
                        if output.len() > MAX_STDOUT {
                            return Err(io::Error::other("ssg renderer output exceeds 64 KiB"));
                        }
                        progress = true;
                    }
                    Err(e)
                        if matches!(
                            e.kind(),
                            io::ErrorKind::WouldBlock | io::ErrorKind::Interrupted
                        ) => {}
                    Err(e) => return Err(e),
                }
            }
            if let Some(status) = child.try_wait()? {
                if !status.success() {
                    return Err(io::Error::other("ssg renderer failed"));
                }
                if eof {
                    return Ok(output);
                }
            }
            if !progress {
                std::thread::sleep(Duration::from_millis(2));
            }
        }
    })();
    if result.is_err() {
        let _ = child.kill();
        let _ = child.wait();
    }
    result
}

fn write_new(path: &Path, bytes: &[u8]) -> io::Result<()> {
    let mut file = fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .mode(0o600)
        .open(path)?;
    file.write_all(bytes)
}
pub fn publish(bin: &Path, dest: &Path) -> io::Result<usize> {
    let output = run_renderer(bin)?;
    let files = tern_json_core::page::render_static(&output)?;
    // All pages are validated/rendered before creating the output directory.
    let dest = destination(dest)?;
    fs::DirBuilder::new().mode(0o700).create(&dest)?;
    for (name, data) in &files {
        write_new(&dest.join(name), data.as_bytes())?;
    }
    Ok(files.len() - 1)
}
