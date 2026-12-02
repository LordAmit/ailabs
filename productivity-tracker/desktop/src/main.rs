//! Productivity Tracker for the desktop.
//!
//!   productivity-tracker                 open the window
//!   productivity-tracker --mcp           run the MCP server on standard input and output
//!   productivity-tracker --data FILE     use FILE instead of the default data file (either mode)
//!   productivity-tracker --export FILE   write a backup in the web app's format and exit
//!   productivity-tracker --import FILE [--replace]
//!                                        merge (or replace with) a web app backup and exit
//!   productivity-tracker --where         print the data file's path and exit
//!   productivity-tracker --screenshot FILE.png [--view NAME]
//!                                        save a picture of the window and exit

mod backup;
mod gui;
mod mcp;
mod model;
mod paths;
mod prefs;
mod report;
mod store;
#[cfg(test)]
mod store_parity_tests;
mod taskline;
mod timeutil;

use std::path::PathBuf;
use std::process::ExitCode;

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let value = |flag: &str| args.iter().position(|a| a == flag).and_then(|i| args.get(i + 1)).map(PathBuf::from);
    let has = |flag: &str| args.iter().any(|a| a == flag);

    if has("--help") || has("-h") {
        println!("{}", include_str!("main.rs").lines().take(11).map(|l| l.trim_start_matches("//!").trim_start_matches(' ')).collect::<Vec<_>>().join("\n").trim());
        return ExitCode::SUCCESS;
    }
    let data = paths::data_file(value("--data"));

    if has("--where") {
        println!("{}", data.display());
        return ExitCode::SUCCESS;
    }
    if has("--mcp") {
        return match mcp::serve(data) {
            Ok(()) => ExitCode::SUCCESS,
            Err(e) => {
                eprintln!("productivity-tracker: {e}");
                ExitCode::FAILURE
            }
        };
    }
    if let Some(file) = value("--export") {
        let mut s = store::Store::open(data);
        return match s.export() {
            Ok(b) => match std::fs::write(&file, store::backup_text(&b)) {
                Ok(()) => {
                    println!("Wrote {}", file.display());
                    ExitCode::SUCCESS
                }
                Err(e) => fail(&format!("could not write {}: {e}", file.display())),
            },
            Err(e) => fail(&e.message),
        };
    }
    if let Some(file) = value("--import") {
        let text = match std::fs::read_to_string(&file) {
            Ok(t) => t,
            Err(e) => return fail(&format!("could not read {}: {e}", file.display())),
        };
        let Ok(backup) = serde_json::from_str(&text) else { return fail("Not a JSON file.") };
        let mut s = store::Store::open(data);
        let merge = !has("--replace");
        return match s.import(&backup, merge) {
            Ok(()) => {
                let d = s.data();
                println!(
                    "{} {}: {} projects, {} tasks, {} records now.",
                    if merge { "Merged" } else { "Replaced with" },
                    file.display(),
                    d.projects.len(),
                    d.tasks.len(),
                    d.records.len()
                );
                ExitCode::SUCCESS
            }
            Err(e) => fail(&e.message),
        };
    }
    let shot = value("--screenshot").map(|path| gui::shot::Shot { path, view: value("--view").map(|v| v.display().to_string()).unwrap_or_default() });
    match gui::run(data, shot) {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => fail(&e.to_string()),
    }
}

fn fail(msg: &str) -> ExitCode {
    eprintln!("productivity-tracker: {msg}");
    ExitCode::FAILURE
}
