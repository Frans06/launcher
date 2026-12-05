//! `luncher-admin`: creates, removes and resets Team member accounts in D1 through
//! `wrangler d1 execute`. Run it from a checkout of this repository after `npm ci`; remote
//! commands use the Cloudflare login of whoever runs it.

use std::path::{Path, PathBuf};
use std::process::ExitCode;
use std::time::{SystemTime, UNIX_EPOCH};

use luncher_admin::{Database, Entropy, Row, Target, USAGE, execute, parse};

/// The server crate, whose `wrangler.toml` binds the `DB` database.
const SERVER_DIR: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../server");
/// The repository's pinned Wrangler, installed by `npm ci`.
const WRANGLER: &str = concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/../../node_modules/.bin/wrangler"
);

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    if matches!(args.first().map(String::as_str), Some("-h" | "--help")) {
        println!("{USAGE}");
        return ExitCode::SUCCESS;
    }
    let invocation = match parse(&args) {
        Ok(invocation) => invocation,
        Err(error) => {
            eprintln!("{error}");
            return ExitCode::from(2);
        }
    };
    let db = match Wrangler::new(invocation.target) {
        Ok(db) => db,
        Err(error) => {
            eprintln!("luncher-admin: {error}");
            return ExitCode::FAILURE;
        }
    };
    let now_ms = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .expect("the clock is after 1970")
        .as_millis();
    let now_ms = i64::try_from(now_ms).expect("current time fits in i64 millis");
    match execute(&invocation.command, &db, &OsEntropy, now_ms) {
        Ok(output) => {
            print!("{output}");
            ExitCode::SUCCESS
        }
        Err(error) => {
            eprintln!("luncher-admin: {error}");
            ExitCode::FAILURE
        }
    }
}

/// Runs SQL with `wrangler d1 execute DB`.
struct Wrangler {
    target_args: Vec<String>,
}

impl Wrangler {
    fn new(target: Target) -> Result<Self, String> {
        let target_args = match target {
            Target::Remote => vec!["--remote".to_owned()],
            Target::Local { persist_to: None } => vec!["--local".to_owned()],
            Target::Local {
                persist_to: Some(dir),
            } => {
                // Wrangler runs in the server directory, so a relative path is made absolute.
                let dir = std::path::absolute(&dir)
                    .map_err(|error| format!("cannot resolve {}: {error}", dir.display()))?;
                vec![
                    "--local".to_owned(),
                    "--persist-to".to_owned(),
                    dir.display().to_string(),
                ]
            }
        };
        if !Path::new(WRANGLER).exists() {
            return Err(format!(
                "{WRANGLER} is missing; run `npm ci` in the repository root"
            ));
        }
        Ok(Self { target_args })
    }
}

impl Database for Wrangler {
    fn query(&self, sql: &str) -> Result<Vec<Row>, String> {
        let output = std::process::Command::new(PathBuf::from(WRANGLER))
            .current_dir(SERVER_DIR)
            .args(["d1", "execute", "DB", "--json", "--yes", "--command", sql])
            .args(&self.target_args)
            .env("WRANGLER_SEND_METRICS", "false")
            .output()
            .map_err(|error| format!("cannot run wrangler: {error}"))?;
        let stdout = String::from_utf8_lossy(&output.stdout);
        if !output.status.success() {
            let stderr = String::from_utf8_lossy(&output.stderr);
            return Err(format!(
                "wrangler failed ({}):\n{stdout}{stderr}",
                output.status
            ));
        }
        parse_results(&stdout)
    }
}

/// The rows of the single statement in `wrangler d1 execute --json` output:
/// `[{"results": [...], "success": true, ...}]`.
fn parse_results(stdout: &str) -> Result<Vec<Row>, String> {
    #[derive(serde::Deserialize)]
    struct Statement {
        results: Vec<Row>,
    }
    let statements: Vec<Statement> = serde_json::from_str(stdout)
        .map_err(|error| format!("unexpected wrangler output ({error}):\n{stdout}"))?;
    match <[Statement; 1]>::try_from(statements) {
        Ok([statement]) => Ok(statement.results),
        Err(statements) => Err(format!(
            "expected one statement result from wrangler, got {}",
            statements.len()
        )),
    }
}

/// The operating system's random number generator.
struct OsEntropy;

impl Entropy for OsEntropy {
    fn fill(&self, bytes: &mut [u8]) {
        getrandom::fill(bytes).expect("the OS random number generator is available");
    }
}
