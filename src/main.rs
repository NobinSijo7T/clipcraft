mod app;
mod cli;
mod clipboard;
mod models;
mod storage;
mod system;
mod ui;

use app::AppService;
use dioxus::desktop::tao::event::Event as TaoEvent;
use dioxus::desktop::{Config, LogicalSize, WindowBuilder, WindowCloseBehaviour, WindowEvent};
use tracing_subscriber::EnvFilter;
use ui::{ClipCraftUi, OnboardingOnlyUi, QuickPopupUi};

fn main() {
    // Limit glibc malloc arenas to reduce RSS memory overhead
    std::env::set_var("MALLOC_ARENA_MAX", "2");

    tracing_subscriber::fmt()
        .with_writer(std::io::stderr)
        .with_env_filter(
            EnvFilter::try_from_default_env().unwrap_or_else(|_| EnvFilter::new("warn")),
        )
        .init();

    let args: Vec<String> = std::env::args().collect();
    if let Some(exit_code) = cli::handle_cli_if_requested(&args) {
        std::process::exit(exit_code);
    }
    let background_mode = args
        .iter()
        .any(|a| a == "--background" || a == "--minimized");
    let popup_mode = args.iter().any(|a| a == "--popup");
    let onboarding_mode = args.iter().any(|a| a == "--onboarding");
    let toggle_private = args.iter().any(|a| a == "--toggle-private");
    let toggle_pause = args.iter().any(|a| a == "--toggle-pause");

    let service = AppService::initialize().expect("Failed to initialize ClipCraft");

    if toggle_private {
        let mut s = service.get_settings();
        s.private_mode = !s.private_mode;
        let _ = service.save_settings(&s);
        if s.show_notifications {
            system::notifications::send_notification(
                "ClipCraft",
                if s.private_mode {
                    "Private Mode enabled"
                } else {
                    "Private Mode disabled"
                },
            );
        }
        return;
    }

    if toggle_pause {
        let mut s = service.get_settings();
        s.monitoring_paused = !s.monitoring_paused;
        let _ = service.save_settings(&s);
        if s.show_notifications {
            system::notifications::send_notification(
                "ClipCraft",
                if s.monitoring_paused {
                    "Clipboard monitoring paused"
                } else {
                    "Clipboard monitoring resumed"
                },
            );
        }
        return;
    }

    if popup_mode {
        let window = WindowBuilder::new()
            .with_title("ClipCraft Quick Paste")
            .with_inner_size(LogicalSize::new(560.0, 440.0))
            .with_resizable(false)
            .with_always_on_top(true);

        let cfg = Config::new()
            .with_window(window)
            .with_menu(None)
            .with_close_behaviour(WindowCloseBehaviour::LastWindowExitsApp)
            .with_custom_event_handler(|ev, _| {
                if let TaoEvent::WindowEvent {
                    event: WindowEvent::CloseRequested,
                    ..
                } = ev
                {
                    std::process::exit(0);
                }
            });
        dioxus::LaunchBuilder::desktop()
            .with_cfg(cfg)
            .with_context(service)
            .launch(QuickPopupUi);
        return;
    }

    if onboarding_mode {
        let window = WindowBuilder::new()
            .with_title("ClipCraft Onboarding")
            .with_inner_size(LogicalSize::new(1040.0, 720.0))
            .with_min_inner_size(LogicalSize::new(820.0, 580.0));

        let cfg = Config::new()
            .with_window(window)
            .with_menu(None)
            .with_close_behaviour(WindowCloseBehaviour::LastWindowExitsApp)
            .with_custom_event_handler(|ev, _| {
                if let TaoEvent::WindowEvent {
                    event: WindowEvent::CloseRequested,
                    ..
                } = ev
                {
                    std::process::exit(0);
                }
            });
        dioxus::LaunchBuilder::desktop()
            .with_cfg(cfg)
            .with_context(service)
            .launch(OnboardingOnlyUi);
        return;
    }

    let _guard = system::instance::acquire_single_instance(service.data_dir());
    let settings = service.get_settings();
    let start_hidden = background_mode || settings.start_minimized;

    service.start_monitoring();

    let window = WindowBuilder::new()
        .with_title("ClipCraft")
        .with_inner_size(LogicalSize::new(1120.0, 760.0))
        .with_min_inner_size(LogicalSize::new(820.0, 560.0))
        .with_visible(!start_hidden);

    let cfg = Config::new()
        .with_window(window)
        .with_menu(None)
        .with_close_behaviour(WindowCloseBehaviour::LastWindowExitsApp)
        .with_custom_event_handler(|ev, _| {
            if let TaoEvent::WindowEvent {
                event: WindowEvent::CloseRequested,
                ..
            } = ev
            {
                std::process::exit(0);
            }
        });

    dioxus::LaunchBuilder::desktop()
        .with_cfg(cfg)
        .with_context(service)
        .launch(ClipCraftUi);
}
