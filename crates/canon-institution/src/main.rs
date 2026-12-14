// SPDX-License-Identifier: AGPL-3.0-or-later
//! An opt-in admission round; source history and canon-core remain unchanged.
use std::{env, fs, process};

const USAGE: &str = "usage: canon-institution --basis <acts.jsonl>|--arrangements <manifest.json> --log <acts.jsonl> --at <unix-seconds>";

fn run() -> Result<(), String> {
    let args: Vec<_> = env::args().skip(1).collect();
    let args: Vec<_> = args.iter().map(String::as_str).collect();
    let [mode @ ("--basis" | "--arrangements"), basis, "--log", source, "--at", at] = args[..]
    else {
        return Err(USAGE.into());
    };
    let basis = fs::read_to_string(basis).map_err(|e| e.to_string())?;
    let source = fs::read_to_string(source).map_err(|e| e.to_string())?;
    let at = at.parse().map_err(|_| "--at needs Unix seconds")?;
    let projected = if mode == "--basis" {
        canon_institution::project(&basis, &source, at)?
    } else {
        canon_institution::interpret(
            &canon_core::Log::parse(&source).map_err(|e| e.to_string())?,
            &serde_json::from_str(&basis).map_err(|e| e.to_string())?,
            at,
        )?
        .to_json()
    };
    println!(
        "{}",
        serde_json::to_string_pretty(&projected).map_err(|e| e.to_string())?
    );
    Ok(())
}

fn main() {
    if let Err(e) = run() {
        eprintln!("canon-institution: could not judge: {e}");
        process::exit(2);
    }
}
