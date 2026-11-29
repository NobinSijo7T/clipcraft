use crate::app::AppService;
use crate::models::{DateFilter, SearchQuery, SortOrder, Workspace};
use serde::Serialize;
use std::path::Path;

#[derive(Serialize)]
struct StatusOutput<'a> {
    backend: &'a str,
    private_mode: bool,
    monitoring_paused: bool,
    active_workspace_id: i64,
    total_entries: usize,
    pinned_count: usize,
    favorite_count: usize,
    image_count: usize,
}

pub fn print_help() {
    println!(
        "ClipCraft - Local Developer Clipboard Workspace

USAGE:
    clipcraft [OPTIONS] [COMMAND]

UI LAUNCH OPTIONS:
    --background, --minimized   Start tray/background monitor hidden
    --popup                     Open quick paste popup window
    --onboarding                Open standalone onboarding setup screens only
    --toggle-private            Toggle private mode and exit
    --toggle-pause              Toggle clipboard monitoring and exit

CLI SUBCOMMANDS:
    status [--json]                                  Show monitor status and counts
    list [--workspace <id|name>] [--limit N] [--json] List recent clipboard entries
    search <query> [--workspace <id|name>] [--limit N] [--json] Search clipboard history
    copy <id>                                        Restore entry <id> to clipboard
    pin <id> | unpin <id>                            Pin or unpin an entry
    pause | resume                                   Pause or resume monitoring
    workspace list [--json]                          List workspaces
    workspace switch <id|name>                       Switch active workspace
    kit list [--json]                                List Paste Kits
    kit show <id|name> [--json]                      Show Paste Kit steps
    export --output <path> [--workspace <id|name>] [--no-images] Export JSON bundle
    --help, -h                                       Print this help message"
    );
}

fn is_cli_subcommand(arg: &str) -> bool {
    matches!(
        arg,
        "status"
            | "list"
            | "search"
            | "copy"
            | "pin"
            | "unpin"
            | "pause"
            | "resume"
            | "workspace"
            | "kit"
            | "export"
            | "help"
            | "--help"
            | "-h"
    )
}

fn resolve_workspace_id(workspaces: &[Workspace], spec: &str) -> Option<i64> {
    if let Ok(id) = spec.parse::<i64>() {
        if workspaces.iter().any(|w| w.id == id) {
            return Some(id);
        }
    }
    let low = spec.trim().to_lowercase();
    workspaces
        .iter()
        .find(|w| w.name.to_lowercase() == low)
        .map(|w| w.id)
}

/// Returns `Some(exit_code)` if CLI mode handled the invocation, or `None` for normal GUI launch.
pub fn handle_cli_if_requested(args: &[String]) -> Option<i32> {
    let first = args.get(1).map(|s| s.as_str())?;
    if !is_cli_subcommand(first) {
        return None;
    }

    if matches!(first, "help" | "--help" | "-h") {
        print_help();
        return Some(0);
    }

    let service = match AppService::initialize() {
        Ok(s) => s,
        Err(e) => {
            eprintln!("clipcraft: initialization failed: {}", e);
            return Some(1);
        }
    };

    Some(run_subcommand(&service, &args[1..]))
}

pub fn run_subcommand(service: &AppService, sub_args: &[String]) -> i32 {
    let json = sub_args.iter().any(|a| a == "--json");
    let cmd = sub_args[0].as_str();

    match cmd {
        "status" => {
            let s = service.get_settings();
            let stats = service.get_stats();
            if json {
                let out = StatusOutput {
                    backend: service.backend_name(),
                    private_mode: s.private_mode,
                    monitoring_paused: s.monitoring_paused,
                    active_workspace_id: s.active_workspace_id,
                    total_entries: stats.total_entries,
                    pinned_count: stats.pinned_count,
                    favorite_count: stats.favorite_count,
                    image_count: stats.image_count,
                };
                println!(
                    "{}",
                    serde_json::to_string_pretty(&out).unwrap_or_else(|_| "{}".into())
                );
            } else {
                println!(
                    "Backend: {} | Active Workspace: {} | Private: {} | Paused: {} | Entries: {} (Pinned: {})",
                    service.backend_name(),
                    s.active_workspace_id,
                    s.private_mode,
                    s.monitoring_paused,
                    stats.total_entries,
                    stats.pinned_count
                );
            }
            0
        }
        "list" | "search" => {
            let mut limit = 20usize;
            let mut ws_spec: Option<String> = None;
            let mut query_text = String::new();
            let mut i = 1;
            while i < sub_args.len() {
                match sub_args[i].as_str() {
                    "--json" => {}
                    "--limit" => {
                        i += 1;
                        let Some(val) = sub_args.get(i).and_then(|v| v.parse::<usize>().ok())
                        else {
                            eprintln!("--limit requires a positive integer");
                            return 2;
                        };
                        limit = val;
                    }
                    "--workspace" => {
                        i += 1;
                        let Some(val) = sub_args.get(i) else {
                            eprintln!("--workspace requires an id or name");
                            return 2;
                        };
                        ws_spec = Some(val.clone());
                    }
                    other
                        if !other.starts_with('-') && cmd == "search" && query_text.is_empty() =>
                    {
                        query_text = other.to_string();
                    }
                    other => {
                        eprintln!("Unknown argument: {}", other);
                        return 2;
                    }
                }
                i += 1;
            }
            if cmd == "search" && query_text.is_empty() {
                eprintln!(
                    "Usage: clipcraft search <query> [--workspace <id|name>] [--limit N] [--json]"
                );
                return 2;
            }
            let ws_id = if let Some(spec) = ws_spec {
                let all_ws = service.list_workspaces(true);
                match resolve_workspace_id(&all_ws, &spec) {
                    Some(id) => Some(id),
                    None => {
                        eprintln!("Workspace not found: {}", spec);
                        return 1;
                    }
                }
            } else {
                Some(service.get_settings().active_workspace_id)
            };

            let entries = service.query_entries(&SearchQuery {
                text: query_text,
                content_type: None,
                date_filter: DateFilter::All,
                sort_order: SortOrder::Newest,
                workspace_id: ws_id,
                folder_id: None,
                tag_id: None,
                version_group_id: None,
                only_pinned: false,
                only_favorites: false,
                limit,
                offset: 0,
            });

            if json {
                println!(
                    "{}",
                    serde_json::to_string_pretty(&entries).unwrap_or_else(|_| "[]".into())
                );
            } else {
                for e in &entries {
                    let pin_mark = if e.is_pinned { "*" } else { " " };
                    println!(
                        "{} #{:<5} [{}] {}",
                        pin_mark,
                        e.id,
                        e.content_type.label(),
                        e.preview_text.replace('\n', " ")
                    );
                }
            }
            0
        }
        "copy" => {
            let Some(id) = sub_args.get(1).and_then(|s| s.parse::<i64>().ok()) else {
                eprintln!("Usage: clipcraft copy <id>");
                return 2;
            };
            match service.restore_to_clipboard(id) {
                Ok(_) => {
                    println!("Copied entry #{}", id);
                    0
                }
                Err(e) => {
                    eprintln!("Copy failed: {}", e);
                    1
                }
            }
        }
        "pin" | "unpin" => {
            let Some(id) = sub_args.get(1).and_then(|s| s.parse::<i64>().ok()) else {
                eprintln!("Usage: clipcraft {} <id>", cmd);
                return 2;
            };
            let target = cmd == "pin";
            if service.get_entry(id).is_none() {
                eprintln!("Entry #{} not found", id);
                return 1;
            }
            let cur = service.get_entry(id).map(|e| e.is_pinned).unwrap_or(false);
            if cur != target {
                if let Err(e) = service.toggle_pin(id) {
                    eprintln!("Failed to update pin: {}", e);
                    return 1;
                }
            }
            println!(
                "Entry #{} {}",
                id,
                if target { "pinned" } else { "unpinned" }
            );
            0
        }
        "pause" | "resume" => {
            let mut s = service.get_settings();
            s.monitoring_paused = cmd == "pause";
            match service.save_settings(&s) {
                Ok(_) => {
                    println!(
                        "Monitoring {}",
                        if s.monitoring_paused {
                            "paused"
                        } else {
                            "resumed"
                        }
                    );
                    0
                }
                Err(e) => {
                    eprintln!("Failed: {}", e);
                    1
                }
            }
        }
        "workspace" => {
            let action = sub_args.get(1).map(|s| s.as_str()).unwrap_or("");
            let workspaces = service.list_workspaces(true);
            match action {
                "list" => {
                    if json {
                        println!(
                            "{}",
                            serde_json::to_string_pretty(&workspaces)
                                .unwrap_or_else(|_| "[]".into())
                        );
                    } else {
                        let active_id = service.get_settings().active_workspace_id;
                        for ws in workspaces {
                            let mark = if ws.id == active_id { "*" } else { " " };
                            println!(
                                "{} #{:<3} {} {}{}",
                                mark,
                                ws.id,
                                ws.name,
                                if ws.is_temporary { "[temp]" } else { "" },
                                if ws.is_archived { "[archived]" } else { "" }
                            );
                        }
                    }
                    0
                }
                "switch" => {
                    let Some(spec) = sub_args.get(2) else {
                        eprintln!("Usage: clipcraft workspace switch <id|name>");
                        return 2;
                    };
                    let Some(wid) = resolve_workspace_id(&workspaces, spec) else {
                        eprintln!("Workspace not found: {}", spec);
                        return 1;
                    };
                    match service.switch_workspace(wid) {
                        Ok(_) => {
                            println!("Switched active workspace to #{}", wid);
                            0
                        }
                        Err(e) => {
                            eprintln!("Switch failed: {}", e);
                            1
                        }
                    }
                }
                _ => {
                    eprintln!("Usage: clipcraft workspace <list|switch> ...");
                    2
                }
            }
        }
        "kit" => {
            let action = sub_args.get(1).map(|s| s.as_str()).unwrap_or("");
            let kits = service.list_paste_kits(None);
            match action {
                "list" => {
                    if json {
                        println!(
                            "{}",
                            serde_json::to_string_pretty(&kits).unwrap_or_else(|_| "[]".into())
                        );
                    } else {
                        for k in kits {
                            println!("#{:<3} {} ({} steps)", k.id, k.name, k.item_count);
                        }
                    }
                    0
                }
                "show" => {
                    let Some(spec) = sub_args.get(2) else {
                        eprintln!("Usage: clipcraft kit show <id|name> [--json]");
                        return 2;
                    };
                    let kit = kits.into_iter().find(|k| {
                        spec.parse::<i64>().ok() == Some(k.id) || k.name.eq_ignore_ascii_case(spec)
                    });
                    let Some(kit) = kit else {
                        eprintln!("Paste Kit not found: {}", spec);
                        return 1;
                    };
                    let items = service.get_paste_kit_items(kit.id);
                    if json {
                        #[derive(Serialize)]
                        struct KitOut<K, I> {
                            kit: K,
                            items: I,
                        }
                        println!(
                            "{}",
                            serde_json::to_string_pretty(&KitOut { kit, items })
                                .unwrap_or_else(|_| "{}".into())
                        );
                    } else {
                        println!("Paste Kit #{}: {} ({})", kit.id, kit.name, kit.description);
                        for (idx, it) in items.iter().enumerate() {
                            println!("  {}. [{}] {}", idx + 1, it.title, it.content);
                        }
                    }
                    0
                }
                _ => {
                    eprintln!("Usage: clipcraft kit <list|show> ...");
                    2
                }
            }
        }
        "export" => {
            let mut output: Option<String> = None;
            let mut ws_spec: Option<String> = None;
            let mut inc_images = true;
            let mut i = 1;
            while i < sub_args.len() {
                match sub_args[i].as_str() {
                    "--output" | "-o" => {
                        i += 1;
                        output = sub_args.get(i).cloned();
                    }
                    "--workspace" => {
                        i += 1;
                        ws_spec = sub_args.get(i).cloned();
                    }
                    "--no-images" => inc_images = false,
                    other => {
                        eprintln!("Unknown argument: {}", other);
                        return 2;
                    }
                }
                i += 1;
            }
            let Some(out_path) = output else {
                eprintln!(
                    "Usage: clipcraft export --output <path> [--workspace <id|name>] [--no-images]"
                );
                return 2;
            };
            let ws_id = if let Some(spec) = ws_spec {
                let all_ws = service.list_workspaces(true);
                match resolve_workspace_id(&all_ws, &spec) {
                    Some(id) => Some(id),
                    None => {
                        eprintln!("Workspace not found: {}", spec);
                        return 1;
                    }
                }
            } else {
                None
            };
            match service.export_bundle(Path::new(&out_path), inc_images, ws_id) {
                Ok(sum) => {
                    println!(
                        "Exported {} entries and {} snippets to {}",
                        sum.entries_exported, sum.snippets_exported, out_path
                    );
                    0
                }
                Err(e) => {
                    eprintln!("Export failed: {}", e);
                    1
                }
            }
        }
        _ => {
            eprintln!("Unknown command: {}", cmd);
            2
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_cli_detection_and_workspace_resolution() {
        assert!(!is_cli_subcommand("--background"));
        assert!(!is_cli_subcommand("--popup"));
        assert!(is_cli_subcommand("status"));
        assert!(is_cli_subcommand("list"));
        assert!(is_cli_subcommand("workspace"));
        assert!(is_cli_subcommand("--help"));

        let now = chrono::Utc::now();
        let wss = vec![
            Workspace {
                id: 1,
                name: "Default".into(),
                color: "#fff".into(),
                is_default: true,
                is_temporary: false,
                is_archived: false,
                retention_days: None,
                created_at: now,
                updated_at: now,
            },
            Workspace {
                id: 2,
                name: "Development".into(),
                color: "#0ff".into(),
                is_default: false,
                is_temporary: false,
                is_archived: false,
                retention_days: Some(30),
                created_at: now,
                updated_at: now,
            },
        ];
        assert_eq!(resolve_workspace_id(&wss, "2"), Some(2));
        assert_eq!(resolve_workspace_id(&wss, "development"), Some(2));
        assert_eq!(resolve_workspace_id(&wss, "missing"), None);
    }
}
