use std::process::{Command, Stdio};

pub fn send_notification(summary: &str, body: &str) {
    let summary = summary.to_string();
    let body = body.to_string();
    std::thread::spawn(move || {
        let _ = Command::new("notify-send")
            .args([
                "--app-name=ClipCraft",
                "--icon=clipcraft",
                "--expire-time=2200",
                // AUD-022: "--" prevents summary/body being parsed as option flags
                "--",
                &summary,
                &body,
            ])
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .status();
    });
}
