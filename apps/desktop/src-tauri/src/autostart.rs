//! Login-item management for the desktop shell.
//!
//! Windows uses a single HKCU Run value rather than a Startup-folder shortcut:
//! one value is enough for a one-click toggle, needs no shortcut file, and can be
//! removed without leaving a directory or `.lnk` behind. macOS uses a LaunchAgent
//! because login items cannot be installed without a signed, bundled app.

use std::path::Path;
#[cfg(target_os = "macos")]
use std::path::PathBuf;

pub const RUN_VALUE: &str = "Floating";
pub const LAUNCH_LABEL: &str = "com.floating.island";

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Action {
    pub changed: bool,
    pub lines: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Status {
    pub enabled: bool,
    pub command: Option<String>,
    pub expected: String,
    pub matches: bool,
}

impl Status {
    pub fn lines(&self) -> Vec<String> {
        vec![
            format!(
                "AUTOSTART enabled={} command={} expected={} matches={}",
                self.enabled,
                self.command.as_deref().unwrap_or("none"),
                self.expected,
                self.matches
            ),
            format!(
                "AUTOSTART location={}",
                if cfg!(target_os = "windows") {
                    "HKCU\\Software\\Microsoft\\Windows\\CurrentVersion\\Run"
                } else if cfg!(target_os = "macos") {
                    "~/Library/LaunchAgents/com.floating.island.plist"
                } else {
                    "unsupported"
                }
            ),
        ]
    }
}

pub fn command_line_for(exe: &Path) -> String {
    format!("\"{}\"", exe.to_string_lossy())
}

pub fn is_our_command(value: &str, expected: &str) -> bool {
    value == expected
}

fn decode_reg_sz(raw: &[u16]) -> String {
    let end = raw.iter().position(|unit| *unit == 0).unwrap_or(raw.len());
    String::from_utf16_lossy(&raw[..end])
}

fn xml_escape(value: &str) -> String {
    value
        .replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
}

pub fn launch_agent_plist(exe: &Path) -> String {
    format!(
        "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n\
         <!DOCTYPE plist PUBLIC \"-//Apple//DTD PLIST 1.0//EN\" \"http://www.apple.com/DTDs/PropertyList-1.0.dtd\">\n\
         <plist version=\"1.0\">\n\
         <dict>\n\
           <key>Label</key>\n\
           <string>{label}</string>\n\
           <key>ProgramArguments</key>\n\
           <array>\n\
             <string>{exe}</string>\n\
           </array>\n\
           <key>RunAtLoad</key>\n\
           <true/>\n\
           <key>KeepAlive</key>\n\
           <false/>\n\
         </dict>\n\
         </plist>\n",
        label = LAUNCH_LABEL,
        exe = xml_escape(&exe.to_string_lossy()),
    )
}

pub fn status(exe: &Path) -> Result<Status, String> {
    let expected = command_line_for(exe);
    #[cfg(target_os = "windows")]
    {
        let command = windows::read_run_value()?;
        Ok(Status {
            enabled: command.is_some(),
            matches: command.as_deref().is_some_and(|value| is_our_command(value, &expected)),
            command,
            expected,
        })
    }
    #[cfg(target_os = "macos")]
    {
        let path = agent_path()?;
        let content = if path.exists() {
            Some(std::fs::read_to_string(&path).map_err(|error| error.to_string())?)
        } else {
            None
        };
        Ok(Status {
            enabled: content.is_some(),
            matches: content.as_deref().is_some_and(|plist| plist == launch_agent_plist(exe)),
            command: content.map(|_| path.to_string_lossy().into_owned()),
            expected,
        })
    }
    #[cfg(not(any(target_os = "windows", target_os = "macos")))]
    {
        Ok(Status { enabled: false, command: None, matches: false, expected })
    }
}

pub fn enable(exe: &Path) -> Result<Action, String> {
    #[cfg(target_os = "windows")]
    return enable_windows(exe);
    #[cfg(target_os = "macos")]
    return enable_macos(exe);
    #[cfg(not(any(target_os = "windows", target_os = "macos")))]
    {
        let _ = exe;
        Err("SKIP autostart unsupported on this platform".to_string())
    }
}

pub fn disable() -> Result<Action, String> {
    #[cfg(target_os = "windows")]
    return disable_windows();
    #[cfg(target_os = "macos")]
    return disable_macos();
    #[cfg(not(any(target_os = "windows", target_os = "macos")))]
    Err("SKIP autostart unsupported on this platform".to_string())
}

/// Removes the login item and checks that nothing belonging to Floating remains.
pub fn uninstall() -> Result<Action, String> {
    let mut action = disable()?;
    let residue = status(&std::env::current_exe().map_err(|error| error.to_string())?)?;
    if residue.enabled {
        action.lines.push("RESIDUE autostart still enabled".to_string());
    } else {
        action.lines.push("RESIDUE autostart none".to_string());
    }
    Ok(action)
}

#[cfg(target_os = "windows")]
mod windows {
    use super::*;
    use windows_sys::Win32::Foundation::{ERROR_FILE_NOT_FOUND, ERROR_SUCCESS};
    use windows_sys::Win32::System::Registry::{
        RegCloseKey, RegDeleteValueW, RegOpenKeyExW, RegQueryValueExW, RegSetValueExW, HKEY,
        HKEY_CURRENT_USER, KEY_READ, KEY_WRITE, REG_SZ,
    };

    const SUBKEY: &str = "Software\\Microsoft\\Windows\\CurrentVersion\\Run";

    fn wide(value: &str) -> Vec<u16> {
        value.encode_utf16().chain(Some(0)).collect()
    }

    fn open(sam: u32) -> Result<HKEY, String> {
        let mut key: HKEY = std::ptr::null_mut();
        let result = unsafe { RegOpenKeyExW(HKEY_CURRENT_USER, wide(SUBKEY).as_ptr(), 0, sam, &mut key) };
        if result != ERROR_SUCCESS {
            return Err(format!("RegOpenKeyExW failed: {result}"));
        }
        Ok(key)
    }

    pub(super) fn read_run_value() -> Result<Option<String>, String> {
        let key = open(KEY_READ)?;
        let name = wide(RUN_VALUE);
        let mut kind = 0u32;
        let mut length = 0u32;
        let query = unsafe {
            RegQueryValueExW(
                key,
                name.as_ptr(),
                std::ptr::null(),
                &mut kind,
                std::ptr::null_mut(),
                &mut length,
            )
        };
        unsafe { RegCloseKey(key) };
        if query == ERROR_FILE_NOT_FOUND {
            return Ok(None);
        }
        if query != ERROR_SUCCESS {
            return Err(format!("RegQueryValueExW failed: {query}"));
        }
        let mut buffer = vec![0u16; (length as usize / 2) + 1];
        let key = open(KEY_READ)?;
        let query = unsafe {
            RegQueryValueExW(
                key,
                name.as_ptr(),
                std::ptr::null(),
                &mut kind,
                buffer.as_mut_ptr().cast::<u8>(),
                &mut length,
            )
        };
        unsafe { RegCloseKey(key) };
        if query != ERROR_SUCCESS {
            return Err(format!("RegQueryValueExW(data) failed: {query}"));
        }
        Ok(Some(decode_reg_sz(&buffer)))
    }

    pub(super) fn write_run_value(value: &str) -> Result<(), String> {
        let key = open(KEY_WRITE)?;
        let name = wide(RUN_VALUE);
        let data: Vec<u16> = value.encode_utf16().chain(Some(0)).collect();
        let result = unsafe {
            RegSetValueExW(
                key,
                name.as_ptr(),
                0,
                REG_SZ,
                data.as_ptr().cast::<u8>(),
                (data.len() * 2) as u32,
            )
        };
        unsafe { RegCloseKey(key) };
        if result != ERROR_SUCCESS {
            return Err(format!("RegSetValueExW failed: {result}"));
        }
        Ok(())
    }

    pub(super) fn delete_run_value() -> Result<bool, String> {
        if read_run_value()?.is_none() {
            return Ok(false);
        }
        let key = open(KEY_WRITE)?;
        let result = unsafe { RegDeleteValueW(key, wide(RUN_VALUE).as_ptr()) };
        unsafe { RegCloseKey(key) };
        if result != ERROR_SUCCESS {
            return Err(format!("RegDeleteValueW failed: {result}"));
        }
        Ok(true)
    }
}

#[cfg(target_os = "windows")]
fn enable_windows(exe: &Path) -> Result<Action, String> {
    let expected = command_line_for(exe);
    if let Some(existing) = windows::read_run_value()? {
        if is_our_command(&existing, &expected) {
            return Ok(Action {
                changed: false,
                lines: vec![format!("SKIP already enabled value={RUN_VALUE} command={existing}")],
            });
        }
        return Err(format!(
            "REFUSE overwriting foreign Run value={RUN_VALUE} existing={existing} expected={expected}"
        ));
    }
    windows::write_run_value(&expected)?;
    let written = windows::read_run_value()?;
    Ok(Action {
        changed: true,
        lines: vec![
            format!("ENABLED value={RUN_VALUE} command={expected}"),
            format!(
                "VERIFY value={RUN_VALUE} match={}",
                written.as_deref().is_some_and(|value| is_our_command(value, &expected))
            ),
        ],
    })
}

#[cfg(target_os = "windows")]
fn disable_windows() -> Result<Action, String> {
    let expected = command_line_for(&std::env::current_exe().map_err(|error| error.to_string())?);
    if let Some(existing) = windows::read_run_value()? {
        if !is_our_command(&existing, &expected) {
            return Err(format!(
                "REFUSE deleting foreign Run value={RUN_VALUE} existing={existing} expected={expected}"
            ));
        }
    }
    let removed = windows::delete_run_value()?;
    let after = windows::read_run_value()?;
    Ok(Action {
        changed: removed,
        lines: vec![
            if removed {
                format!("DISABLED value={RUN_VALUE}")
            } else {
                format!("SKIP already disabled value={RUN_VALUE}")
            },
            format!("VERIFY present={}", after.is_some()),
        ],
    })
}

#[cfg(target_os = "macos")]
fn agent_path() -> Result<PathBuf, String> {
    let home = std::env::var("HOME").map_err(|_| "HOME is not set".to_string())?;
    Ok(Path::new(&home).join("Library/LaunchAgents").join(format!("{LAUNCH_LABEL}.plist")))
}

#[cfg(target_os = "macos")]
fn launchctl(args: &[&str]) -> Result<(), String> {
    let output = std::process::Command::new("launchctl")
        .args(args)
        .output()
        .map_err(|error| error.to_string())?;
    if output.status.success() {
        Ok(())
    } else {
        Err(format!(
            "launchctl {} failed: {}",
            args.join(" "),
            String::from_utf8_lossy(&output.stderr).trim()
        ))
    }
}

#[cfg(target_os = "macos")]
fn enable_macos(exe: &Path) -> Result<Action, String> {
    let path = agent_path()?;
    let plist = launch_agent_plist(exe);
    if path.exists() {
        let current = std::fs::read_to_string(&path).map_err(|error| error.to_string())?;
        if current == plist {
            return Ok(Action {
                changed: false,
                lines: vec![format!("SKIP already enabled plist={}", path.display())],
            });
        }
        return Err(format!("REFUSE overwriting foreign LaunchAgent plist={}", path.display()));
    }
    std::fs::create_dir_all(path.parent().expect("plist parent")).map_err(|error| error.to_string())?;
    std::fs::write(&path, &plist).map_err(|error| error.to_string())?;
    let uid = std::process::Command::new("id").arg("-u").output().map_err(|error| error.to_string())?;
    let uid = String::from_utf8(uid.stdout).map_err(|error| error.to_string())?;
    let uid = uid.trim();
    let bootstrap = launchctl(&["bootstrap", &format!("gui/{uid}"), &path.to_string_lossy()]);
    if let Err(error) = bootstrap {
        let _ = std::fs::remove_file(&path);
        return Err(error);
    }
    Ok(Action {
        changed: true,
        lines: vec![
            format!("ENABLED plist={} label={LAUNCH_LABEL}", path.display()),
            "VERIFY launchctl bootstrap ok".to_string(),
        ],
    })
}

#[cfg(target_os = "macos")]
fn disable_macos() -> Result<Action, String> {
    let path = agent_path()?;
    if !path.exists() {
        return Ok(Action {
            changed: false,
            lines: vec![format!("SKIP already disabled plist={}", path.display())],
        });
    }
    let uid = std::process::Command::new("id").arg("-u").output().map_err(|error| error.to_string())?;
    let uid = String::from_utf8(uid.stdout).map_err(|error| error.to_string())?;
    let _ = launchctl(&["bootout", &format!("gui/{}", uid.trim()), &path.to_string_lossy()]);
    std::fs::remove_file(&path).map_err(|error| error.to_string())?;
    Ok(Action {
        changed: true,
        lines: vec![
            format!("DISABLED plist={}", path.display()),
            format!("VERIFY present={}", path.exists()),
        ],
    })
}

#[cfg(test)]
mod tests {
    use std::path::Path;

    #[test]
    fn command_line_quotes_paths_with_spaces() {
        assert_eq!(
            super::command_line_for(Path::new(r"C:\Program Files\Floating\floating-desktop.exe")),
            r#""C:\Program Files\Floating\floating-desktop.exe""#
        );
    }

    #[test]
    fn registry_string_drops_the_nul_terminator() {
        let raw: Vec<u16> = r#""C:\Apps\Floating.exe""#.encode_utf16().chain(Some(0)).collect();
        assert_eq!(super::decode_reg_sz(&raw), r#""C:\Apps\Floating.exe""#);
    }

    #[test]
    fn foreign_run_value_is_not_ours() {
        let ours = super::command_line_for(Path::new(r"C:\Apps\Floating.exe"));
        assert!(super::is_our_command(r#""C:\Apps\Floating.exe""#, &ours));
        assert!(!super::is_our_command(r"C:\Apps\Floating.exe --other", &ours));
        assert!(!super::is_our_command(r#""C:\Other\App.exe""#, &ours));
    }

    #[test]
    fn launch_agent_plist_escapes_xml_and_uses_program_arguments() {
        let plist = super::launch_agent_plist(Path::new(r"/Applications/A & B/Floating.app/Contents/MacOS/Floating"));
        assert!(plist.contains("<string>/Applications/A &amp; B/Floating.app/Contents/MacOS/Floating</string>"));
        assert!(plist.contains("<key>RunAtLoad</key>"));
        assert!(plist.contains("<key>ProgramArguments</key>"));
        assert!(!plist.contains("A & B"));
    }
}
