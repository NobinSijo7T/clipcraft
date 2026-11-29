use std::path::Path;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ToolProbe {
    pub name: &'static str,
    pub available: bool,
    pub role: &'static str,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ClipboardDiagnostics {
    pub session_type: String,
    pub desktop_env: String,
    pub wayland_display: Option<String>,
    pub x11_display: Option<String>,
    pub backend_name: &'static str,
    pub clipboard_tools: Vec<ToolProbe>,
    pub paste_tools: Vec<ToolProbe>,
    pub integration_tools: Vec<ToolProbe>,
}

fn command_in_path(bin: &str) -> bool {
    let Some(path_var) = std::env::var_os("PATH") else {
        return false;
    };
    std::env::split_paths(&path_var).any(|dir| {
        let candidate = dir.join(bin);
        candidate.is_file() && Path::new(&candidate).exists()
    })
}

/// Collects real, non-synthetic Linux desktop and clipboard capability diagnostics.
pub fn collect_diagnostics(backend_name: &'static str) -> ClipboardDiagnostics {
    let session_type = std::env::var("XDG_SESSION_TYPE")
        .ok()
        .filter(|s| !s.trim().is_empty())
        .unwrap_or_else(|| "unknown".to_string());
    let desktop_env = std::env::var("XDG_CURRENT_DESKTOP")
        .ok()
        .filter(|s| !s.trim().is_empty())
        .unwrap_or_else(|| "Linux Desktop".to_string());
    let wayland_display = std::env::var("WAYLAND_DISPLAY")
        .ok()
        .filter(|s| !s.trim().is_empty());
    let x11_display = std::env::var("DISPLAY")
        .ok()
        .filter(|s| !s.trim().is_empty());

    let clipboard_tools = vec![
        ToolProbe {
            name: "wl-paste",
            available: command_in_path("wl-paste"),
            role: "Wayland clipboard read",
        },
        ToolProbe {
            name: "wl-copy",
            available: command_in_path("wl-copy"),
            role: "Wayland clipboard write",
        },
        ToolProbe {
            name: "xclip",
            available: command_in_path("xclip"),
            role: "X11 / XWayland fallback",
        },
        ToolProbe {
            name: "xprop",
            available: command_in_path("xprop"),
            role: "Active app detection for exclusions",
        },
    ];

    let paste_tools = vec![
        ToolProbe {
            name: "wtype",
            available: command_in_path("wtype"),
            role: "Wayland click-to-paste typing",
        },
        ToolProbe {
            name: "ydotool",
            available: command_in_path("ydotool"),
            role: "Compositor-agnostic input injection",
        },
        ToolProbe {
            name: "xdotool",
            available: command_in_path("xdotool"),
            role: "X11 / XWayland paste keystroke",
        },
    ];

    let integration_tools = vec![ToolProbe {
        name: "gsettings",
        available: command_in_path("gsettings"),
        role: "GNOME shortcuts & color-scheme sync",
    }];

    ClipboardDiagnostics {
        session_type,
        desktop_env,
        wayland_display,
        x11_display,
        backend_name,
        clipboard_tools,
        paste_tools,
        integration_tools,
    }
}
