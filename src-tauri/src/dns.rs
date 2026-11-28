use crate::models::DnsResult;
use std::process::Command;

fn execute(program: &str, args: &[&str]) -> Result<String, String> {
    let output = Command::new(program)
        .args(args)
        .output()
        .map_err(|error| format!("Could not start {program}: {error}"))?;
    let stdout = String::from_utf8_lossy(&output.stdout).trim().to_string();
    let stderr = String::from_utf8_lossy(&output.stderr).trim().to_string();
    let message = if !stdout.is_empty() { stdout } else { stderr };
    if output.status.success() {
        Ok(if message.is_empty() { format!("{program} completed successfully.") } else { message })
    } else {
        Err(if message.is_empty() { format!("{program} exited with {}", output.status) } else { message })
    }
}

#[cfg(target_os = "windows")]
pub fn flush_dns() -> DnsResult {
    match execute("ipconfig", &["/flushdns"]) {
        Ok(output) => DnsResult { ok: true, output },
        Err(error) => DnsResult { ok: false, output: error },
    }
}

#[cfg(target_os = "macos")]
pub fn flush_dns() -> DnsResult {
    match execute("dscacheutil", &["-flushcache"]) {
        Ok(output) => DnsResult {
            ok: true,
            output: format!("{output}\nLocal directory-service cache flush requested. mDNSResponder was not restarted because that can require administrator privileges."),
        },
        Err(error) => DnsResult { ok: false, output: error },
    }
}

#[cfg(target_os = "linux")]
pub fn flush_dns() -> DnsResult {
    let attempts: [(&str, &[&str]); 3] = [
        ("resolvectl", &["flush-caches"]),
        ("systemd-resolve", &["--flush-caches"]),
        ("nscd", &["-i", "hosts"]),
    ];
    let mut errors = Vec::new();
    for (program, args) in attempts {
        match execute(program, args) {
            Ok(output) => return DnsResult { ok: true, output },
            Err(error) => errors.push(error),
        }
    }
    DnsResult {
        ok: false,
        output: format!("No supported DNS-cache command succeeded. {}", errors.join(" | ")),
    }
}

#[cfg(not(any(target_os = "windows", target_os = "macos", target_os = "linux")))]
pub fn flush_dns() -> DnsResult {
    DnsResult {
        ok: false,
        output: "DNS cache flushing is not implemented for this operating system.".to_string(),
    }
}
