//! `conlang-engine`: generate a family record.
//!
//! ```text
//! conlang-engine generate --seed 42 [--data data] [--out record.json]
//! conlang-engine schema [--out schema/family-record.schema.json]
//! ```

use std::path::PathBuf;
use std::process::ExitCode;

use conlang_engine::{Catalogue, FamilyRecord, Seed, data::repo_data_dir, generate};

const USAGE: &str = "usage:
  conlang-engine generate --seed N [--data DIR] [--out FILE]
  conlang-engine schema [--out FILE]";

struct Args {
    command: String,
    seed: Option<u64>,
    data: PathBuf,
    out: Option<PathBuf>,
}

fn parse_args() -> Result<Args, String> {
    let mut it = std::env::args().skip(1);
    let command = it.next().ok_or("missing command")?;
    let mut args = Args {
        command,
        seed: None,
        data: repo_data_dir(),
        out: None,
    };
    while let Some(flag) = it.next() {
        let value = it.next().ok_or_else(|| format!("{flag} needs a value"))?;
        match flag.as_str() {
            "--seed" => args.seed = Some(value.parse().map_err(|_| format!("bad seed {value:?}"))?),
            "--data" => args.data = PathBuf::from(value),
            "--out" => args.out = Some(PathBuf::from(value)),
            _ => return Err(format!("unknown flag {flag}")),
        }
    }
    Ok(args)
}

fn write(out: Option<&PathBuf>, text: &str) -> Result<(), String> {
    match out {
        Some(path) => {
            if let Some(dir) = path.parent().filter(|d| !d.as_os_str().is_empty()) {
                std::fs::create_dir_all(dir)
                    .map_err(|e| format!("cannot create {}: {e}", dir.display()))?;
            }
            std::fs::write(path, text).map_err(|e| format!("cannot write {}: {e}", path.display()))
        }
        None => {
            print!("{text}");
            Ok(())
        }
    }
}

fn run() -> Result<(), String> {
    let args = parse_args()?;
    match args.command.as_str() {
        "generate" => {
            let seed = args.seed.ok_or("generate needs --seed")?;
            let cat = Catalogue::load(&args.data).map_err(|e| e.to_string())?;
            let record = generate(Seed(seed), &cat);
            let json = record.to_json().map_err(|e| e.to_string())?;
            write(args.out.as_ref(), &json)
        }
        "schema" => {
            let json = FamilyRecord::schema_json().map_err(|e| e.to_string())?;
            write(args.out.as_ref(), &json)
        }
        other => Err(format!("unknown command {other:?}")),
    }
}

fn main() -> ExitCode {
    match run() {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("conlang-engine: {e}\n{USAGE}");
            ExitCode::FAILURE
        }
    }
}
