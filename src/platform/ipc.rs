//! Local connections between this program's own processes: mpv's IPC, the command line's single
//! instance, the yt-dlp helper. Unix uses sockets (and passes file descriptors); Windows uses the
//! named pipe mpv creates for `--input-ipc-server`.

use std::path::Path;

#[cfg(unix)]
use std::os::fd::{AsRawFd, RawFd};
#[cfg(unix)]
pub(crate) use std::os::unix::net::{UnixListener as Listener, UnixStream as Stream};

#[cfg(not(unix))]
use std::ffi::c_void;
#[cfg(not(unix))]
use std::io::{Read, Write};
#[cfg(not(unix))]
use std::os::windows::io::{AsRawHandle, FromRawHandle, OwnedHandle, RawHandle};
#[cfg(not(unix))]
use std::ptr::{null, null_mut};
#[cfg(not(unix))]
use std::time::Duration;
#[cfg(not(unix))]
use windows_sys::Win32::{
    Foundation::{GENERIC_READ, GENERIC_WRITE, HANDLE, INVALID_HANDLE_VALUE},
    Storage::FileSystem::{CreateFileW, FILE_ATTRIBUTE_NORMAL, FILE_SHARE_READ, FILE_SHARE_WRITE, OPEN_EXISTING, PeekNamedPipe, ReadFile, WriteFile},
};

#[cfg(not(unix))]
pub struct Stream {
    handle: OwnedHandle,
    read_timeout: Option<Duration>,
}

#[cfg(not(unix))]
impl Stream {
    pub(crate) fn connect(path: impl AsRef<Path>) -> std::io::Result<Self> {
        let name: Vec<u16> = path.as_ref().to_string_lossy().encode_utf16().chain(Some(0)).collect();
        for attempt in 0..60 {
            let handle = unsafe {
                CreateFileW(
                    name.as_ptr(),
                    GENERIC_READ | GENERIC_WRITE,
                    FILE_SHARE_READ | FILE_SHARE_WRITE,
                    null(),
                    OPEN_EXISTING,
                    FILE_ATTRIBUTE_NORMAL,
                    null_mut(),
                )
            };
            if handle != INVALID_HANDLE_VALUE {
                // SAFETY: CreateFileW returned an owned handle we now close on drop.
                return Ok(Self { handle: unsafe { OwnedHandle::from_raw_handle(handle as *mut c_void) }, read_timeout: None });
            }
            let err = std::io::Error::last_os_error();
            // mpv serves one named-pipe client at a time: a state query can hold it.
            if err.raw_os_error() != Some(231) || attempt == 59 {
                return Err(err);
            }
            std::thread::sleep(Duration::from_millis(50));
        }
        unreachable!()
    }

    pub(crate) fn set_read_timeout(&mut self, timeout: Option<Duration>) -> std::io::Result<()> {
        self.read_timeout = timeout;
        Ok(())
    }
}

#[cfg(not(unix))]
impl Read for Stream {
    fn read(&mut self, buf: &mut [u8]) -> std::io::Result<usize> {
        if let Some(timeout) = self.read_timeout {
            let deadline = std::time::Instant::now() + timeout;
            loop {
                let mut avail = 0u32;
                // SAFETY: the handle is ours and open; we only ask how much can be read now.
                let ok = unsafe { PeekNamedPipe(self.handle.as_raw_handle() as HANDLE, null_mut(), 0, null_mut(), &mut avail, null_mut()) };
                if ok == 0 {
                    return Err(std::io::Error::last_os_error());
                }
                if avail > 0 {
                    break;
                }
                if std::time::Instant::now() >= deadline {
                    return Err(std::io::Error::new(std::io::ErrorKind::TimedOut, "timed out reading mpv pipe"));
                }
                std::thread::sleep(Duration::from_millis(10));
            }
        }
        let mut read = 0;
        // SAFETY: the buffer is valid for `read` bytes, the handle is ours and open.
        let ok = unsafe { ReadFile(self.handle.as_raw_handle() as HANDLE, buf.as_mut_ptr(), buf.len() as u32, &mut read, null_mut()) };
        if ok == 0 {
            return Err(std::io::Error::last_os_error());
        }
        Ok(read as usize)
    }
}

#[cfg(not(unix))]
impl Write for Stream {
    fn write(&mut self, buf: &[u8]) -> std::io::Result<usize> {
        let mut written = 0;
        // SAFETY: the buffer is valid for `written` bytes at most, the handle is ours and open.
        let ok = unsafe { WriteFile(self.handle.as_raw_handle() as HANDLE, buf.as_ptr(), buf.len() as u32, &mut written, null_mut()) };
        if ok == 0 {
            return Err(std::io::Error::last_os_error());
        }
        Ok(written as usize)
    }

    fn flush(&mut self) -> std::io::Result<()> {
        Ok(())
    }
}

#[cfg(unix)]
pub(crate) fn remove_stale_sockets(dir: &Path, prefix: &str) {
    for entry in std::fs::read_dir(dir).into_iter().flatten().flatten() {
        let name = entry.file_name().to_string_lossy().into_owned();
        let pid = name.strip_prefix(prefix).and_then(|n| n.strip_suffix(".sock"));
        if pid.is_some_and(|pid| !Path::new(&format!("/proc/{pid}")).exists()) {
            let _ = std::fs::remove_file(entry.path());
        }
    }
}

#[cfg(not(unix))]
pub(crate) fn remove_stale_sockets(_: &Path, _: &str) {}

/// mpv's IPC endpoint: a socket file on Unix, a named pipe on Windows.
#[cfg(unix)]
pub(crate) fn mpv_path(dir: &Path, pid: u32) -> std::path::PathBuf {
    dir.join(format!("gputube-mpv-{pid}.sock"))
}

#[cfg(not(unix))]
pub(crate) fn mpv_path(_: &Path, pid: u32) -> std::path::PathBuf {
    std::path::PathBuf::from(format!(r"\\.\pipe\gputube-mpv-{pid}"))
}

/// Send `payload` and the file descriptors over a socket in one message.
#[cfg(unix)]
pub(crate) fn send_with_fds(sock: &Stream, payload: &[u8], fds: &[RawFd]) -> std::io::Result<()> {
    let len = std::mem::size_of_val(fds) as u32;
    // SAFETY: the buffers outlive the call, the control buffer is aligned and sized by CMSG_SPACE.
    unsafe {
        let mut iov = libc::iovec { iov_base: payload.as_ptr() as *mut _, iov_len: payload.len() };
        let space = libc::CMSG_SPACE(len) as usize;
        let mut control = vec![0u64; space.div_ceil(8)];
        let mut msg: libc::msghdr = std::mem::zeroed();
        msg.msg_iov = &mut iov;
        msg.msg_iovlen = 1;
        msg.msg_control = control.as_mut_ptr().cast();
        msg.msg_controllen = space as _;
        let header = libc::CMSG_FIRSTHDR(&msg);
        (*header).cmsg_level = libc::SOL_SOCKET;
        (*header).cmsg_type = libc::SCM_RIGHTS;
        (*header).cmsg_len = libc::CMSG_LEN(len) as _;
        std::ptr::copy_nonoverlapping(fds.as_ptr(), libc::CMSG_DATA(header).cast::<RawFd>(), fds.len());
        if libc::sendmsg(sock.as_raw_fd(), &msg, libc::MSG_NOSIGNAL) < 0 {
            return Err(std::io::Error::last_os_error());
        }
    }
    Ok(())
}

/// The yt-dlp helper is Unix-only; Windows runs yt-dlp directly.
#[cfg(not(unix))]
pub(crate) fn send_with_fds(_: &Stream, _: &[u8], _: &[RawHandle]) -> std::io::Result<()> {
    Err(std::io::Error::other("no descriptor passing on Windows"))
}

#[cfg(all(test, windows))]
mod tests {
    use super::*;
    use std::path::PathBuf;

    #[test]
    fn mpv_uses_a_named_pipe() {
        assert_eq!(mpv_path(Path::new("unused"), 42), PathBuf::from(r"\\.\pipe\gputube-mpv-42"));
    }
}
