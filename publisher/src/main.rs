//! `conlang-publisher`: turns a family record into a LaTeX pamphlet.
//!
//! ```text
//! conlang-publisher --record family.json [--out build] [--pdf]
//! ```
//!
//! Writes `pamphlet.tex`, a copy of the record and, under `fonts/`, a font
//! for each written language into the output folder.
//! With `--pdf` it also builds the PDF there, with Tectonic or LuaLaTeX.

use std::path::{Path, PathBuf};
use std::process::Command;

use anyhow::{Context, bail};
use conlang_engine::FamilyRecord;

struct Args {
    record: PathBuf,
    out: PathBuf,
    pdf: bool,
}

fn parse_args() -> anyhow::Result<Args> {
    let mut record = None;
    let mut out = PathBuf::from("build");
    let mut pdf = false;
    let mut args = std::env::args().skip(1);
    while let Some(a) = args.next() {
        match a.as_str() {
            "--record" => {
                record = Some(PathBuf::from(args.next().context("--record needs a file")?))
            }
            "--out" => out = PathBuf::from(args.next().context("--out needs a folder")?),
            "--pdf" => pdf = true,
            "-h" | "--help" => {
                println!("usage: conlang-publisher --record FILE [--out DIR] [--pdf]");
                std::process::exit(0);
            }
            other => bail!("unknown argument {other:?}; try --help"),
        }
    }
    Ok(Args {
        record: record.context("--record FILE is required")?,
        out,
        pdf,
    })
}

fn available(program: &str) -> bool {
    Command::new(program).arg("--version").output().is_ok()
}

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
    // Twice, so the table of contents and cross-references settle.
    for pass in 1..=2 {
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
    }
    Ok(())
}

fn main() -> anyhow::Result<()> {
    let args = parse_args()?;
    let text = std::fs::read_to_string(&args.record)
        .with_context(|| format!("reading {}", args.record.display()))?;
    let record: FamilyRecord = serde_json::from_str(&text)
        .with_context(|| format!("parsing {}", args.record.display()))?;
    if record.schema_version != conlang_engine::RECORD_SCHEMA_VERSION {
        bail!(
            "record schema version {} does not match this publisher's {}",
            record.schema_version,
            conlang_engine::RECORD_SCHEMA_VERSION
        );
    }
    let tex = conlang_publisher::pamphlet_tex(&record).context("rendering the templates")?;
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
