//! The mark by which a system knows a file from elsewhere, and by which its programs open it with more care: Office on Windows
//! runs no macro of a marked file, and shows it in Protected View; macOS runs no marked program unasked.

use std::fs::File;
use std::io;
use std::path::Path;

/// Marks the file at `path`, whose open handle `file` is, unless it is marked already.
#[cfg(target_os = "macos")]
pub fn mark(path: &Path, file: &File) -> io::Result<()> {
    use rustix::fs::{XattrFlags, getxattr, setxattr};
    use std::time::SystemTime;
    const NAME: &str = "com.apple.quarantine";
    let mut held = [0_u8; 256];
    if getxattr(path, NAME, &mut held[..]).is_ok_and(|length| length > 0) {
        return Ok(());
    }
    let since = SystemTime::now().duration_since(SystemTime::UNIX_EPOCH);
    let since = since.unwrap_or_default().as_secs();
    let program = std::env::current_exe()?;
    let program = program.file_name().unwrap_or_default().to_string_lossy();
    // As a browser writes it: from elsewhere, and not yet let through by a person; when; and by which program.
    let value = format!("0081;{since:x};{};", program.replace(';', ""));
    while_writable(path, file, || {
        Ok(setxattr(path, NAME, value.as_bytes(), XattrFlags::empty())?)
    })
}

/// Marks the file at `path`, whose open handle `file` is, unless it is marked already.
#[cfg(windows)]
pub fn mark(path: &Path, file: &File) -> io::Result<()> {
    let mut stream = path.as_os_str().to_owned();
    stream.push(":Zone.Identifier");
    let held = std::fs::read_to_string(&stream).unwrap_or_default();
    // 3 is the internet, and 4 what is restricted further.
    if held
        .lines()
        .any(|it| matches!(it.trim(), "ZoneId=3" | "ZoneId=4"))
    {
        return Ok(());
    }
    while_writable(path, file, || {
        std::fs::write(&stream, "[ZoneTransfer]\r\nZoneId=3\r\n")
    })
}

/// There is no such mark here.
#[cfg(not(any(target_os = "macos", windows)))]
pub fn mark(_path: &Path, _file: &File) -> io::Result<()> {
    Ok(())
}

/// Neither system takes a mark on a file that is only for reading.
#[cfg(any(target_os = "macos", windows))]
fn while_writable(
    path: &Path,
    file: &File,
    work: impl FnOnce() -> io::Result<()>,
) -> io::Result<()> {
    let before = file.metadata()?.permissions();
    let mut open = before.clone();
    #[cfg(unix)]
    std::os::unix::fs::PermissionsExt::set_mode(&mut open, 0o600);
    #[cfg(windows)]
    #[expect(
        clippy::permissions_set_readonly_false,
        reason = "who may read it stays on Windows"
    )]
    open.set_readonly(false);
    std::fs::set_permissions(path, open)?;
    let done = work();
    std::fs::set_permissions(path, before)?;
    done
}
