//! `conlang-publisher`: turns a family record into a LaTeX pamphlet.
//!
//! ```text
//! conlang-publisher --record family.json [--out build] [--pdf]
//!                   [--polish polish.toml [--estimate]]
//! ```
//!
//! Writes `pamphlet.tex`, a copy of the record and, under `fonts/`, a font
//! for each written language into the output folder.
//! With `--pdf` it also builds the PDF there, with Tectonic or LuaLaTeX, and
//! says what its log tells of faults on the page.
//! With `--polish` a language model rewrites the prose first, as the settings
//! file says; `--estimate` only shows what that would cost.

use std::path::{Path, PathBuf};

use anyhow::{Context, bail};
use conlang_engine::FamilyRecord;
use conlang_publisher::pdf;
use conlang_publisher::polish::config::{Config, Kind};
use conlang_publisher::polish::{self, Job};

struct Args {
    record: PathBuf,
    out: PathBuf,
    pdf: bool,
    polish: Option<PathBuf>,
    estimate: bool,
}

fn parse_args() -> anyhow::Result<Args> {
    let mut record = None;
    let mut out = PathBuf::from("build");
    let mut pdf = false;
    let mut polish = None;
    let mut estimate = false;
    let mut args = std::env::args().skip(1);
    while let Some(a) = args.next() {
        match a.as_str() {
            "--record" => {
                record = Some(PathBuf::from(args.next().context("--record needs a file")?))
            }
            "--out" => out = PathBuf::from(args.next().context("--out needs a folder")?),
            "--pdf" => pdf = true,
            "--polish" => {
                polish = Some(PathBuf::from(
                    args.next().context("--polish needs a settings file")?,
                ))
            }
            "--estimate" => estimate = true,
            "-h" | "--help" => {
                println!(
                    "usage: conlang-publisher --record FILE [--out DIR] [--pdf] \
                     [--polish SETTINGS [--estimate]]"
                );
                std::process::exit(0);
            }
            other => bail!("unknown argument {other:?}; try --help"),
        }
    }
    if estimate && polish.is_none() {
        bail!("--estimate goes with --polish");
    }
    Ok(Args {
        record: record.context("--record FILE is required")?,
        out,
        pdf,
        polish,
        estimate,
    })
}

/// Has a language model polish the prose, saying first what it should cost
/// and afterwards what it did. `None` if only the estimate was wanted.
fn polished(
    tex: &str,
    record: &FamilyRecord,
    settings: &Path,
    estimate_only: bool,
) -> anyhow::Result<Option<String>> {
    let config = Config::load(settings)?;
    let job = Job::new(tex, &polish::names(record), &config);
    let e = job.estimate();
    eprintln!(
        "polish: {} paragraphs, {} to send to {} in {} requests, about ${:.2} (cap ${:.2}{})",
        e.paragraphs,
        e.to_send,
        config.model,
        e.requests,
        e.dollars,
        config.cap_usd,
        if config.provider == Kind::Command {
            ", approximate: a command does not say what it used"
        } else {
            ""
        }
    );
    if estimate_only {
        return Ok(None);
    }
    let (tex, report) = job.run(&*config.provider()?)?;
    if let Some(why) = &report.not_cached {
        eprintln!("polish: the replies are in the book, but not kept for another run: {why}");
    }
    if let Some(why) = &report.stopped {
        eprintln!("polish: stopped early: {why}");
    }
    for (paragraph, why) in &report.refused {
        let start: String = paragraph.chars().take(60).collect();
        eprintln!("polish: kept the template's words, because {why}: {start}…");
    }
    eprintln!(
        "polish: {} paragraphs polished, {} unchanged, {} refused, {} not answered; \
         {} requests, about ${:.2}",
        report.polished,
        report.unchanged,
        report.refused.len(),
        report.unanswered,
        report.requests,
        report.dollars
    );
    Ok(Some(tex))
}

fn main() -> anyhow::Result<()> {
    let args = parse_args()?;
    let text = std::fs::read_to_string(&args.record)
        .with_context(|| format!("reading {}", args.record.display()))?;
    let record = conlang_publisher::read_record(&text)
        .with_context(|| format!("reading the record {}", args.record.display()))?;
    let tex = conlang_publisher::pamphlet_tex(&record).context("rendering the templates")?;
    let tex = match &args.polish {
        None => tex,
        Some(settings) => match polished(&tex, &record, settings, args.estimate)? {
            Some(tex) => tex,
            None => return Ok(()),
        },
    };
    let fonts = conlang_publisher::write(&record, &tex, &args.out)?;
    std::fs::write(args.out.join("family.json"), &text).context("copying the record")?;
    eprintln!(
        "wrote {} and {fonts} fonts",
        args.out.join("pamphlet.tex").display()
    );
    if args.pdf {
        for fault in pdf::build(&args.out)? {
            eprintln!("on the page: {fault}");
        }
        eprintln!("wrote {}", args.out.join("pamphlet.pdf").display());
    }
    Ok(())
}
