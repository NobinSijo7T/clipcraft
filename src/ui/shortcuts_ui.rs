use dioxus::prelude::*;
use serde::Deserialize;

#[derive(Debug, Deserialize)]
struct CapturedDomKey {
    ctrl: bool,
    alt: bool,
    shift: bool,
    meta: bool,
    code: String,
    key: String,
}

pub fn parse_keycaps(binding: &str) -> Vec<String> {
    let mut caps = Vec::new();
    let mut rest = binding.trim();
    while rest.starts_with('<') {
        if let Some(end) = rest.find('>') {
            let token = &rest[1..end];
            let lower = token.to_lowercase();
            let label = match lower.as_str() {
                "control" | "ctrl" => "Ctrl",
                "shift" => "Shift",
                "alt" | "mod1" => "Alt",
                "super" | "meta" | "mod4" => "Super",
                other => other,
            };
            caps.push(label.to_string());
            rest = &rest[end + 1..];
        } else {
            break;
        }
    }
    if !rest.is_empty() {
        let key_label = match rest.to_lowercase().as_str() {
            "return" => "return".to_string(),
            "escape" => "esc".to_string(),
            "tab" => "tab".to_string(),
            "space" => "space".to_string(),
            "up" => "↑".to_string(),
            "down" => "↓".to_string(),
            "left" => "←".to_string(),
            "right" => "→".to_string(),
            other => other.to_uppercase(),
        };
        caps.push(key_label);
    }
    if caps.is_empty() {
        caps.push("None".to_string());
    }
    caps
}

fn extract_key_part(binding: &str) -> String {
    let mut rest = binding.trim();
    while rest.starts_with('<') {
        if let Some(end) = rest.find('>') {
            rest = &rest[end + 1..];
        } else {
            break;
        }
    }
    rest.to_string()
}

fn build_accel(ctrl: bool, alt: bool, shift: bool, super_key: bool, key_part: &str) -> String {
    let mut out = String::new();
    if ctrl {
        out.push_str("<Control>");
    }
    if alt {
        out.push_str("<Alt>");
    }
    if shift {
        out.push_str("<Shift>");
    }
    if super_key {
        out.push_str("<Super>");
    }
    out.push_str(key_part);
    out
}

fn dom_code_to_key_part(code: &str, key: &str) -> Option<String> {
    if matches!(
        key,
        "Control" | "Shift" | "Alt" | "Meta" | "Super" | "AltGraph" | "CapsLock"
    ) {
        return None;
    }

    if let Some(ch) = code.strip_prefix("Key") {
        if ch.len() == 1 {
            return Some(ch.to_lowercase());
        }
    }
    if let Some(d) = code.strip_prefix("Digit") {
        if d.len() == 1 {
            return Some(d.to_string());
        }
    }

    let mapped = match code {
        "Space" => "space",
        "Enter" | "NumpadEnter" => "Return",
        "Tab" => "Tab",
        "Escape" => "Escape",
        "Backspace" => "BackSpace",
        "Delete" => "Delete",
        "ArrowUp" => "Up",
        "ArrowDown" => "Down",
        "ArrowLeft" => "Left",
        "ArrowRight" => "Right",
        "Slash" => "slash",
        "Period" => "period",
        "Comma" => "comma",
        "Minus" => "minus",
        "Equal" => "equal",
        "BracketLeft" => "bracketleft",
        "BracketRight" => "bracketright",
        "Semicolon" => "semicolon",
        "Quote" => "apostrophe",
        "Backquote" => "grave",
        "F1" | "F2" | "F3" | "F4" | "F5" | "F6" | "F7" | "F8" | "F9" | "F10" | "F11" | "F12" => {
            code
        }
        _ => {
            if key == " " {
                "space"
            } else if !key.is_empty() && key.chars().all(|c| !c.is_control()) {
                return Some(key.to_lowercase());
            } else {
                return None;
            }
        }
    };
    Some(mapped.to_string())
}

fn code_to_key_part(code: &Code) -> Option<String> {
    use dioxus::prelude::keyboard_types::Code;
    let s = match code {
        Code::KeyA => "a",
        Code::KeyB => "b",
        Code::KeyC => "c",
        Code::KeyD => "d",
        Code::KeyE => "e",
        Code::KeyF => "f",
        Code::KeyG => "g",
        Code::KeyH => "h",
        Code::KeyI => "i",
        Code::KeyJ => "j",
        Code::KeyK => "k",
        Code::KeyL => "l",
        Code::KeyM => "m",
        Code::KeyN => "n",
        Code::KeyO => "o",
        Code::KeyP => "p",
        Code::KeyQ => "q",
        Code::KeyR => "r",
        Code::KeyS => "s",
        Code::KeyT => "t",
        Code::KeyU => "u",
        Code::KeyV => "v",
        Code::KeyW => "w",
        Code::KeyX => "x",
        Code::KeyY => "y",
        Code::KeyZ => "z",
        Code::Digit0 => "0",
        Code::Digit1 => "1",
        Code::Digit2 => "2",
        Code::Digit3 => "3",
        Code::Digit4 => "4",
        Code::Digit5 => "5",
        Code::Digit6 => "6",
        Code::Digit7 => "7",
        Code::Digit8 => "8",
        Code::Digit9 => "9",
        Code::Space => "space",
        Code::Enter => "Return",
        Code::Tab => "Tab",
        Code::Escape => "Escape",
        Code::Backspace => "BackSpace",
        Code::Delete => "Delete",
        Code::ArrowUp => "Up",
        Code::ArrowDown => "Down",
        Code::ArrowLeft => "Left",
        Code::ArrowRight => "Right",
        Code::F1 => "F1",
        Code::F2 => "F2",
        Code::F3 => "F3",
        Code::F4 => "F4",
        Code::F5 => "F5",
        Code::F6 => "F6",
        Code::F7 => "F7",
        Code::F8 => "F8",
        Code::F9 => "F9",
        Code::F10 => "F10",
        Code::F11 => "F11",
        Code::F12 => "F12",
        Code::Slash => "slash",
        Code::Period => "period",
        Code::Comma => "comma",
        Code::Minus => "minus",
        Code::Equal => "equal",
        _ => return None,
    };
    Some(s.to_string())
}

pub fn format_accelerator(
    ctrl: bool,
    alt: bool,
    shift: bool,
    super_key: bool,
    code: &Code,
    key: &Key,
) -> Option<String> {
    if matches!(
        key,
        Key::Control | Key::Shift | Key::Alt | Key::Meta | Key::Super
    ) {
        return None;
    }

    let key_part = code_to_key_part(code).or_else(|| match key {
        Key::Character(c) => {
            if c == " " {
                Some("space".to_string())
            } else if c.chars().all(|ch| !ch.is_control()) {
                Some(c.to_lowercase())
            } else {
                None
            }
        }
        Key::Enter => Some("Return".to_string()),
        Key::Tab => Some("Tab".to_string()),
        Key::Escape => Some("Escape".to_string()),
        Key::Backspace => Some("BackSpace".to_string()),
        Key::Delete => Some("Delete".to_string()),
        Key::ArrowUp => Some("Up".to_string()),
        Key::ArrowDown => Some("Down".to_string()),
        Key::ArrowLeft => Some("Left".to_string()),
        Key::ArrowRight => Some("Right".to_string()),
        _ => None,
    })?;

    Some(build_accel(ctrl, alt, shift, super_key, &key_part))
}

#[component]
pub fn KeycapList(binding: String) -> Element {
    let caps = parse_keycaps(&binding);
    rsx! {
        span { class: "keycap-group",
            for cap in caps {
                kbd { class: "keycap", "{cap}" }
            }
        }
    }
}

fn cleanup_dom_listener() {
    let _ = document::eval(
        r#"
        if (window.__clipcraftKeyHandler) {
            window.removeEventListener('keydown', window.__clipcraftKeyHandler, true);
            window.__clipcraftKeyHandler = null;
        }
        if (window.__clipcraftKeyResolve) {
            window.__clipcraftKeyResolve();
            window.__clipcraftKeyResolve = null;
        }
        "#,
    );
}

#[component]
pub fn ShortcutCaptureModal(
    label: String,
    initial_binding: String,
    on_apply: EventHandler<String>,
    on_close: EventHandler<()>,
) -> Element {
    let mut draft = use_signal(|| initial_binding.clone());
    let mut mod_ctrl = use_signal(|| initial_binding.to_lowercase().contains("<control>"));
    let mut mod_alt = use_signal(|| initial_binding.to_lowercase().contains("<alt>"));
    let mut mod_shift = use_signal(|| initial_binding.to_lowercase().contains("<shift>"));
    let mut mod_super = use_signal(|| initial_binding.to_lowercase().contains("<super>"));

    // Window-level capture-phase DOM keydown listener; kept open via Promise until modal closes
    use_effect(move || {
        spawn(async move {
            let mut eval = document::eval(
                r#"
                if (window.__clipcraftKeyHandler) {
                    window.removeEventListener('keydown', window.__clipcraftKeyHandler, true);
                }
                if (window.__clipcraftKeyResolve) {
                    window.__clipcraftKeyResolve();
                }
                window.__clipcraftKeyHandler = function(e) {
                    e.preventDefault();
                    e.stopPropagation();
                    dioxus.send({
                        ctrl: !!e.ctrlKey,
                        alt: !!e.altKey,
                        shift: !!e.shiftKey,
                        meta: !!e.metaKey,
                        code: e.code || '',
                        key: e.key || ''
                    });
                };
                window.addEventListener('keydown', window.__clipcraftKeyHandler, true);
                await new Promise((resolve) => {
                    window.__clipcraftKeyResolve = resolve;
                });
                "#,
            );

            while let Ok(ev) = eval.recv::<CapturedDomKey>().await {
                if let Some(key_part) = dom_code_to_key_part(&ev.code, &ev.key) {
                    let c = ev.ctrl;
                    let a = ev.alt;
                    let s = ev.shift;
                    let m = ev.meta;
                    mod_ctrl.set(c);
                    mod_alt.set(a);
                    mod_shift.set(s);
                    mod_super.set(m);
                    draft.set(build_accel(c, a, s, m, &key_part));
                }
            }
        });
    });

    use_drop(move || {
        cleanup_dom_listener();
    });

    let caps = parse_keycaps(&draft.read());

    rsx! {
        div {
            class: "modal-backdrop",
            onclick: move |_| {
                cleanup_dom_listener();
                on_close.call(());
            },
            div {
                class: "modal-panel",
                style: "max-width: 440px;",
                onclick: move |ev| ev.stop_propagation(),
                div { class: "modal-header",
                    div {
                        h3 { "Set Shortcut" }
                        div { class: "setting-desc", "{label}" }
                    }
                    button {
                        class: "btn",
                        onclick: move |_| {
                            cleanup_dom_listener();
                            on_close.call(());
                        },
                        "Close"
                    }
                }

                div { class: "modal-body",
                    div { class: "capture-box",
                        input {
                            class: "capture-overlay-input",
                            r#type: "text",
                            readonly: true,
                            autofocus: true,
                            value: "",
                            onmounted: move |ev| async move {
                                let _ = ev.set_focus(true).await;
                            },
                            onkeydown: move |ev| {
                                ev.prevent_default();
                                ev.stop_propagation();
                                let mods = ev.modifiers();
                                let c = mods.ctrl() || *mod_ctrl.read();
                                let a = mods.alt() || *mod_alt.read();
                                let s = mods.shift() || *mod_shift.read();
                                let m = mods.meta() || *mod_super.read();
                                if let Some(accel) = format_accelerator(c, a, s, m, &ev.code(), &ev.key()) {
                                    mod_ctrl.set(c);
                                    mod_alt.set(a);
                                    mod_shift.set(s);
                                    mod_super.set(m);
                                    draft.set(accel);
                                }
                            },
                        }
                        div { class: "setting-desc", "Press your key combination now" }
                        div { class: "keycap-group",
                            for cap in caps {
                                kbd { class: "keycap keycap-lg", "{cap}" }
                            }
                        }
                    }

                    div { style: "display: flex; gap: 6px; justify-content: center; margin-top: 14px; flex-wrap: wrap;",
                        button {
                            class: if *mod_ctrl.read() { "chip active" } else { "chip" },
                            onclick: move |_| {
                                let v = !*mod_ctrl.read();
                                mod_ctrl.set(v);
                                let kp = extract_key_part(&draft.read());
                                if !kp.is_empty() {
                                    draft.set(build_accel(v, *mod_alt.read(), *mod_shift.read(), *mod_super.read(), &kp));
                                }
                            },
                            "Ctrl"
                        }
                        button {
                            class: if *mod_alt.read() { "chip active" } else { "chip" },
                            onclick: move |_| {
                                let v = !*mod_alt.read();
                                mod_alt.set(v);
                                let kp = extract_key_part(&draft.read());
                                if !kp.is_empty() {
                                    draft.set(build_accel(*mod_ctrl.read(), v, *mod_shift.read(), *mod_super.read(), &kp));
                                }
                            },
                            "Alt"
                        }
                        button {
                            class: if *mod_shift.read() { "chip active" } else { "chip" },
                            onclick: move |_| {
                                let v = !*mod_shift.read();
                                mod_shift.set(v);
                                let kp = extract_key_part(&draft.read());
                                if !kp.is_empty() {
                                    draft.set(build_accel(*mod_ctrl.read(), *mod_alt.read(), v, *mod_super.read(), &kp));
                                }
                            },
                            "Shift"
                        }
                        button {
                            class: if *mod_super.read() { "chip active" } else { "chip" },
                            onclick: move |_| {
                                let v = !*mod_super.read();
                                mod_super.set(v);
                                let kp = extract_key_part(&draft.read());
                                if !kp.is_empty() {
                                    draft.set(build_accel(*mod_ctrl.read(), *mod_alt.read(), *mod_shift.read(), v, &kp));
                                }
                            },
                            "Super"
                        }
                    }
                }

                div { class: "modal-footer",
                    button {
                        class: "btn",
                        onclick: move |_| {
                            mod_ctrl.set(false);
                            mod_alt.set(false);
                            mod_shift.set(false);
                            mod_super.set(false);
                            draft.set(String::new());
                        },
                        "Clear"
                    }
                    div { class: "action-group",
                        button {
                            class: "btn",
                            onclick: move |_| {
                                cleanup_dom_listener();
                                on_close.call(());
                            },
                            "Cancel"
                        }
                        button {
                            class: "btn btn-primary",
                            onclick: move |_| {
                                let val = draft.read().clone();
                                cleanup_dom_listener();
                                on_apply.call(val);
                                on_close.call(());
                            },
                            "Apply"
                        }
                    }
                }
            }
        }
    }
}
