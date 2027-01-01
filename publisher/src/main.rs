//! `conlang-publisher`: turns a family record into a LaTeX pamphlet.
//!
//! ```text
//! conlang-publisher --record family.json [--out build] [--pdf]
//!                   [--polish polish.toml [--estimate]]
//! ```
//!
//! Writes `pamphlet.tex`, a copy of the record and, under `fonts/`, a font
//! for each written language into the output folder.
//! With `--pdf` it also builds the PDF there, with Tectonic or LuaLaTeX.
//! With `--polish` a language model rewrites the prose first, as the settings
//! file says; `--estimate` only shows what that would cost.

use std::path::{Path, PathBuf};
use std::process::Command;

use anyhow::{Context, bail};
use conlang_engine::FamilyRecord;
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

fn available(program: &str) -> bool {
    Command::new(program).arg("--version").output().is_ok()
}

/// The most passes of LuaLaTeX. Three are enough for the books seen so far,
/// and a fourth finds that nothing moved.
const LUALATEX_PASSES: u32 = 5;

/// Builds `pamphlet.pdf` in `dir` with Tectonic if it is installed,
/// otherwise with LuaLaTeX.
fn build_pdf(dir: &Path) -> anyhow::Result<()> {
    if available("tectonic") {
        let status = Command::new("tectonic")
            .args(["-X", "compile", "--keep-logs", "pamphlet.tex"])
            .current_dir(dir)
            .status()
            .context("running tectonic")?;
        if !status.success() {
            bail!(
                "tectonic failed; see {}",
                dir.join("pamphlet.log").display()
            );
        }
        return Ok(());
    }
    if !available("lualatex") {
        bail!(
            "neither tectonic nor lualatex is on PATH; pamphlet.tex was written but not compiled"
        );
    }
    // The table of contents moves the pages that it lists, so the passes go
    // on until one leaves behind what it found.
    let mut noted = None;
    for pass in 1..=LUALATEX_PASSES {
        let status = Command::new("lualatex")
            .args(["-interaction=nonstopmode", "-halt-on-error", "pamphlet.tex"])
            .current_dir(dir)
            .status()
            .context("running lualatex")?;
        if !status.success() {
            bail!(
                "lualatex failed on pass {pass}; see {}",
                dir.join("pamphlet.log").display()
            );
        }
        let now = Some(
            ["aux", "toc"].map(|x| std::fs::read(dir.join("pamphlet").with_extension(x)).ok()),
        );
        if now == noted {
            return Ok(());
        }
        noted = now;
    }
    eprintln!("the page numbers had not settled after {LUALATEX_PASSES} passes of lualatex");
    Ok(())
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
    std::fs::create_dir_all(&args.out)
        .with_context(|| format!("creating {}", args.out.display()))?;
    let tex_path = args.out.join("pamphlet.tex");
    std::fs::write(&tex_path, tex).with_context(|| format!("writing {}", tex_path.display()))?;
    std::fs::write(args.out.join("family.json"), &text).context("copying the record")?;
    let fonts = conlang_publisher::font::fonts(&record)?;
    let folder = args.out.join("fonts");
    std::fs::create_dir_all(&folder).with_context(|| format!("creating {}", folder.display()))?;
    for f in &fonts {
        let path = folder.join(format!("{}.ttf", f.key));
        std::fs::write(&path, &f.bytes).with_context(|| format!("writing {}", path.display()))?;
    }
    eprintln!("wrote {} and {} fonts", tex_path.display(), fonts.len());
    if args.pdf {
        build_pdf(&args.out)?;
        eprintln!("wrote {}", args.out.join("pamphlet.pdf").display());
    }
    Ok(())
}
