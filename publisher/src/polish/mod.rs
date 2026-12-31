//! The optional polish pass: a language model rewrites the templates' prose
//! for flow, and may not touch a fact. See docs/parts/polish.md.
//!
//! It works on the finished LaTeX, so the templates know nothing of it and a
//! pamphlet without it is the same as ever. [`prose`] finds the paragraphs
//! and checks the rewrites, [`provider`] talks to the models, and this
//! module batches, caches and keeps to the budget.
//!
//! This is the only part of the project whose result does not follow from
//! the seed, and the colophon says so.

pub mod config;
pub mod prose;
pub mod provider;

use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};

use anyhow::{Context, bail};
use conlang_engine::FamilyRecord;
use conlang_engine::rng::fnv1a64;
use serde::{Deserialize, Serialize};

use config::Config;
use prose::Paragraph;
use provider::{Provider, Reply};

/// Changing the instructions makes every cached reply out of date: raise
/// this with them.
const PROMPT_VERSION: u32 = 3;

const INSTRUCTIONS: &str = "\
You are the copy-editor of a printed reference grammar. Its prose was put together from sentence \
templates and reads choppily. Rewrite each paragraph so that it flows as if one linguist had written \
it: join short sentences, vary how they open, drop needless repetition. Keep the sober academic \
register and roughly the same length. If a paragraph already reads well, return it unchanged.

The paragraphs are about invented languages, so you can't correct them. Say exactly what the source \
says: add no fact, example, opinion, hedge or emphasis, and leave none out. Keep technical terms as \
they are.

Markers such as [1] stand for forms, names, numbers and cross-references, and are filled in after \
you; what each stands for is listed under its paragraph so that your grammar can fit it. These rules \
are checked by a program, and a paragraph that breaks one is thrown away:
- Every marker appears exactly once, in the same order as in the source.
- No numbers in digits or words, no names and no foreign words outside the markers. \"One\", \
\"first\", \"both\" and \"once\" count as numbers.
- As many negatives as the source has.
- The words that a claim turns on stay as they are, and no new one comes in: how often, how many and \
how certain; before and after; one of two opposites, such as vowel and consonant, living and extinct, \
precede and follow, more and less; and the terms of grammar.
- At least half of the source's other words are kept.
- Plain sentences only: no quotation marks, lists or markup.
- The paragraph ends with the same punctuation mark.

The paragraphs of one request stand near one another in the book, in this order. Rewrite each by \
itself, but don't let two of them open alike or lean on the same turn of phrase.

Each paragraph comes under a line `=== n`. Answer with the same line and then the rewritten \
paragraph, for each in turn, and nothing else.";

/// Paragraphs with fewer words of their own than this are left alone:
/// there is nothing in them to improve.
const MIN_WORDS: usize = 12;

/// How many paragraphs go in one request, so that the instructions are not
/// paid for with each.
const BATCH: usize = 10;

/// What the colophon says when no paragraph was polished. The template has
/// these words, and a test holds it to them.
const UNPOLISHED: &str = "the same seed and version always give the same pamphlet. The prose was \
produced from templates, without machine polishing.";

/// A polished paragraph on disk. The source is kept to tell a true match
/// from a collision of hashes, and to let people read the cache.
#[derive(Debug, Serialize, Deserialize)]
struct Cached {
    prompt_version: u32,
    model: String,
    effort: Option<String>,
    source: String,
    reply: String,
}

/// What a run would do, and what it should cost.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Estimate {
    pub paragraphs: usize,
    /// Different paragraphs that the cache lacks.
    pub to_send: usize,
    pub requests: usize,
    pub dollars: f64,
}

/// What a run did.
#[derive(Clone, Debug, Default)]
pub struct Report {
    pub paragraphs: usize,
    pub polished: usize,
    /// Paragraphs the model returned as they were.
    pub unchanged: usize,
    /// Paragraphs whose rewrite failed a check, with the reason.
    pub refused: Vec<(String, String)>,
    /// Paragraphs that were not sent, or got no answer.
    pub unanswered: usize,
    pub requests: usize,
    /// What the requests cost, by the prices in the settings.
    pub dollars: f64,
    /// Why polishing stopped early, if it did.
    pub stopped: Option<String>,
    /// Why replies could not be kept for the next run, if they could not.
    pub not_cached: Option<String>,
}

/// A pamphlet and the paragraphs of it that can be polished.
pub struct Job<'a> {
    tex: &'a str,
    config: &'a Config,
    paragraphs: Vec<Paragraph>,
    /// The replies known so far, by source.
    replies: BTreeMap<String, String>,
}

impl<'a> Job<'a> {
    /// Finds the prose of a pamphlet and looks it up in the cache.
    #[must_use]
    pub fn new(tex: &'a str, names: &BTreeSet<String>, config: &'a Config) -> Self {
        let paragraphs = prose::paragraphs(tex, names, MIN_WORDS);
        let mut replies = BTreeMap::new();
        for p in &paragraphs {
            let source = source(p);
            if let Some(reply) = cached(config, &source) {
                replies.insert(source, reply);
            }
        }
        Self {
            tex,
            config,
            paragraphs,
            replies,
        }
    }

    /// The sources still to send, each once, in the pamphlet's order.
    fn missing(&self) -> Vec<String> {
        let mut seen = BTreeSet::new();
        self.paragraphs
            .iter()
            .map(source)
            .filter(|s| !self.replies.contains_key(s) && seen.insert(s.clone()))
            .collect()
    }

    #[must_use]
    pub fn estimate(&self) -> Estimate {
        let missing = self.missing();
        let batches = missing.chunks(BATCH);
        Estimate {
            paragraphs: self.paragraphs.len(),
            to_send: missing.len(),
            requests: batches.len(),
            dollars: batches
                .map(|b| {
                    let out = expected_output(b);
                    dollars(self.config, tokens(INSTRUCTIONS) + tokens(&prompt(b)), out)
                })
                .sum(),
        }
    }

    /// Polishes what the budget allows and returns the new LaTeX. A
    /// provider that fails stops the polishing, not the pamphlet: whatever
    /// has no good rewrite keeps the templates' words.
    pub fn run(mut self, provider: &dyn Provider) -> anyhow::Result<(String, Report)> {
        let mut report = Report {
            paragraphs: self.paragraphs.len(),
            ..Report::default()
        };
        let missing = self.missing();
        let mut queue = missing.chunks(BATCH).peekable();
        while queue.peek().is_some() && report.stopped.is_none() {
            // As many requests as could all cost their worst and still fit.
            let mut wave = Vec::new();
            let mut worst = report.dollars;
            while wave.len() < self.config.parallel
                && let Some(batch) = queue.peek()
            {
                worst += worst_cost(self.config, batch);
                if worst > self.config.cap_usd {
                    break;
                }
                wave.extend(queue.next());
            }
            if wave.is_empty() {
                report.stopped = Some(format!(
                    "the next request could go over the cap of ${:.2}",
                    self.config.cap_usd
                ));
                break;
            }
            for (batch, answer) in ask_all(provider, &wave) {
                match answer {
                    Ok(reply) => self.take(batch, &reply, &mut report),
                    Err(e) => report.stopped = Some(format!("{e:#}")),
                }
            }
        }
        let tex = self.apply(&mut report)?;
        Ok((tex, report))
    }

    /// Notes a reply's cost and keeps its paragraphs, here and on disk. They
    /// are paid for, so a disk that fails costs the next run and not this one.
    fn take(&mut self, batch: &[String], reply: &Reply, report: &mut Report) {
        let (sent, received) = reply.usage.unwrap_or_else(|| {
            let sent = tokens(INSTRUCTIONS) + tokens(&prompt(batch));
            (sent, tokens(&reply.text))
        });
        report.requests += 1;
        report.dollars += dollars(self.config, sent, received);
        for (i, text) in split_reply(reply) {
            let Some(source) = i.checked_sub(1).and_then(|i| batch.get(i)) else {
                continue;
            };
            if let Err(e) = store(self.config, source, &text) {
                report.not_cached.get_or_insert_with(|| format!("{e:#}"));
            }
            self.replies.insert(source.clone(), text);
        }
    }

    /// Puts every rewrite that passes the checks into the LaTeX.
    fn apply(&self, report: &mut Report) -> anyhow::Result<String> {
        let mut out = String::with_capacity(self.tex.len());
        let mut at = 0;
        for p in &self.paragraphs {
            let Some(reply) = self.replies.get(&source(p)) else {
                report.unanswered += 1;
                continue;
            };
            if reply.split_whitespace().eq(p.text.split_whitespace()) {
                report.unchanged += 1;
                continue;
            }
            match prose::restore(p, reply) {
                Ok(polished) => {
                    out.push_str(&self.tex[at..p.range.start]);
                    out.push_str("% Machine-polished.\n");
                    out.push_str(&polished);
                    at = p.range.end;
                    report.polished += 1;
                }
                Err(why) => report.refused.push((p.text.clone(), why)),
            }
        }
        out.push_str(&self.tex[at..]);
        if report.polished == 0 {
            return Ok(out);
        }
        if !out.contains(UNPOLISHED) {
            bail!("the colophon has no place to say that the prose was polished");
        }
        let (n, model) = (report.polished, crate::tex::escape(&self.config.model));
        let paragraphs = if n == 1 {
            "one paragraph was".to_owned()
        } else {
            format!("{n} paragraphs were")
        };
        Ok(out.replace(
            UNPOLISHED,
            &format!(
                "the same seed and version always give the same facts. The prose was produced \
                 from templates; {paragraphs} then polished for style by a language model, \
                 \\texttt{{{model}}}, whose wording does not follow from the seed. The forms, \
                 numbers, names and cross-references in them were held fixed, and the tables, \
                 examples and figures were not sent to it."
            ),
        ))
    }
}

/// The proper names of a record: its family, languages, lands, states, other
/// families, people and scholars.
#[must_use]
pub fn names(record: &FamilyRecord) -> BTreeSet<String> {
    let mut full = BTreeSet::from([record.family_name.clone()]);
    let nodes = record.root.nodes();
    full.extend(nodes.iter().map(|n| n.language.name.clone()));
    full.extend(nodes.iter().map(|n| n.printed_name()));
    full.extend(
        record
            .world
            .regions
            .iter()
            .filter_map(|r| r.name().map(str::to_owned)),
    );
    let world = &record.world;
    full.extend(world.realms.iter().filter_map(|r| r.name.clone()));
    full.extend(
        world
            .states
            .iter()
            .filter_map(|s| s.name().map(str::to_owned)),
    );
    full.extend(record.outsiders.iter().map(|o| o.name.clone()));
    let people = nodes.iter().flat_map(|n| &n.language.personal_names);
    full.extend(people.map(|p| p.name.clone()));
    let scholars = record.scholarship.scholars.iter();
    full.extend(scholars.map(|s| s.surname.clone()));
    // Prose is read word by word, and so are names of more than one.
    full.iter()
        .flat_map(|name| name.split_whitespace())
        .filter(|word| !word.starts_with(char::is_lowercase))
        .map(str::to_owned)
        .collect()
}

/// A paragraph as the model sees it: its text, and what its markers stand
/// for. A long list of phonemes is cut short, since only its look matters.
fn source(p: &Paragraph) -> String {
    let mut out = p.text.clone();
    for (i, fact) in p.facts.iter().enumerate() {
        let mut shown: String = fact.chars().take(40).collect();
        if shown.len() < fact.len() {
            shown.push('…');
        }
        out.push_str(&format!("\n[{}] = {shown}", i + 1));
    }
    out
}

fn prompt(batch: &[String]) -> String {
    batch
        .iter()
        .enumerate()
        .map(|(i, source)| format!("=== {}\n{source}\n", i + 1))
        .collect()
}

/// The paragraphs of a reply with their numbers. The last one of a reply
/// that was cut off is dropped.
fn split_reply(reply: &Reply) -> Vec<(usize, String)> {
    let mut out: Vec<(usize, String)> = Vec::new();
    for line in reply.text.lines() {
        if let Some(n) = line.trim().strip_prefix("===") {
            // An unreadable number is one no paragraph has.
            out.push((n.trim().parse().unwrap_or(0), String::new()));
        } else if let Some((_, text)) = out.last_mut() {
            text.push_str(line.trim());
            text.push(' ');
        }
    }
    if reply.cut_off {
        out.pop();
    }
    out.retain_mut(|(_, text)| {
        text.truncate(text.trim_end().len());
        !text.is_empty()
    });
    out
}

/// Sends a wave of requests at once and waits for all of them.
fn ask_all<'b>(
    provider: &dyn Provider,
    wave: &[&'b [String]],
) -> Vec<(&'b [String], anyhow::Result<Reply>)> {
    std::thread::scope(|scope| {
        let handles: Vec<_> = wave
            .iter()
            .map(|&batch| {
                let ask = move || provider.ask(INSTRUCTIONS, &prompt(batch), max_output(batch));
                (batch, scope.spawn(ask))
            })
            .collect();
        handles
            .into_iter()
            .map(|(batch, h)| (batch, h.join().expect("asking does not panic")))
            .collect()
    })
}

/// A rough count of tokens: about four letters of English to one, but one
/// for every other character, IPA being rare in what models read.
fn tokens(text: &str) -> u64 {
    let ascii = text.bytes().filter(u8::is_ascii).count();
    let other = text.chars().count() - ascii;
    (ascii / 4 + other + 1) as u64
}

/// The reply is about as long as the paragraphs, without their legends.
fn reply_tokens(batch: &[String]) -> u64 {
    batch
        .iter()
        .map(|s| tokens(s.lines().next().unwrap_or_default()) + 5)
        .sum()
}

/// With as much again for a model that thinks first.
fn expected_output(batch: &[String]) -> u64 {
    reply_tokens(batch) * 2
}

/// The limit set on a reply: ample, but a limit, so that the worst a
/// request can cost is known before it is sent.
fn max_output(batch: &[String]) -> u64 {
    reply_tokens(batch) * 3 + 3000
}

fn dollars(config: &Config, sent: u64, received: u64) -> f64 {
    (sent as f64 * config.input_price + received as f64 * config.output_price) / 1e6
}

fn worst_cost(config: &Config, batch: &[String]) -> f64 {
    // Twice the rough count is above what any tokenizer makes of it.
    let sent = 2 * (tokens(INSTRUCTIONS) + tokens(&prompt(batch)));
    dollars(config, sent, max_output(batch))
}

fn cache_file(config: &Config, source: &str) -> PathBuf {
    let effort = config.effort.as_deref().unwrap_or_default();
    let key = format!("{PROMPT_VERSION}\n{}\n{effort}\n{source}", config.model);
    config
        .cache
        .join(format!("{:016x}.json", fnv1a64(key.as_bytes())))
}

/// The cached reply for a paragraph, if there is one from this model, with
/// these instructions. A file that can't be read is as good as none.
fn cached(config: &Config, source: &str) -> Option<String> {
    let text = std::fs::read_to_string(cache_file(config, source)).ok()?;
    let c: Cached = serde_json::from_str(&text).ok()?;
    (c.prompt_version == PROMPT_VERSION
        && c.model == config.model
        && c.effort == config.effort
        && c.source == source)
        .then_some(c.reply)
}

fn store(config: &Config, source: &str, reply: &str) -> anyhow::Result<()> {
    let folder: &Path = &config.cache;
    std::fs::create_dir_all(folder).with_context(|| format!("creating {}", folder.display()))?;
    let cached = Cached {
        prompt_version: PROMPT_VERSION,
        model: config.model.clone(),
        effort: config.effort.clone(),
        source: source.to_owned(),
        reply: reply.to_owned(),
    };
    let path = cache_file(config, source);
    let text = serde_json::to_string_pretty(&cached).context("writing the cache")?;
    std::fs::write(&path, text).with_context(|| format!("writing {}", path.display()))
}
