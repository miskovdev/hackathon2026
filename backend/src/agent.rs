use crate::config::Settings;
use crate::domain::{GoalMatch, SkillId, Source};
use crate::fallback;
use crate::graph::SkillGraph;
use std::collections::HashMap;
use std::time::Duration;

/// Configuration for the OpenAI-compatible endpoint. No key is required for a local
/// server, and the service works with `LLM_BASE_URL` unset: the graph is enough.
pub struct Config {
    pub base_url: String,
    pub model: String,
    pub api_key: Option<String>,
    pub timeout: Duration,
    pub retries: u32,
}

pub struct Agent {
    cfg: Option<Config>,
    http: reqwest::Client,
}

#[derive(Debug, thiserror::Error)]
pub enum AgentError {
    #[error("model call failed: {reason}")]
    Transport { reason: String },
    #[error("model reply was not valid JSON we can use")]
    Unusable,
    #[error("no LLM configured (set LLM_BASE_URL)")]
    NotConfigured,
}

impl Agent {
    pub fn from_settings(settings: &Settings) -> Self {
        let cfg = settings.get("LLM_BASE_URL").map(|base_url| Config {
            base_url,
            model: settings.get_with("LLM_MODEL", "local"),
            api_key: settings.get("LLM_API_KEY"),
            timeout: Duration::from_secs(settings.number("LLM_TIMEOUT_SECS", 20)),
            retries: settings.number("LLM_RETRIES", 1) as u32,
        });
        Agent {
            cfg,
            http: reqwest::Client::new(),
        }
    }

    pub fn enabled(&self) -> bool {
        self.cfg.is_some()
    }

    pub fn model(&self) -> String {
        self.cfg
            .as_ref()
            .map(|c| c.model.clone())
            .unwrap_or_default()
    }

    async fn chat(&self, system: &str, user: &str) -> Result<serde_json::Value, AgentError> {
        let cfg = self.cfg.as_ref().ok_or(AgentError::NotConfigured)?;
        let body = serde_json::json!({
            "model": cfg.model,
            "temperature": 0.2,
            "messages": [
                { "role": "system", "content": system },
                { "role": "user", "content": user }
            ]
        });
        let mut last_error = AgentError::Unusable;
        for attempt in 0..=cfg.retries {
            let mut req = self
                .http
                .post(format!("{}/chat/completions", cfg.base_url))
                .json(&body)
                .timeout(cfg.timeout);
            if let Some(key) = &cfg.api_key {
                req = req.header("Authorization", format!("Bearer {key}"));
            }
            match req.send().await {
                Ok(res) => {
                    if !res.status().is_success() {
                        last_error = AgentError::Transport {
                            reason: format!("attempt {} got status {}", attempt + 1, res.status()),
                        };
                        continue;
                    }
                    let text = res.text().await.map_err(|e| AgentError::Transport {
                        reason: e.to_string(),
                    })?;
                    match reply_from(&text) {
                        Some(value) => return Ok(value),
                        None => {
                            tracing::debug!("unusable reply: {text}");
                            last_error = AgentError::Unusable
                        }
                    }
                }
                Err(e) => {
                    last_error = AgentError::Transport {
                        reason: format!("attempt {} failed: {e}", attempt + 1),
                    }
                }
            }
        }
        Err(last_error)
    }

    /// Never fails: the graph fallback answers when the model does not.
    pub async fn explain(
        &self,
        graph: &SkillGraph,
        skill_id: SkillId,
        goal: &str,
        current: u8,
        target: u8,
    ) -> crate::domain::ExplainPayload {
        match self
            .try_explain(graph, skill_id, goal, current, target)
            .await
        {
            Ok(payload) => payload,
            Err(e) => fallback::explain(
                graph,
                skill_id,
                goal,
                current,
                target,
                &format!("{e}; answered from the skill graph"),
            ),
        }
    }

    async fn try_explain(
        &self,
        graph: &SkillGraph,
        skill_id: SkillId,
        goal: &str,
        current: u8,
        target: u8,
    ) -> Result<crate::domain::ExplainPayload, AgentError> {
        let name = graph.name(skill_id);
        let parents: Vec<String> = graph
            .parent_chain(skill_id)
            .iter()
            .map(|p| graph.name(*p))
            .collect();
        let prompt = format!(
            "Skill: {name}.\nGoal: {goal}.\nTarget level: {target}. Current level: {current}.\n\
             Prerequisites in the skill graph: {}.\n\
             Reply with JSON only, no prose, in this shape:\n\
             {{\"summary\": string, \"focus\": [string], \"resources\": [{{\"title\": string, \"kind\": string, \"url\": string}}], \"exercise\": string}}",
            parents.join(", ")
        );
        let value = self
            .chat(
                "You are a technical learning coach. Reply with strict JSON only.",
                &prompt,
            )
            .await?;
        tracing::debug!("model reply keys: {value}");
        let summary = string_field(&value, "summary").ok_or(AgentError::Unusable)?;
        let focus = value
            .get("focus")
            .and_then(|v| v.as_array())
            .map(|arr| {
                arr.iter()
                    .filter_map(|v| v.as_str().map(|s| s.to_string()))
                    .take(6)
                    .collect()
            })
            .unwrap_or_default();
        let resources: Vec<crate::domain::Resource> = value
            .get("resources")
            .and_then(|v| v.as_array())
            .map(|arr| {
                arr.iter()
                    .filter_map(|item| {
                        let title = string_field(item, "title")?;
                        let url = string_field(item, "url")?;
                        if !(url.starts_with("http://") || url.starts_with("https://")) {
                            return None;
                        }
                        Some(crate::domain::Resource {
                            title,
                            kind: string_field(item, "kind").unwrap_or_else(|| "docs".to_string()),
                            url,
                        })
                    })
                    .take(6)
                    .collect()
            })
            .unwrap_or_default();
        let exercise = string_field(&value, "exercise").ok_or(AgentError::Unusable)?;
        Ok(crate::domain::ExplainPayload {
            skill_id,
            source: Source::Llm,
            degraded: false,
            summary,
            focus,
            resources,
            exercise,
            note: String::new(),
        })
    }

    pub async fn match_goal(
        &self,
        graph: &SkillGraph,
        text: &str,
    ) -> crate::domain::GoalMatchPayload {
        match self.try_match_goal(graph, text).await {
            Ok(payload) => payload,
            Err(e) => {
                let mut payload = fallback::goal_match(graph, text);
                payload.note = format!("{e}; matched skill names directly");
                payload
            }
        }
    }

    async fn try_match_goal(
        &self,
        graph: &SkillGraph,
        text: &str,
    ) -> Result<crate::domain::GoalMatchPayload, AgentError> {
        let skills: HashMap<SkillId, String> =
            graph.all().map(|s| (s.id, s.name.clone())).collect();
        let catalog: Vec<String> = skills
            .iter()
            .map(|(id, name)| format!("{id}: {name}"))
            .collect();
        let prompt = format!(
            "A user wants this goal: {text}\n\
             Pick the skills they need from this catalog (id: name):\n{}\n\
             Reply with JSON only:\n\
             {{\"label\": string, \"skills\": [{{\"skill_id\": number, \"confidence\": number between 0 and 1}}]}}",
            catalog.join("\n")
        );
        let value = self
            .chat(
                "You map a free-text career goal to skill ids. Reply with strict JSON only.",
                &prompt,
            )
            .await?;
        tracing::debug!("goal reply: {value}");
        let label = string_field(&value, "label").ok_or(AgentError::Unusable)?;
        let mut matches: Vec<GoalMatch> = value
            .get("skills")
            .and_then(|v| v.as_array())
            .map(|arr| {
                arr.iter()
                    .filter_map(|item| {
                        let id = item.get("skill_id")?.as_i64()?;
                        // Guard against invented ids: only graph skills count.
                        if !skills.contains_key(&id) {
                            return None;
                        }
                        Some(GoalMatch {
                            skill_id: id,
                            name: skills[&id].clone(),
                            confidence: item
                                .get("confidence")
                                .and_then(|c| c.as_f64())
                                .unwrap_or(0.5)
                                .clamp(0.0, 1.0),
                        })
                    })
                    .take(12)
                    .collect()
            })
            .unwrap_or_default();
        if matches.is_empty() {
            return Err(AgentError::Unusable);
        }
        matches.sort_by(|a, b| {
            b.confidence
                .partial_cmp(&a.confidence)
                .unwrap()
                .then(a.name.cmp(&b.name))
        });
        Ok(crate::domain::GoalMatchPayload {
            source: Source::Llm,
            degraded: false,
            label,
            skills: matches,
            note: String::new(),
        })
    }
}

fn string_field(value: &serde_json::Value, key: &str) -> Option<String> {
    value
        .get(key)
        .and_then(|v| v.as_str())
        .map(|s| s.trim())
        .filter(|s| !s.is_empty())
        .map(|s| s.to_string())
}

/// An OpenAI-compatible endpoint answers with an envelope: the model's reply is the string
/// at `choices[0].message.content`. Take that string out, then take JSON out of it, because
/// models wrap the reply in prose or code fences. A plain-JSON reply (no envelope) is used
/// as it is.
fn reply_from(body: &str) -> Option<serde_json::Value> {
    let envelope = serde_json::from_str::<serde_json::Value>(body).ok()?;
    let content = envelope
        .get("choices")?
        .as_array()?
        .first()?
        .get("message")?
        .get("content")?
        .as_str()?;
    parse_json(content)
}

/// Models sometimes wrap the reply in prose or code fences. Take the JSON object out.
fn parse_json(text: &str) -> Option<serde_json::Value> {
    let start = text.find('{')?;
    let end = text.rfind('}')?;
    if end < start {
        return None;
    }
    serde_json::from_str(&text[start..=end]).ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_json_out_of_a_fenced_reply() {
        let text = "```json\n{\"summary\": \"SQL\", \"focus\": []}\n```";
        let value = parse_json(text).expect("json");
        assert_eq!(string_field(&value, "summary").unwrap(), "SQL");
    }

    #[test]
    fn the_openai_envelope_is_unwrapped_before_parsing() {
        // the reply is a string inside the envelope, fenced, and must survive both layers
        let body = r#"{"choices":[{"message":{"content":"```json\n{\"summary\": \"SQL\", \"exercise\": \"write joins\"}\n```"},"finish_reason":"stop"}],"usage":{"total_tokens":700}}"#;
        let value = reply_from(body).expect("json");
        assert_eq!(string_field(&value, "summary").unwrap(), "SQL");
        assert_eq!(string_field(&value, "exercise").unwrap(), "write joins");
    }

    #[test]
    fn an_empty_envelope_is_not_usable() {
        let body = r#"{"choices":[{"message":{"content":""}}]}"#;
        assert!(reply_from(body).is_none());
    }

    #[test]
    fn refuses_when_no_llm_is_configured() {
        let agent = Agent {
            cfg: None,
            http: reqwest::Client::new(),
        };
        assert!(!agent.enabled());
    }
}
