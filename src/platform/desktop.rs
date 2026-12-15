//! The desktop around the app: opening links, the user's default browser.

use std::process::{Command, Stdio};

fn spawn(mut child: std::process::Child) {
    // Reaped in the background, so no zombie stays behind.
    drop(std::thread::spawn(move || child.wait()));
}

/// Open `url` in the default browser.
#[cfg(unix)]
pub(crate) fn open_url(url: &str) -> std::io::Result<()> {
    let mut cmd = Command::new("xdg-open");
    cmd.arg(url).stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null());
    crate::platform::process::no_window(&mut cmd);
    spawn(cmd.spawn()?);
    Ok(())
}

#[cfg(not(unix))]
pub(crate) fn open_url(url: &str) -> std::io::Result<()> {
    let mut cmd = Command::new("cmd");
    cmd.args(["/C", "start", ""]).arg(format!("\"{url}\"")).stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null());
    crate::platform::process::no_window(&mut cmd);
    spawn(cmd.spawn()?);
    Ok(())
}

/// Open `url` with the first executable that starts, else in the default browser.
pub(crate) fn open_url_in(programs: &[std::path::PathBuf], url: &str) -> std::io::Result<()> {
    for program in programs {
        let mut cmd = Command::new(program);
        cmd.arg(url).stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null());
        crate::platform::process::no_window(&mut cmd);
        if let Ok(child) = cmd.spawn() {
            spawn(child);
            return Ok(());
        }
    }
    open_url(url)
}

/// The default browser's yt-dlp spec hint. Linux can ask xdg-settings; Windows opens the default
/// browser through `cmd` and detects installed browsers in `auth::installed`.
#[cfg(unix)]
pub(crate) fn default_browser_id() -> Option<String> {
    std::env::var("XDG_DEFAULT_BROWSER").ok().filter(|s| !s.is_empty()).or_else(|| {
        let out = Command::new("xdg-settings").args(["get", "default-web-browser"]).output().ok()?;
        out.status.success().then(|| String::from_utf8_lossy(&out.stdout).trim().to_string()).filter(|s| !s.is_empty())
    })
}

#[cfg(not(unix))]
pub(crate) fn default_browser_id() -> Option<String> {
    None
}
