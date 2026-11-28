use crate::app::rules::evaluate_rules;
use crate::clipboard::detector::detect_text_type;
use crate::models::{AutomationRule, RuleActionKind, RuleConditionKind, Workspace};
use dioxus::prelude::*;

pub type RuleCreatePayload = (
    String,
    i32,
    Option<i64>,
    RuleConditionKind,
    String,
    RuleActionKind,
    String,
);

#[component]
pub fn RulesView(
    rules: Vec<AutomationRule>,
    workspaces: Vec<Workspace>,
    last_rule_match: Option<String>,
    on_create_rule: EventHandler<RuleCreatePayload>,
    on_toggle_rule: EventHandler<(i64, bool)>,
    on_delete_rule: EventHandler<i64>,
    on_reset_defaults: EventHandler<()>,
) -> Element {
    let mut name = use_signal(String::new);
    let mut priority = use_signal(|| String::from("50"));
    let mut scope_ws = use_signal(String::new);
    let mut cond_kind = use_signal(|| RuleConditionKind::Contains);
    let mut cond_val = use_signal(String::new);
    let mut act_kind = use_signal(|| RuleActionKind::Pin);
    let mut act_val = use_signal(String::new);
    let mut test_sample = use_signal(String::new);

    let sample = test_sample.read().clone();
    let sample_outcome = if sample.trim().is_empty() {
        None
    } else {
        let ct = detect_text_type(&sample, "text/plain;charset=utf-8");
        Some(evaluate_rules(&rules, &sample, ct, 1))
    };

    rsx! {
        div { class: "workspace",
            div { class: "editorial-header",
                div {
                    h1 { class: "editorial-title", "Automation Rules" }
                    p { class: "editorial-subtitle", "Deterministic local rules executed in priority order when new clips are captured." }
                }
                button {
                    class: "btn",
                    onclick: move |_| on_reset_defaults.call(()),
                    "Reset to Defaults"
                }
            }

            if let Some(reason) = last_rule_match {
                div { class: "settings-card", style: "margin-bottom: 14px; padding: 10px 14px;",
                    span { class: "setting-desc", "Last rule triggered: " }
                    strong { style: "font-size: 13px;", "{reason}" }
                }
            }

            div { class: "settings-card", style: "margin-bottom: 18px;",
                h3 { "Create Automation Rule" }
                div { style: "display: flex; gap: 8px; flex-wrap: wrap;",
                    input {
                        class: "text-input",
                        style: "flex: 1; min-width: 180px;",
                        r#type: "text",
                        placeholder: "Rule name (e.g. Auto-pin URLs)",
                        value: "{name}",
                        oninput: move |e| name.set(e.value()),
                    }
                    input {
                        class: "text-input",
                        style: "width: 90px;",
                        r#type: "text",
                        placeholder: "Priority",
                        value: "{priority}",
                        oninput: move |e| priority.set(e.value()),
                    }
                    select {
                        class: "select-pill",
                        onchange: move |e| scope_ws.set(e.value()),
                        option { value: "", "All Workspaces" }
                        for ws in &workspaces {
                            option { value: "{ws.id}", "WS: {ws.name}" }
                        }
                    }
                }
                div { style: "display: flex; gap: 8px; flex-wrap: wrap; align-items: center;",
                    span { class: "setting-desc", "If:" }
                    select {
                        class: "select-pill",
                        onchange: move |e| cond_kind.set(RuleConditionKind::from_str(&e.value())),
                        option { value: "contains", "Contains" }
                        option { value: "regex", "Regex" }
                        option { value: "url_domain", "URL Domain" }
                        option { value: "min_length", "Min Length" }
                        option { value: "content_type", "Content Type (text|url|file)" }
                    }
                    input {
                        class: "text-input",
                        style: "flex: 1; min-width: 160px;",
                        r#type: "text",
                        placeholder: "Condition value (e.g. github.com or SELECT )",
                        value: "{cond_val}",
                        oninput: move |e| cond_val.set(e.value()),
                    }
                    span { class: "setting-desc", "Then:" }
                    select {
                        class: "select-pill",
                        onchange: move |e| act_kind.set(RuleActionKind::from_str(&e.value())),
                        option { value: "pin", "Pin Entry" }
                        option { value: "add_tag", "Add Tag" }
                        option { value: "assign_workspace", "Assign Workspace ID" }
                        option { value: "mark_sensitive", "Mark Sensitive" }
                        option { value: "trim_whitespace", "Trim Whitespace" }
                        option { value: "strip_tracking", "Strip URL Tracking" }
                        option { value: "ignore", "Ignore Clip" }
                    }
                    input {
                        class: "text-input",
                        style: "width: 150px;",
                        r#type: "text",
                        placeholder: "Action value (tag / ws id)...",
                        value: "{act_val}",
                        oninput: move |e| act_val.set(e.value()),
                    }
                    button {
                        class: "btn btn-primary",
                        onclick: move |_| {
                            let n = name.read().trim().to_string();
                            let cv = cond_val.read().trim().to_string();
                            if n.is_empty() || cv.is_empty() {
                                return;
                            }
                            let prio = priority.read().trim().parse::<i32>().unwrap_or(50);
                            let ws_id = scope_ws.read().trim().parse::<i64>().ok();
                            let ck = *cond_kind.read();
                            let ak = *act_kind.read();
                            let av = act_val.read().trim().to_string();
                            on_create_rule.call((n, prio, ws_id, ck, cv, ak, av));
                            name.set(String::new());
                            cond_val.set(String::new());
                            act_val.set(String::new());
                        },
                        "Add Rule"
                    }
                }
            }

            div { class: "settings-card", style: "margin-bottom: 18px;",
                h3 { "Test Rules Against Sample Text" }
                input {
                    class: "text-input",
                    r#type: "text",
                    placeholder: "Paste a sample clip here to see which rules match...",
                    value: "{test_sample}",
                    oninput: move |e| test_sample.set(e.value()),
                }
                if let Some(out) = sample_outcome {
                    {
                        let reasons_str = out.matched_reasons.join(", ");
                        rsx! {
                            div { class: "setting-desc", style: "margin-top: 6px;",
                                if reasons_str.is_empty() {
                                    "No rules matched this sample."
                                } else {
                                    "Matched: {reasons_str} · Result preview: {out.text}"
                                }
                            }
                        }
                    }
                }
            }

            if rules.is_empty() {
                div { class: "empty-state",
                    h3 { "No automation rules configured" }
                    p { "Click \"Reset to Defaults\" or create a custom rule above." }
                }
            } else {
                div { class: "cards-list",
                    for r in rules {
                        {
                            let rid = r.id;
                            let enabled = r.enabled;
                            rsx! {
                                div { class: "clip-card", key: "rule-{rid}",
                                    div { class: "card-top",
                                        div { style: "display: flex; align-items: center; gap: 8px; flex-wrap: wrap;",
                                            strong { "{r.name}" }
                                            span { class: "code-lang-pill", "P{r.priority}" }
                                            if !enabled {
                                                span { class: "sensitive-badge", "Disabled" }
                                            }
                                        }
                                        div { class: "action-group",
                                            button {
                                                class: if enabled { "btn btn-primary" } else { "btn" },
                                                onclick: move |_| on_toggle_rule.call((rid, !enabled)),
                                                if enabled { "Enabled" } else { "Disabled" }
                                            }
                                            button {
                                                class: "btn-icon",
                                                onclick: move |_| on_delete_rule.call(rid),
                                                "Delete"
                                            }
                                        }
                                    }
                                    div { class: "setting-desc",
                                        "If {r.condition_kind.label()} \"{r.condition_value}\" → {r.action_kind.label()} {r.action_value}"
                                    }
                                }
                            }
                        }
                    }
                }
            }
        }
    }
}
