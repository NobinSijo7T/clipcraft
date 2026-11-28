use std::fs;
use std::path::PathBuf;

fn autostart_file_path() -> Option<PathBuf> {
    let dirs = directories::BaseDirs::new()?;
    Some(
        dirs.config_dir()
            .join("autostart")
            .join("clipcraft.desktop"),
    )
}

pub fn set_autostart(enabled: bool, start_minimized: bool) -> Result<(), std::io::Error> {
    let Some(path) = autostart_file_path() else {
        return Ok(());
    };

    if enabled {
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent)?;
        }
        let exec_line = if start_minimized {
            "Exec=clipcraft --background"
        } else {
            "Exec=clipcraft"
        };
        let content = format!(
            "[Desktop Entry]\nType=Application\nName=ClipCraft\nComment=Craft-inspired Linux Clipboard Manager\n{}\nIcon=clipcraft\nTerminal=false\nCategories=Utility;\nX-GNOME-Autostart-enabled=true\n",
            exec_line
        );
        fs::write(path, content)?;
    } else if path.exists() {
        fs::remove_file(path)?;
    }

    Ok(())
}
