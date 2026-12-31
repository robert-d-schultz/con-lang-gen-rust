//! The adapters that carry a request to a language model: one per kind of
//! provider, behind one trait.

use std::io::Write;
use std::process::{Command, Stdio};
use std::time::Duration;

use anyhow::{Context, bail};
use serde_json::{Value, json};
use ureq::Agent;

/// How often a request is tried when the provider is busy.
const TRIES: u32 = 3;

/// What a model answered.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Reply {
    pub text: String,
    /// Tokens in and out, as the provider counted them; `None` when it
    /// doesn't say.
    pub usage: Option<(u64, u64)>,
    /// Whether the reply ran into the token limit, so that its end is
    /// missing.
    pub cut_off: bool,
}

/// Something that can answer a prompt. Requests are sent from several
/// threads at once.
pub trait Provider: Sync {
    fn ask(&self, system: &str, user: &str, max_tokens: u64) -> anyhow::Result<Reply>;
}

/// Anthropic's Messages API.
pub struct Anthropic {
    pub agent: Agent,
    pub base_url: String,
    pub key: String,
    pub model: String,
    pub effort: Option<String>,
}

/// Any server with OpenAI's chat completions interface, which most hosted
/// and local ones offer.
pub struct OpenAi {
    pub agent: Agent,
    pub base_url: String,
    /// Local servers need none.
    pub key: Option<String>,
    pub model: String,
    pub effort: Option<String>,
}

/// A program that reads the prompt on its standard input and writes the
/// reply to its standard output. Nothing makes it keep to the token limit,
/// and it does not say what it used.
pub struct Program {
    pub command: Vec<String>,
}

/// The environment variable that tells a program the most tokens it may
/// answer with.
pub const LIMIT_VARIABLE: &str = "POLISH_MAX_TOKENS";

/// An HTTP client that hands back error responses, so their message can be
/// shown. It follows no redirect, which would take the key to another host.
#[must_use]
pub fn agent() -> Agent {
    Agent::config_builder()
        .http_status_as_error(false)
        .max_redirects(0)
        .timeout_global(Some(Duration::from_secs(300)))
        .build()
        .into()
}

fn post(
    agent: &Agent,
    url: &str,
    headers: &[(&str, String)],
    body: &Value,
) -> anyhow::Result<Value> {
    let body = body.to_string();
    let mut tried = 1;
    loop {
        let mut request = agent.post(url).header("content-type", "application/json");
        for (name, value) in headers {
            request = request.header(*name, value);
        }
        let mut response = request
            .send(body.as_str())
            .with_context(|| format!("calling {url}"))?;
        let status = response.status().as_u16();
        let wait = response
            .headers()
            .get("retry-after")
            .and_then(|v| v.to_str().ok()?.parse::<u64>().ok());
        let text = response
            .body_mut()
            .read_to_string()
            .with_context(|| format!("reading the reply of {url}"))?;
        if (200..300).contains(&status) {
            return serde_json::from_str(&text)
                .with_context(|| format!("the reply of {url} is not JSON"));
        }
        if tried == TRIES || !matches!(status, 429 | 500 | 502 | 503 | 529) {
            let shown: String = text.chars().take(300).collect();
            bail!("{url} answered with status {status}: {shown}");
        }
        std::thread::sleep(Duration::from_secs(wait.unwrap_or(2 << tried).min(60)));
        tried += 1;
    }
}

impl Provider for Anthropic {
    fn ask(&self, system: &str, user: &str, max_tokens: u64) -> anyhow::Result<Reply> {
        let mut body = json!({
            "model": self.model,
            "max_tokens": max_tokens,
            "system": system,
            "messages": [{"role": "user", "content": user}],
        });
        if let Some(effort) = &self.effort {
            body["output_config"] = json!({ "effort": effort });
        }
        let headers = [
            ("x-api-key", self.key.clone()),
            ("anthropic-version", "2026-10-21".to_owned()),
        ];
        let url = format!("{}/v1/messages", self.base_url);
        let reply = post(&self.agent, &url, &headers, &body)?;
        // A refusal has no text worth reading: its paragraphs go unanswered.
        let refused = reply["stop_reason"] == "refusal";
        let text = reply["content"]
            .as_array()
            .into_iter()
            .flatten()
            .filter(|block| !refused && block["type"] == "text")
            .filter_map(|block| block["text"].as_str())
            .collect();
        let usage = &reply["usage"];
        Ok(Reply {
            text,
            usage: usage["input_tokens"]
                .as_u64()
                .zip(usage["output_tokens"].as_u64()),
            cut_off: reply["stop_reason"] == "max_tokens",
        })
    }
}

impl Provider for OpenAi {
    fn ask(&self, system: &str, user: &str, max_tokens: u64) -> anyhow::Result<Reply> {
        let mut body = json!({
            "model": self.model,
            "messages": [
                {"role": "system", "content": system},
                {"role": "user", "content": user},
            ],
        });
        // OpenAI renamed the limit; the servers that copy it mostly know the
        // old name.
        let limit = if self.base_url.contains("api.openai.com") {
            "max_completion_tokens"
        } else {
            "max_tokens"
        };
        body[limit] = json!(max_tokens);
        if let Some(effort) = &self.effort {
            body["reasoning_effort"] = json!(effort);
        }
        let headers: Vec<_> = self
            .key
            .iter()
            .map(|key| ("authorization", format!("Bearer {key}")))
            .collect();
        let url = format!("{}/chat/completions", self.base_url);
        let reply = post(&self.agent, &url, &headers, &body)?;
        let choice = &reply["choices"][0];
        let usage = &reply["usage"];
        Ok(Reply {
            text: choice["message"]["content"]
                .as_str()
                .unwrap_or_default()
                .to_owned(),
            usage: usage["prompt_tokens"]
                .as_u64()
                .zip(usage["completion_tokens"].as_u64()),
            cut_off: choice["finish_reason"] == "length",
        })
    }
}

impl Provider for Program {
    fn ask(&self, system: &str, user: &str, max_tokens: u64) -> anyhow::Result<Reply> {
        let (program, args) = self.command.split_first().context("the command is empty")?;
        let mut child = Command::new(program)
            .args(args)
            .env(LIMIT_VARIABLE, max_tokens.to_string())
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::inherit())
            .spawn()
            .with_context(|| format!("starting {program}"))?;
        // Dropped after writing, so that the program sees the end of it.
        child
            .stdin
            .take()
            .context("the program has no input")?
            .write_all(format!("{system}\n\n{user}\n").as_bytes())
            .with_context(|| format!("writing to {program}"))?;
        let output = child
            .wait_with_output()
            .with_context(|| format!("running {program}"))?;
        if !output.status.success() {
            bail!("{program} failed ({})", output.status);
        }
        Ok(Reply {
            text: String::from_utf8(output.stdout)
                .with_context(|| format!("{program} did not write UTF-8"))?,
            usage: None,
            cut_off: false,
        })
    }
}
