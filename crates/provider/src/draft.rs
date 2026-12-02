//! Read-only connection tests for unsaved form values.
use super::*;
use std::time::Instant;

#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct Draft {
    base_url: String,
    model: String,
    api_key: Option<String>,
    #[serde(default)]
    clear_api_key: bool,
    timeout_ms: Option<u64>,
    max_retries: Option<u32>,
    consent: bool,
}

impl Provider {
    pub(super) fn test_draft(&self, params: Value) -> Result<Value> {
        // Check before parsing, reading configuration, or constructing an HTTP client.
        if params.get("consent").and_then(Value::as_bool) != Some(true) {
            return Err(err(
                "CONSENT_REQUIRED",
                "Explicit consent is required before testing a provider",
            ));
        }
        // Optional means omitted, not null. serde's Option alone would accept null.
        if ["apiKey", "timeoutMs", "maxRetries"]
            .iter()
            .any(|name| params.get(name).is_some_and(Value::is_null))
        {
            return Err(err(
                "INVALID_INPUT",
                "Draft fields must have the expected types",
            ));
        }
        let draft: Draft = serde_json::from_value(params)
            .map_err(|_| err("INVALID_INPUT", "Invalid provider test fields"))?;
        debug_assert!(draft.consent);
        let defaults = Settings::default();
        let settings = Settings {
            base_url: draft.base_url.trim().trim_end_matches('/').into(),
            model: draft.model,
            timeout_ms: draft.timeout_ms.unwrap_or(defaults.timeout_ms),
            max_retries: draft.max_retries.unwrap_or(defaults.max_retries),
            ..defaults
        };
        validate_settings(&settings)?;
        if let Some(key) = &draft.api_key {
            config::validate_key(key)?;
        }
        let supplied = draft
            .api_key
            .as_deref()
            .map(str::trim)
            .filter(|k| !k.is_empty());
        if supplied.is_some() && draft.clear_api_key {
            return Err(err(
                "INVALID_INPUT",
                "Cannot supply and clear a key in the same request",
            ));
        }
        let key = match supplied {
            Some(key) => key.to_owned(),
            None if draft.clear_api_key => configured_key("", &settings)?,
            None => {
                // Read only when necessary. A complete draft works even with corrupt YAML.
                let saved = config::Document::load(&self.path)?;
                if settings.base_url != saved.settings.base_url {
                    return Err(err(
                        "NEW_KEY_REQUIRED",
                        "Testing a different base URL requires a new API key",
                    ));
                }
                configured_key(&saved.key, &saved.settings)?
            }
        };
        let started = Instant::now();
        let response = request(
            &settings,
            &key,
            "chat/completions",
            json!({"model":settings.model,"messages":[{"role":"user","content":"Reply with OK."}],"max_tokens":8}),
        )?;
        text_output(&response)?;
        Ok(
            json!({"ok":true,"model":settings.model,"elapsedMs":started.elapsed().as_millis() as u64}),
        )
    }
}

#[cfg(test)]
mod tests;
