use std::env;
use std::path::PathBuf;

/// Override with `FLOATING_SOCKET` for tests and custom setups.
#[cfg(unix)]
pub fn socket_address() -> String {
    if let Ok(path) = env::var("FLOATING_SOCKET") {
        return path;
    }
    let user = env::var("USER").unwrap_or_else(|_| "unknown".to_string());
    format!("/tmp/floating-{user}.sock")
}

#[cfg(windows)]
pub fn socket_address() -> String {
    if let Ok(path) = env::var("FLOATING_SOCKET") {
        return path;
    }
    let user = env::var("USERNAME").unwrap_or_else(|_| "unknown".to_string());
    format!(r"\\.\pipe\floating-{user}")
}

#[cfg(not(any(unix, windows)))]
pub fn socket_address() -> String {
    env::var("FLOATING_SOCKET").unwrap_or_else(|_| "/tmp/floating.sock".to_string())
}

#[cfg(unix)]
pub fn socket_path() -> PathBuf {
    PathBuf::from(socket_address())
}
