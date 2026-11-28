use std::process::Command;
#[cfg(target_os="macos")] use std::{io::Write,process::Stdio};
#[cfg(target_os = "macos")]
fn run_with_empty_stdin(program: &str, args: &[&str]) -> Result<(), String> {
    let mut child = Command::new(program)
        .args(args)
        .stdin(Stdio::piped())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .map_err(|error| error.to_string())?;
    if let Some(mut stdin) = child.stdin.take() {
        stdin.write_all(&[]).map_err(|error| error.to_string())?;
    }
    let status = child.wait().map_err(|error| error.to_string())?;
    if status.success() { Ok(()) } else { Err(format!("{program} exited with {status}")) }
}

pub fn clear() -> Result<(), String> {

    #[cfg(target_os = "windows")]
    let result = Command::new("powershell.exe")
        .args(["-NoProfile", "-NonInteractive", "-Command", "Set-Clipboard -Value $null"])
        .output()
        .map_err(|error| error.to_string())
        .and_then(|output| if output.status.success() { Ok(()) } else { Err(String::from_utf8_lossy(&output.stderr).trim().to_string()) });

    #[cfg(target_os = "macos")]
    let result = run_with_empty_stdin("pbcopy", &[]);

    #[cfg(target_os = "linux")]
    let result = {
        // Wayland first (KDE Wayland sessions commonly provide wl-copy), then
        // X11 helpers. No helper means we report a skip instead of false success.
        let wayland = Command::new("wl-copy").arg("--clear").status();
        match wayland {
            Ok(status) if status.success() => Ok(()),
            _ => {
                let xsel = Command::new("xsel").args(["--clipboard", "--clear"]).status();
                match xsel {
                    Ok(status) if status.success() => Ok(()),
                    _ => Err("No working clipboard helper found (install wl-clipboard or xsel).".to_string()),
                }
            }
        }
    };

    #[cfg(not(any(target_os = "windows", target_os = "macos", target_os = "linux")))]
    let result: Result<(), String> = Err("Clipboard clearing is unsupported on this OS.".to_string());

    result
}
