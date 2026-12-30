use std::io;
use std::os::unix::process::CommandExt;
use std::process::Command;

pub fn elevate() -> io::Result<()> {
    let id = Command::new("id").arg("-u").output()?;
    if id.status.success() && id.stdout.starts_with(b"0\n") {
        return Ok(());
    }
    Err(Command::new("sudo")
        .arg(std::env::current_exe()?)
        .args(std::env::args_os().skip(1))
        .exec())
}

pub fn terminate(pid: u32) -> io::Result<()> {
    let output = Command::new("kill")
        .arg("-9")
        .arg(pid.to_string())
        .output()?;
    if output.status.success() {
        Ok(())
    } else {
        Err(io::Error::other(
            String::from_utf8_lossy(&output.stderr).trim(),
        ))
    }
}
