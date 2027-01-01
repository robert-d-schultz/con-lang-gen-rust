//! Builds the PDF with Tectonic or LuaLaTeX, and reads in the log what went
//! wrong on the page.

use std::fmt;
use std::path::Path;
use std::process::{Command, Stdio};

use anyhow::{Context, bail};

/// The most passes of LuaLaTeX. Three are enough for the books seen so far,
/// and a fourth finds that nothing moved.
const LUALATEX_PASSES: u32 = 5;

/// How far a line may run into the margin, in hundredths of a point: two
/// points are less than a millimetre, and nobody sees them.
const SEEN: u32 = 200;

/// Something in a log that a reader of the book would see.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Fault {
    /// What TeX said.
    pub said: String,
    /// The lines of the source that it names, if it does.
    pub lines: Option<(usize, usize)>,
}

impl fmt::Display for Fault {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.said)
    }
}

/// The faults in a log: characters that the font lacks, warnings of LaTeX
/// and its packages (undefined references among them), columns and pages that
/// are too long, and lines that are too wide. Each is given once.
pub fn faults(log: &str) -> Vec<Fault> {
    let mut found: Vec<Fault> = Vec::new();
    for said in log.lines().filter(|l| is_fault(l)) {
        let said = said.trim_end().to_owned();
        let lines = source_lines(&said);
        // A table that is too wide is so again in each part of it.
        let same = |f: &Fault| {
            let reason = |s: &str| s.split_once(" in alignment").map(|(r, _)| r.to_owned());
            let ends = f.lines.map(|(_, last)| last);
            f.said == said
                || ends.is_some()
                    && ends == lines.map(|(first, _)| first)
                    && reason(&said).is_some()
                    && reason(&f.said) == reason(&said)
        };
        match found.iter_mut().find(|f| same(f)) {
            Some(f) => f.lines = f.lines.zip(lines).map(|(a, b)| (a.0, b.1)),
            None => found.push(Fault { said, lines }),
        }
    }
    found
}

fn is_fault(line: &str) -> bool {
    if let Some(rest) = line.strip_prefix("Overfull \\hbox (") {
        return hundredths(rest).is_none_or(|n| n > SEEN);
    }
    let warning = line.starts_with("LaTeX ") || line.starts_with("Package ");
    line.starts_with("Overfull \\vbox")
        || line.starts_with("Missing character")
        || line.starts_with('!')
        || warning && line.contains(" Warning: ")
}

/// The hundredths of a point that a text begins with, as in "7.236pt too
/// wide". What is finer is cut off.
fn hundredths(text: &str) -> Option<u32> {
    let (points, _) = text.split_once("pt")?;
    let (whole, part) = points.split_once('.').unwrap_or((points, ""));
    let part: String = part.chars().chain("00".chars()).take(2).collect();
    let whole: u32 = whole.parse().ok()?;
    whole.checked_mul(100)?.checked_add(part.parse().ok()?)
}

/// The lines in "at lines 12--15" or "on input line 7".
fn source_lines(said: &str) -> Option<(usize, usize)> {
    let digits = |s: &str| -> Option<usize> {
        let end = s.find(|c: char| !c.is_ascii_digit()).unwrap_or(s.len());
        s[..end].parse().ok()
    };
    if let Some((_, at)) = said.split_once("at lines ") {
        let (_, last) = at.split_once("--")?;
        return Some((digits(at)?, digits(last)?));
    }
    let (_, at) = said.split_once("on input line ")?;
    digits(at).map(|n| (n, n))
}

/// Whether there is a program of this name.
pub fn available(program: &str) -> bool {
    Command::new(program)
        .arg("--version")
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status()
        .is_ok()
}

/// Builds `pamphlet.pdf` from the `pamphlet.tex` in a folder, and returns the
/// faults in the log that it leaves there.
pub fn build(dir: &Path) -> anyhow::Result<Vec<Fault>> {
    if available("tectonic") {
        tectonic(dir)?;
    } else if available("lualatex") {
        lualatex(dir)?;
    } else {
        bail!(
            "neither tectonic nor lualatex is on PATH; pamphlet.tex was written but not compiled"
        );
    }
    let path = dir.join("pamphlet.log");
    let log = std::fs::read(&path).with_context(|| format!("reading {}", path.display()))?;
    Ok(faults(&String::from_utf8_lossy(&log)))
}

fn tectonic(dir: &Path) -> anyhow::Result<()> {
    // It repeats every line of the log that it takes for a warning, several
    // hundred of them.
    let run = Command::new("tectonic")
        .args(["-X", "compile", "--keep-logs", "pamphlet.tex"])
        .current_dir(dir)
        .output()
        .context("running tectonic")?;
    if !run.status.success() {
        let said = String::from_utf8_lossy(&run.stderr);
        let errors: Vec<&str> = said.lines().filter(|l| l.starts_with("error")).collect();
        bail!(
            "tectonic failed; see {}\n{}",
            dir.join("pamphlet.log").display(),
            errors.join("\n")
        );
    }
    Ok(())
}

fn lualatex(dir: &Path) -> anyhow::Result<()> {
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_log_tells_what_a_reader_would_see() {
        let log = "\
Package: multicol 2019/12/09 v1.8y multicolumn formatting (FMi)
Package rerunfilecheck Info: File `pamphlet.out' has not changed.
Underfull \\vbox (badness 10000) has occurred while \\output is active []
Overfull \\hbox (1.99999pt too wide) in paragraph at lines 3--4
Overfull \\hbox (2.01355pt too wide) in paragraph at lines 18844--18845
Overfull \\hbox (2.01355pt too wide) in paragraph at lines 18844--18845
Overfull \\hbox (160.8pt too wide) in alignment at lines 5--9
Overfull \\hbox (160.8pt too wide) in alignment at lines 9--14
Overfull \\vbox (0.5pt too high) has occurred while \\output is active []
LaTeX Warning: Float too large for page by 140.89035pt on input line 3416.
LaTeX Warning: There were undefined references.
Missing character: There is no ʘ in font Charis SIL!
";
        let faults = faults(log);
        let lines: Vec<_> = faults.iter().map(|f| f.lines).collect();
        assert_eq!(faults.len(), 6, "{faults:#?}");
        for known in [(18844, 18845), (5, 14), (3416, 3416)] {
            assert!(lines.contains(&Some(known)), "{known:?}");
        }
    }

    #[test]
    fn widths_are_read_to_the_hundredth() {
        assert_eq!(hundredths("7.23662pt too wide"), Some(723));
        assert_eq!(hundredths("12pt too wide"), Some(1200));
        assert_eq!(hundredths("3.5pt too wide"), Some(350));
        assert_eq!(hundredths("wide"), None);
    }
}
