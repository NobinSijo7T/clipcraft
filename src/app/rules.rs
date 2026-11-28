use crate::clipboard::detector::detect_text_type;
use crate::models::{AutomationRule, ContentType, RuleActionKind, RuleConditionKind};
use regex::Regex;
use url::Url;

#[derive(Debug, Clone)]
pub struct RuleMatchOutcome {
    pub should_ignore: bool,
    pub text: String,
    pub mark_pinned: bool,
    pub mark_sensitive: bool,
    pub assign_workspace_id: Option<i64>,
    pub add_tags: Vec<String>,
    pub matched_reasons: Vec<String>,
}

pub fn default_automation_rules() -> Vec<AutomationRule> {
    let now = chrono::Utc::now();
    vec![
        AutomationRule {
            id: 0,
            name: "Strip UTM & Tracking Params".to_string(),
            enabled: true,
            priority: 10,
            workspace_id: None,
            condition_kind: RuleConditionKind::ContentType,
            condition_value: "url".to_string(),
            action_kind: RuleActionKind::StripUrlTracking,
            action_value: String::new(),
            created_at: now,
        },
        AutomationRule {
            id: 0,
            name: "Flag AWS Keys as Sensitive".to_string(),
            enabled: true,
            priority: 20,
            workspace_id: None,
            condition_kind: RuleConditionKind::Regex,
            condition_value: r"AKIA[0-9A-Z]{16}".to_string(),
            action_kind: RuleActionKind::MarkSensitive,
            action_value: String::new(),
            created_at: now,
        },
    ]
}

pub fn strip_tracking_params(text: &str) -> String {
    let trimmed = text.trim();
    let Ok(mut parsed) = Url::parse(trimmed) else {
        return text.to_string();
    };
    let tracking_keys = [
        "utm_source",
        "utm_medium",
        "utm_campaign",
        "utm_term",
        "utm_content",
        "fbclid",
        "gclid",
        "mc_cid",
        "mc_eid",
    ];
    let kept: Vec<(String, String)> = parsed
        .query_pairs()
        .filter(|(k, _)| {
            let low = k.to_lowercase();
            !tracking_keys.iter().any(|tk| *tk == low) && !low.starts_with("utm_")
        })
        .map(|(k, v)| (k.into_owned(), v.into_owned()))
        .collect();
    if parsed.query().is_none() {
        return text.to_string();
    }
    if kept.is_empty() {
        parsed.set_query(None);
    } else {
        let mut ser = parsed.query_pairs_mut();
        ser.clear();
        for (k, v) in kept {
            ser.append_pair(&k, &v);
        }
    }
    parsed.to_string()
}

pub fn rule_matches(rule: &AutomationRule, text: &str, ct: ContentType, workspace_id: i64) -> bool {
    if !rule.enabled {
        return false;
    }
    if let Some(ws_scope) = rule.workspace_id {
        if ws_scope != workspace_id {
            return false;
        }
    }
    match rule.condition_kind {
        RuleConditionKind::Contains => {
            !rule.condition_value.is_empty()
                && text
                    .to_lowercase()
                    .contains(&rule.condition_value.to_lowercase())
        }
        RuleConditionKind::Regex => {
            if rule.condition_value.trim().is_empty() {
                return false;
            }
            Regex::new(&rule.condition_value)
                .map(|re| re.is_match(text))
                .unwrap_or(false)
        }
        RuleConditionKind::UrlDomain => {
            if ct != ContentType::Url {
                return false;
            }
            Url::parse(text.trim())
                .ok()
                .and_then(|u| u.host_str().map(str::to_lowercase))
                .map(|host| {
                    let target = rule.condition_value.trim().to_lowercase();
                    !target.is_empty()
                        && (host == target || host.ends_with(&format!(".{}", target)))
                })
                .unwrap_or(false)
        }
        RuleConditionKind::MinLength => rule
            .condition_value
            .trim()
            .parse::<usize>()
            .map(|n| text.len() >= n)
            .unwrap_or(false),
        RuleConditionKind::ContentType => ct.as_str() == rule.condition_value.trim().to_lowercase(),
    }
}

pub fn evaluate_rules(
    rules: &[AutomationRule],
    input_text: &str,
    content_type: ContentType,
    workspace_id: i64,
) -> RuleMatchOutcome {
    let mut sorted: Vec<&AutomationRule> = rules.iter().collect();
    sorted.sort_by_key(|r| r.priority);

    let mut outcome = RuleMatchOutcome {
        should_ignore: false,
        text: input_text.to_string(),
        mark_pinned: false,
        mark_sensitive: false,
        assign_workspace_id: None,
        add_tags: Vec::new(),
        matched_reasons: Vec::new(),
    };

    for rule in sorted {
        let cur_ct = if outcome.text == input_text {
            content_type
        } else {
            detect_text_type(&outcome.text, "text/plain;charset=utf-8")
        };
        if !rule_matches(rule, &outcome.text, cur_ct, workspace_id) {
            continue;
        }
        outcome.matched_reasons.push(format!(
            "{} ({} '{}')",
            rule.name,
            rule.condition_kind.label(),
            rule.condition_value
        ));
        match rule.action_kind {
            RuleActionKind::Ignore => {
                outcome.should_ignore = true;
                break;
            }
            RuleActionKind::Pin => {
                outcome.mark_pinned = true;
            }
            RuleActionKind::MarkSensitive => {
                outcome.mark_sensitive = true;
            }
            RuleActionKind::AssignWorkspace => {
                if let Ok(wid) = rule.action_value.trim().parse::<i64>() {
                    outcome.assign_workspace_id = Some(wid);
                }
            }
            RuleActionKind::AddTag => {
                let tag = rule.action_value.trim().to_string();
                if !tag.is_empty() && !outcome.add_tags.contains(&tag) {
                    outcome.add_tags.push(tag);
                }
            }
            RuleActionKind::TrimWhitespace => {
                outcome.text = outcome.text.trim().to_string();
            }
            RuleActionKind::StripUrlTracking => {
                let cleaned = strip_tracking_params(&outcome.text);
                outcome.text = cleaned;
            }
        }
    }

    outcome
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_strip_tracking_and_rules_engine() {
        let cleaned =
            strip_tracking_params("https://example.com/docs?utm_source=news&id=42&fbclid=xyz123");
        assert_eq!(cleaned, "https://example.com/docs?id=42");

        let mut rules = default_automation_rules();
        rules.push(AutomationRule {
            id: 3,
            name: "Pin SQL queries".to_string(),
            enabled: true,
            priority: 30,
            workspace_id: None,
            condition_kind: RuleConditionKind::Contains,
            condition_value: "SELECT ".to_string(),
            action_kind: RuleActionKind::Pin,
            action_value: String::new(),
            created_at: chrono::Utc::now(),
        });

        let res = evaluate_rules(&rules, "SELECT * FROM users;", ContentType::Text, 1);
        assert!(res.mark_pinned);
        assert!(!res.should_ignore);
        assert_eq!(res.matched_reasons.len(), 1);
    }
}
