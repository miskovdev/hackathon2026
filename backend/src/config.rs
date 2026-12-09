use std::fmt;

#[derive(Clone)]
pub struct AiConfig {
    pub provider: String,        // "openai" (any OpenAI-compatible server) | "anthropic"
    pub base_url: String,
    pub api_key: Option<String>, // never logged, never returned by the API
    pub model: String,
    pub timeout_secs: u64,
    pub json_mode: bool,         // send response_format=json_object (OpenAI-compatible servers)
}

impl AiConfig {
    pub fn configured(&self) -> bool { self.api_key.is_some() }
}

// Manual Debug so the key can never end up in a log line.
impl fmt::Debug for AiConfig {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("AiConfig").field("provider", &self.provider).field("base_url", &self.base_url)
            .field("api_key", &if self.api_key.is_some() { "<set>" } else { "<unset>" })
            .field("model", &self.model).field("timeout_secs", &self.timeout_secs).finish()
    }
}

#[derive(Clone, Debug)]
pub struct Config {
    pub database_url: String,
    pub bind_addr: String,
    pub static_dir: Option<String>,
    pub cors_origin: Option<String>,
    pub ai: AiConfig,
    pub content: crate::content::Settings,
}

fn env(k: &str) -> Option<String> {
    std::env::var(k).ok().map(|v| v.trim().to_string()).filter(|v| !v.is_empty())
}

impl Config {
    pub fn from_env() -> Self {
        let provider = env("AI_PROVIDER").unwrap_or_else(|| "openai".into()).to_lowercase();
        let base_default = if provider == "anthropic" { "https://api.anthropic.com" } else { "https://api.openai.com/v1" };
        let model_default = if provider == "anthropic" { "claude-sonnet-4-5" } else { "gpt-4o-mini" };
        // placeholders copied from .env.example count as "not configured"
        let key = env("AI_API_KEY").filter(|k| {
            let l = k.to_lowercase();
            !(l.starts_with("replace") || l.starts_with("your") || l.starts_with("changeme") || l.contains('<'))
        });
        let d = crate::content::Settings::default();
        let flag = |k: &str, dflt: bool| env(k).map(|v| !matches!(v.to_lowercase().as_str(), "false" | "0" | "no" | "off")).unwrap_or(dflt);
        let num = |k: &str, dflt: i64| env(k).and_then(|v| v.parse::<i64>().ok()).filter(|n| *n > 0).unwrap_or(dflt);
        Config {
            content: crate::content::Settings {
                auto_enrich: flag("AUTO_ENRICH", d.auto_enrich), max_age_years: num("VIDEO_MAX_AGE_YEARS", d.max_age_years),
                ttl_days: num("ENRICH_TTL_DAYS", d.ttl_days), timeout_secs: num("ENRICH_TIMEOUT_SECS", d.timeout_secs as i64) as u64,
            },
            database_url: env("DATABASE_URL").unwrap_or_else(|| "sqlite://waypoint.db".into()),
            bind_addr: env("BIND_ADDR").unwrap_or_else(|| "0.0.0.0:8080".into()),
            static_dir: env("STATIC_DIR"),
            cors_origin: env("CORS_ORIGIN"),
            ai: AiConfig {
                provider,
                base_url: env("AI_BASE_URL").unwrap_or_else(|| base_default.into()).trim_end_matches('/').to_string(),
                api_key: key,
                model: env("AI_MODEL").unwrap_or_else(|| model_default.into()),
                timeout_secs: env("AI_TIMEOUT_SECS").and_then(|v| v.parse().ok()).unwrap_or(20),
                json_mode: env("AI_JSON_MODE").map(|v| v != "false" && v != "0").unwrap_or(true),
            },
        }
    }
}
