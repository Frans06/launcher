//! `luncher-admin`: the admin CLI. It has no commands yet; it prints usage and exits with status 2.

use std::process::ExitCode;

fn main() -> ExitCode {
    eprintln!("usage: luncher-admin <command>\n\nNo commands are available yet.");
    ExitCode::from(2)
}
