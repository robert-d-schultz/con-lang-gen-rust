//! The user's settings for the polish pass: which model, whose key, and how
//! much it may spend.

use std::path::{Path, PathBuf};

use anyhow::{Context, bail};
use serde::Deserialize;

use super::provider::{Anthropic, OpenAi, Program, Provider, agent};

/// Which adapter carries the requests.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Kind {
    Anthropic,
    /// OpenAI, or a server with the same interface.
    OpenAi,
    /// A program of the user's.
    Command,
}

/// The settings file. `polish.example.toml` explains each one. It may hold
/// a key, so it has no `Debug`.
#[derive(Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Config {
    pub provider: Kind,
    pub model: String,
    #[serde(default)]
    api_key: Option<String>,
    #[serde(default)]
    api_key_env: Option<String>,
    #[serde(default)]
    base_url: Option<String>,
    #[serde(default)]
    pub effort: Option<String>,
    #[serde(default)]
    command: Vec<String>,
    /// The most one run may spend, in dollars.
    pub cap_usd: f64,
    /// Dollars per million tokens sent, and received.
    pub input_price: f64,
    pub output_price: f64,
    /// The folder of polished paragraphs, relative to the settings file.
    #[serde(default = "default_cache")]
    pub cache: PathBuf,
    /// How many requests to send at once.
    #[serde(default = "default_parallel")]
    pub parallel: usize,
}

fn default_cache() -> PathBuf {
    PathBuf::from("polish-cache")
}

fn default_parallel() -> usize {
    4
}

/// What is wrong with the settings, and on which line. The error's own text
/// would show the line, and with it a key.
fn told(text: &str, e: &toml::de::Error) -> anyhow::Error {
    let line = e
        .span()
        .and_then(|s| text.get(..s.start))
        .map(|before| before.matches('\n').count() + 1);
    // Of what it says, a quoted part may come from the file as well. One that
    // looks like the name of a setting, perhaps misspelt, is no key.
    let mut message = String::new();
    for (i, part) in e.message().split('`').enumerate() {
        let name = part.len() <= 12 && part.chars().all(|c| c.is_ascii_lowercase() || c == '_');
        message.push_str(if i % 2 == 0 || name { part } else { "…" });
    }
    let message = match message.split_once('"') {
        Some((before, _)) => format!("{before}…"),
        None => message,
    };
    match line {
        Some(line) => anyhow::anyhow!("line {line}: {message}"),
        None => anyhow::anyhow!(message),
    }
}

impl Config {
    pub fn load(path: &Path) -> anyhow::Result<Self> {
        let text =
            std::fs::read_to_string(path).with_context(|| format!("reading {}", path.display()))?;
        let mut config =
            Self::parse(&text).with_context(|| format!("in the settings {}", path.display()))?;
        if let Some(folder) = path.parent() {
            config.cache = folder.join(&config.cache);
        }
        Ok(config)
    }

    /// Reads settings and checks the numbers.
    pub fn parse(text: &str) -> anyhow::Result<Self> {
        let config: Self = toml::from_str(text).map_err(|e| told(text, &e))?;
        for (name, n) in [
            ("cap_usd", config.cap_usd),
            ("input_price", config.input_price),
            ("output_price", config.output_price),
        ] {
            if !(n.is_finite() && n >= 0.0) {
                bail!("{name} must be a number of dollars, not {n}");
            }
        }
        if config.parallel == 0 {
            bail!("parallel must be at least 1");
        }
        if config.provider == Kind::Command && config.command.is_empty() {
            bail!("the command provider needs a command");
        }
        Ok(config)
    }

    /// The key in the settings, or in the environment variable they name.
    fn key(&self) -> anyhow::Result<Option<String>> {
        match (&self.api_key, &self.api_key_env) {
            (Some(key), _) => Ok(Some(key.clone())),
            // The name is not repeated: it may be the key, in the wrong place.
            (None, Some(name)) => match std::env::var(name) {
                Ok(key) => Ok(Some(key)),
                Err(_) => bail!(
                    "api_key_env must be the name of an environment variable that holds the \
                     key, and there is none of the name given"
                ),
            },
            (None, None) => Ok(None),
        }
    }

    pub fn provider(&self) -> anyhow::Result<Box<dyn Provider>> {
        let base = |default: &str| {
            let url = self.base_url.as_deref().unwrap_or(default);
            url.trim_end_matches('/').to_owned()
        };
        Ok(match self.provider {
            Kind::Anthropic => Box::new(Anthropic {
                agent: agent(),
                base_url: base("https://api.anthropic.com"),
                key: self
                    .key()?
                    .context("the anthropic provider needs api_key or api_key_env")?,
                model: self.model.clone(),
                effort: self.effort.clone(),
            }),
            Kind::OpenAi => Box::new(OpenAi {
                agent: agent(),
                base_url: base("https://api.openai.com/v1"),
                key: self.key()?,
                model: self.model.clone(),
                effort: self.effort.clone(),
            }),
            Kind::Command => Box::new(Program {
                command: self.command.clone(),
            }),
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_example_parses() {
        let config = Config::parse(include_str!("../../../polish.example.toml")).expect("parses");
        assert_eq!(config.provider, Kind::Anthropic);
        assert!(config.cap_usd > 0.0);
    }

    /// A mistake is told by its line, and never by its text.
    #[test]
    fn the_key_is_never_shown() {
        for text in [
            "model = \"m\"\napi_key = \"sk-hidden",
            "model = \"m\"\napi_key = sk-hidden",
            "model = \"m\"\nsk-hidden = 1\n",
            "model = \"m\"\nprovider = \"sk-hidden\"\n",
            "model = \"m\"\ncap_usd = \"sk-hidden\"\n",
            "provider = \"openai\"\nmodel = \"m\"\napi_key_env = \"sk-hidden\"\ncap_usd = 1\n\
             input_price = 1\noutput_price = 1\n",
        ] {
            let e = match Config::parse(text) {
                Err(e) => e,
                Ok(config) => config.provider().err().expect(text),
            };
            let e = format!("{e:#} {e:?}");
            assert!(!e.contains("hidden"), "{e}");
            assert!(e.contains("line 2") || e.contains("api_key_env"), "{e}");
        }
    }

    #[test]
    fn bad_settings_are_refused() {
        let base = "provider = \"command\"\nmodel = \"m\"\ninput_price = 1\noutput_price = 1\n";
        for (extra, why) in [
            ("cap_usd = 1", "needs a command"),
            ("cap_usd = -1\ncommand = [\"x\"]", "cap_usd"),
            ("cap_usd = nan\ncommand = [\"x\"]", "cap_usd"),
            ("cap_usd = 1\ncommand = [\"x\"]\nparallel = 0", "parallel"),
            ("cap_usd = 1\ncommand = [\"x\"]\ncapp = 0", "capp"),
        ] {
            let e = Config::parse(&format!("{base}{extra}")).err().expect(extra);
            assert!(format!("{e:#}").contains(why), "{extra}: {e:#}");
        }
    }
}
