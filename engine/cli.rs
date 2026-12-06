mod migration;

use std::env;
use std::fs;
use std::io::{self, Read};
use std::process::ExitCode;

const HELP: &str = "Usage: release-arcana [FILE|-] [--ci pass|fail|unknown] [--fail-on-risk]

Read a SQL file or unified Git diff. Omit FILE (or use -) to read stdin.
By default the CLI reports findings without failing the build.
With --fail-on-risk, exit 1 for a migration finding or failed CI.
Invalid arguments or unreadable input exit 2.";

fn run() -> Result<ExitCode, String> {
    let mut args = env::args().skip(1);
    let mut input = None;
    let mut ci = "unknown".to_owned();
    let mut fail_on_risk = false;
    while let Some(arg) = args.next() {
        match arg.as_str() {
            "-h" | "--help" => {
                println!("{HELP}");
                return Ok(ExitCode::SUCCESS);
            }
            "--ci" => {
                ci = args.next().ok_or("Missing value for --ci")?;
                if !matches!(ci.as_str(), "pass" | "fail" | "unknown") {
                    return Err(format!("Invalid CI status: {ci}"));
                }
            }
            "--fail-on-risk" => fail_on_risk = true,
            _ if input.is_none() && (arg == "-" || !arg.starts_with('-')) => input = Some(arg),
            _ => return Err(format!("Unexpected argument: {arg}")),
        }
    }

    let sql = match input.as_deref() {
        None | Some("-") => {
            let mut sql = String::new();
            io::stdin()
                .read_to_string(&mut sql)
                .map_err(|e| format!("Could not read stdin: {e}"))?;
            sql
        }
        Some(path) => {
            fs::read_to_string(path).map_err(|e| format!("Could not read {path}: {e}"))?
        }
    };
    let findings = migration::scan(&sql);
    println!("# Release Arcana\n");
    println!("## The Build");
    println!(
        "{}",
        match ci.as_str() {
            "pass" => "CI passed. Confirm the build matches the release commit.",
            "fail" => "CI failed. Resolve the failing checks before deploying.",
            _ => "CI status unknown. Check the pipeline before deploying.",
        }
    );
    println!("\n## {}", migration::render_card(&findings, usize::MAX));
    println!("\n## Wheel of Rollback");
    println!("Verify that the previous app version can run against the new schema. Rehearse rollback or write a recovery plan.");
    Ok(if fail_on_risk && (!findings.is_empty() || ci == "fail") {
        ExitCode::from(1)
    } else {
        ExitCode::SUCCESS
    })
}

fn main() -> ExitCode {
    match run() {
        Ok(status) => status,
        Err(error) => {
            eprintln!("release-arcana: {error}\n{HELP}");
            ExitCode::from(2)
        }
    }
}
