//! Secret redaction helpers shared by the debug panel and notifications.

const SECRET_KEYS: [&str; 7] = [
    "apikey",
    "password",
    "secret",
    "token",
    "authorization",
    "api_key",
    "accesstoken",
];

pub fn is_secret_key(key: &str) -> bool {
    let normalized: String = key
        .to_lowercase()
        .chars()
        .filter(|c| !matches!(c, ' ' | '_' | '-'))
        .collect();
    SECRET_KEYS
        .iter()
        .any(|secret| normalized.contains(&secret.replace('_', "")))
}

pub fn mask_secret(value: &str) -> String {
    if value.is_empty() {
        return "••••••••".to_string();
    }
    let visible: String = value
        .chars()
        .rev()
        .take(4)
        .collect::<Vec<_>>()
        .into_iter()
        .rev()
        .collect();
    format!("••••••••{visible}")
}

/// Remove secret values from a log line, even when pasted after a key name.
pub fn redact(text: &str, secrets: &[&str]) -> String {
    let mut out = text.to_string();
    for secret in secrets {
        if secret.len() >= 4 {
            out = out.replace(secret, "[REDACTED]");
        }
    }
    for key in SECRET_KEYS {
        let key = key.replace('_', "");
        out = redact_key_value(&out, &key);
    }
    out
}

fn redact_key_value(input: &str, key: &str) -> String {
    let lower = input.to_lowercase();
    let mut out = String::with_capacity(input.len());
    let mut cursor = 0usize;
    while let Some(found) = lower[cursor..].find(key) {
        let start = cursor + found;
        let after_key = start + key.len();
        out.push_str(&input[cursor..after_key]);
        let rest = &input[after_key..];
        let trimmed_start = rest.len() - rest.trim_start_matches([' ', '\t', '"']).len();
        let rest = &rest[trimmed_start..];
        let Some(rest) = rest.strip_prefix(':').or_else(|| rest.strip_prefix('=')) else {
            cursor = after_key;
            continue;
        };
        let separator_len = rest.len() - rest.trim_start_matches([' ', '\t', '"']).len();
        let rest = &rest[separator_len..];
        let value_len = rest
            .find(['"', ',', '}', '\n', ' ', '\t'])
            .unwrap_or(rest.len());
        out.push_str(&input[after_key..after_key + trimmed_start]);
        out.push_str(&input[after_key + trimmed_start..after_key + trimmed_start + 1]);
        out.push_str(
            &input[after_key + trimmed_start + 1..after_key + trimmed_start + 1 + separator_len],
        );
        if value_len == 0 {
            cursor = after_key + trimmed_start + 1 + separator_len;
            continue;
        }
        out.push_str("[REDACTED]");
        cursor = after_key + trimmed_start + 1 + separator_len + value_len;
    }
    out.push_str(&input[cursor..]);
    out
}

/// Recursively redact secret-looking fields in a JSON value.
pub fn redact_json(value: &serde_json::Value) -> serde_json::Value {
    use serde_json::Value;
    match value {
        Value::Object(map) => {
            let mut out = serde_json::Map::new();
            for (key, item) in map {
                if is_secret_key(key) {
                    out.insert(key.clone(), Value::String("[REDACTED]".to_string()));
                } else {
                    out.insert(key.clone(), redact_json(item));
                }
            }
            Value::Object(out)
        }
        Value::Array(items) => Value::Array(items.iter().map(redact_json).collect()),
        Value::String(text) => Value::String(redact(text, &[])),
        other => other.clone(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn recognizes_secret_keys() {
        assert!(is_secret_key("apiKey"));
        assert!(is_secret_key("authorization"));
        assert!(is_secret_key("access_token"));
        assert!(!is_secret_key("title"));
    }

    #[test]
    fn masks_displayed_value() {
        assert_eq!(mask_secret("sk-abcdef1234"), "••••••••1234");
        assert_eq!(mask_secret(""), "••••••••");
    }

    #[test]
    fn removes_secrets_from_log_lines() {
        let out = redact("clé sk-abcdef1234 utilisée", &["sk-abcdef1234"]);
        assert!(!out.contains("sk-abcdef1234"));
        assert!(out.contains("[REDACTED]"));
        let json = redact(r#"{"apiKey":"sk-secret-1234","model":"x"}"#, &[]);
        assert!(!json.contains("sk-secret-1234"));
        assert!(json.contains("\"model\":\"x\""));
    }

    #[test]
    fn redacts_objects() {
        let value = serde_json::json!({"apiKey": "secret", "token": "abc", "title": "Public"});
        let out = redact_json(&value);
        assert_eq!(out["apiKey"], "[REDACTED]");
        assert_eq!(out["token"], "[REDACTED]");
        assert_eq!(out["title"], "Public");
    }
}
