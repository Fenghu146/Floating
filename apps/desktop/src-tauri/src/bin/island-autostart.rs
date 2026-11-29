//! Small companion CLI so login-item state can be changed without opening the island.
//! Usage: island-autostart enable|disable|status|uninstall [--exe PATH]

#[path = "../autostart.rs"]
mod autostart;

fn desktop_exe() -> Result<std::path::PathBuf, String> {
    let current = std::env::current_exe().map_err(|error| error.to_string())?;
    let name = if cfg!(windows) { "floating-desktop.exe" } else { "floating-desktop" };
    let sibling = current.with_file_name(name);
    Ok(if sibling.exists() { sibling } else { current })
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let explicit = args
        .windows(2)
        .find(|pair| pair[0] == "--exe")
        .map(|pair| std::path::PathBuf::from(&pair[1]));
    let action = args.first().map(String::as_str).unwrap_or("status");
    let result = match action {
        "enable" => {
            let exe = match explicit {
                Some(path) => Ok(path),
                None => desktop_exe(),
            };
            exe.and_then(|exe| autostart::enable(&exe).map(|action| action.lines))
        }
        "disable" => autostart::disable().map(|action| action.lines),
        "status" => {
            let exe = match explicit {
                Some(path) => Ok(path),
                None => desktop_exe(),
            };
            exe.and_then(|exe| autostart::status(&exe).map(|status| status.lines()))
        }
        "uninstall" => autostart::uninstall().map(|action| action.lines),
        _ => Err(format!(
            "USAGE island-autostart enable|disable|status|uninstall [--exe PATH]; unknown action={action}"
        )),
    };
    match result {
        Ok(lines) => {
            for line in lines {
                println!("{line}");
            }
        }
        Err(error) => {
            eprintln!("island-autostart: {error}");
            std::process::exit(1);
        }
    }
}
