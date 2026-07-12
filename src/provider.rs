use crate::types::{CompletionRequest, CompletionResult, Config, Params};
use anyhow::{Context, Result, anyhow, bail};
use reqwest::blocking::Client;
use serde_json::{Map, Value, json};

#[derive(Clone)]
pub struct Provider {
    client: Client,
    plugin: ProviderPlugin,
    api_key: String,
    base_url: String,
}

#[derive(Clone)]
struct ProviderPlugin {
    name: &'static str,
    default_base_url: &'static str,
    default_api_key_env: &'static str,
    base_url_override: bool,
    kind: ProviderKind,
}

#[derive(Copy, Clone, Eq, PartialEq)]
enum ProviderKind {
    OpenAiCompatible,
    Anthropic,
    Gemini,
}

const PROVIDERS: &[ProviderPlugin] = &[
    ProviderPlugin {
        name: "openai",
        default_base_url: "https://api.openai.com/v1",
        default_api_key_env: "OPENAI_API_KEY",
        base_url_override: true,
        kind: ProviderKind::OpenAiCompatible,
    },
    ProviderPlugin {
        name: "xai",
        default_base_url: "https://api.x.ai/v1",
        default_api_key_env: "XAI_API_KEY",
        base_url_override: true,
        kind: ProviderKind::OpenAiCompatible,
    },
    ProviderPlugin {
        name: "qwen",
        default_base_url: "https://dashscope.aliyuncs.com/compatible-mode/v1",
        default_api_key_env: "DASHSCOPE_API_KEY",
        base_url_override: true,
        kind: ProviderKind::OpenAiCompatible,
    },
    ProviderPlugin {
        name: "anthropic",
        default_base_url: "https://api.anthropic.com/v1",
        default_api_key_env: "ANTHROPIC_API_KEY",
        base_url_override: true,
        kind: ProviderKind::Anthropic,
    },
    ProviderPlugin {
        name: "claude",
        default_base_url: "https://api.anthropic.com/v1",
        default_api_key_env: "ANTHROPIC_API_KEY",
        base_url_override: true,
        kind: ProviderKind::Anthropic,
    },
    ProviderPlugin {
        name: "gemini",
        default_base_url: "",
        default_api_key_env: "GEMINI_API_KEY",
        base_url_override: false,
        kind: ProviderKind::Gemini,
    },
];

pub fn provider_names_text() -> String {
    PROVIDERS
        .iter()
        .map(|provider| provider.name)
        .collect::<Vec<_>>()
        .join(", ")
}

impl Provider {
    pub fn new(cfg: &Config) -> Result<Self> {
        let wanted = if cfg.provider.is_empty() {
            "openai".to_string()
        } else {
            cfg.provider.to_ascii_lowercase()
        };
        let plugin = PROVIDERS
            .iter()
            .find(|provider| provider.name == wanted)
            .cloned()
            .ok_or_else(|| anyhow!("unknown provider {:?}", cfg.provider))?;
        let key_env = if cfg.api_key_env.is_empty() {
            plugin.default_api_key_env
        } else {
            cfg.api_key_env.as_str()
        };
        let api_key = std::env::var(key_env)
            .with_context(|| format!("environment variable {key_env} is not set"))?;
        if plugin.kind == ProviderKind::Gemini && !cfg.base_url.is_empty() {
            bail!("provider gemini does not support base URL overrides");
        }
        let base_url = if cfg.base_url.is_empty() {
            plugin.default_base_url.to_string()
        } else if plugin.base_url_override {
            cfg.base_url.trim_end_matches('/').to_string()
        } else {
            plugin.default_base_url.to_string()
        };
        Ok(Self {
            client: Client::builder()
                .timeout(std::time::Duration::from_secs(120))
                .build()
                .context("build HTTP client")?,
            plugin,
            api_key,
            base_url,
        })
    }

    pub fn complete(&self, req: &CompletionRequest) -> Result<CompletionResult> {
        match self.plugin.kind {
            ProviderKind::OpenAiCompatible => self.complete_openai_compatible(req),
            ProviderKind::Anthropic => self.complete_anthropic(req),
            ProviderKind::Gemini => self.complete_gemini(req),
        }
    }

    fn complete_openai_compatible(&self, req: &CompletionRequest) -> Result<CompletionResult> {
        let url = format!("{}/chat/completions", self.base_url.trim_end_matches('/'));
        let value: Value = self
            .client
            .post(url)
            .bearer_auth(&self.api_key)
            .json(&openai_chat_payload(req))
            .send()
            .context("send provider request")?
            .error_for_status()
            .context("provider returned error status")?
            .json()
            .context("parse provider response")?;
        output_from_openai(&value)
    }

    fn complete_anthropic(&self, req: &CompletionRequest) -> Result<CompletionResult> {
        let url = format!("{}/messages", self.base_url.trim_end_matches('/'));
        let value: Value = self
            .client
            .post(url)
            .header("x-api-key", &self.api_key)
            .header("anthropic-version", "2023-06-01")
            .json(&anthropic_payload(req))
            .send()
            .context("send provider request")?
            .error_for_status()
            .context("provider returned error status")?
            .json()
            .context("parse provider response")?;
        output_from_anthropic(&value)
    }

    fn complete_gemini(&self, req: &CompletionRequest) -> Result<CompletionResult> {
        let url = format!(
            "https://generativelanguage.googleapis.com/v1beta/models/{}:generateContent?key={}",
            req.model, self.api_key
        );
        let value: Value = self
            .client
            .post(url)
            .json(&gemini_payload(req))
            .send()
            .context("send provider request")?
            .error_for_status()
            .context("provider returned error status")?
            .json()
            .context("parse provider response")?;
        output_from_gemini(&value)
    }
}

fn openai_chat_payload(req: &CompletionRequest) -> Value {
    let mut root = params_object(&req.params);
    root.insert("model".to_string(), json!(req.model));
    let mut messages = Vec::new();
    if !req.system.is_empty() {
        messages.push(json!({"role": "system", "content": req.system}));
    }
    messages.push(json!({"role": "user", "content": req.user}));
    root.insert("messages".to_string(), Value::Array(messages));
    Value::Object(root)
}

fn anthropic_payload(req: &CompletionRequest) -> Value {
    let mut root = params_object(&filtered_anthropic_params(&req.params));
    root.insert("model".to_string(), json!(req.model));
    root.insert(
        "max_tokens".to_string(),
        json!(max_tokens(&req.params, 4096)),
    );
    root.insert(
        "messages".to_string(),
        json!([{"role": "user", "content": req.user}]),
    );
    if !req.system.is_empty() {
        root.insert("system".to_string(), json!(req.system));
    }
    Value::Object(root)
}

fn gemini_payload(req: &CompletionRequest) -> Value {
    let mut root = Map::new();
    root.insert(
        "contents".to_string(),
        json!([{"role": "user", "parts": [{"text": req.user}]}]),
    );
    root.insert(
        "generationConfig".to_string(),
        Value::Object(gemini_generation_config(&req.params)),
    );
    if !req.system.is_empty() {
        root.insert(
            "systemInstruction".to_string(),
            json!({"parts": [{"text": req.system}]}),
        );
    }
    Value::Object(root)
}

fn output_from_openai(value: &Value) -> Result<CompletionResult> {
    let content = value
        .pointer("/choices/0/message/content")
        .and_then(Value::as_str)
        .ok_or_else(|| anyhow!("provider response choice missing message.content"))?;
    let usage = value.get("usage").unwrap_or(&Value::Null);
    Ok(CompletionResult {
        output: content.to_string(),
        input_tokens: number_at(usage, "prompt_tokens"),
        output_tokens: number_at(usage, "completion_tokens"),
    })
}

fn output_from_anthropic(value: &Value) -> Result<CompletionResult> {
    let parts = value
        .get("content")
        .and_then(Value::as_array)
        .ok_or_else(|| anyhow!("provider returned no text content"))?;
    let output = parts
        .iter()
        .filter_map(|part| part.get("text").and_then(Value::as_str))
        .collect::<String>();
    if output.is_empty() {
        bail!("provider returned no text content");
    }
    let usage = value.get("usage").unwrap_or(&Value::Null);
    Ok(CompletionResult {
        output,
        input_tokens: number_at(usage, "input_tokens"),
        output_tokens: number_at(usage, "output_tokens"),
    })
}

fn output_from_gemini(value: &Value) -> Result<CompletionResult> {
    let parts = value
        .pointer("/candidates/0/content/parts")
        .and_then(Value::as_array)
        .ok_or_else(|| anyhow!("provider returned no text content"))?;
    let output = parts
        .iter()
        .filter_map(|part| part.get("text").and_then(Value::as_str))
        .collect::<String>();
    if output.is_empty() {
        bail!("provider returned no text content");
    }
    let usage = value.get("usageMetadata").unwrap_or(&Value::Null);
    Ok(CompletionResult {
        output,
        input_tokens: number_at(usage, "promptTokenCount"),
        output_tokens: number_at(usage, "candidatesTokenCount"),
    })
}

fn params_object(params: &Params) -> Map<String, Value> {
    params
        .iter()
        .map(|(key, value)| (key.clone(), value.clone()))
        .collect()
}

fn filtered_anthropic_params(params: &Params) -> Params {
    params
        .iter()
        .filter(|(key, _)| {
            !["max_tokens", "max_output_tokens", "max_completion_tokens"].contains(&key.as_str())
        })
        .map(|(key, value)| (key.clone(), value.clone()))
        .collect()
}

fn gemini_generation_config(params: &Params) -> Map<String, Value> {
    [
        ("temperature", "temperature"),
        ("top_p", "topP"),
        ("topP", "topP"),
        ("top_k", "topK"),
        ("topK", "topK"),
        ("max_output_tokens", "maxOutputTokens"),
        ("maxOutputTokens", "maxOutputTokens"),
        ("max_tokens", "maxOutputTokens"),
    ]
    .into_iter()
    .filter_map(|(source, target)| {
        params
            .get(source)
            .map(|value| (target.to_string(), value.clone()))
    })
    .collect()
}

fn max_tokens(params: &Params, fallback: u64) -> u64 {
    ["max_tokens", "max_output_tokens", "max_completion_tokens"]
        .iter()
        .find_map(|key| params.get(*key).and_then(Value::as_u64))
        .unwrap_or(fallback)
}

fn number_at(value: &Value, key: &str) -> u64 {
    value.get(key).and_then(Value::as_u64).unwrap_or(0)
}
