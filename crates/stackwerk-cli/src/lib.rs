//! Implementation of the `stackwerk` command-line tool.
//!
//! [`run`] takes the arguments and the output streams, so every command can
//! be tested without starting a process.

use std::ffi::OsString;
use std::io::{self, Write};

use clap::{Parser, Subcommand};
use serde_json::json;
use stackwerk_core::EngineInfo;

/// Exit code for a failed command (for example, output could not be written).
pub const EXIT_FAILURE: u8 = 1;

/// Exit code for invalid usage (unknown command or option).
pub const EXIT_USAGE: u8 = 2;

#[derive(Parser)]
#[command(
    name = "stackwerk",
    version,
    about = "StackWerk: free, open-source focus stacking for macro photography.",
    long_about = None,
)]
struct Cli {
    #[command(subcommand)]
    command: Command,
}

#[derive(Subcommand)]
enum Command {
    /// Show information about the engine and this machine.
    Info {
        /// Print machine-readable JSON instead of text.
        #[arg(long)]
        json: bool,
    },
}

/// Runs the tool with `args` (the first item is the program name) and returns
/// the process exit code.
pub fn run(args: &[OsString], out: &mut dyn Write, err: &mut dyn Write) -> u8 {
    match Cli::try_parse_from(args) {
        Ok(cli) => match execute(&cli, out) {
            Ok(()) => 0,
            Err(error) => {
                let _ = writeln!(err, "stackwerk: {error}");
                EXIT_FAILURE
            }
        },
        Err(error) => {
            // Help and version go to standard output, usage errors to
            // standard error, with the exit code clap chooses (0 or 2).
            let rendered = error.render().to_string();
            let _ = if error.use_stderr() {
                err.write_all(rendered.as_bytes())
            } else {
                out.write_all(rendered.as_bytes())
            };
            u8::try_from(error.exit_code()).unwrap_or(EXIT_USAGE)
        }
    }
}

fn execute(cli: &Cli, out: &mut dyn Write) -> io::Result<()> {
    let text = match &cli.command {
        Command::Info { json } => info_text(&EngineInfo::current(), *json),
    };
    out.write_all(text.as_bytes())
}

fn info_text(info: &EngineInfo, as_json: bool) -> String {
    if as_json {
        format!("{:#}\n", json!(info))
    } else {
        format!(
            "{} {}\nPlatform: {}-{}\nThreads:  {}\nBuild:    {}\n",
            info.name,
            info.version,
            info.os,
            info.arch,
            info.threads,
            profile_name(info.debug),
        )
    }
}

fn profile_name(debug: bool) -> &'static str {
    if debug { "debug" } else { "release" }
}

#[cfg(test)]
mod tests {
    use super::*;

    struct BrokenPipe;

    impl Write for BrokenPipe {
        fn write(&mut self, _: &[u8]) -> io::Result<usize> {
            Err(io::Error::new(io::ErrorKind::BrokenPipe, "pipe closed"))
        }

        fn flush(&mut self) -> io::Result<()> {
            Ok(())
        }
    }

    fn run_with(args: &[&str]) -> (u8, String, String) {
        let mut out = Vec::new();
        let mut err = Vec::new();
        let args: Vec<OsString> = std::iter::once("stackwerk")
            .chain(args.iter().copied())
            .map(OsString::from)
            .collect();
        let code = run(&args, &mut out, &mut err);
        (
            code,
            String::from_utf8(out).unwrap(),
            String::from_utf8(err).unwrap(),
        )
    }

    #[test]
    fn version_goes_to_stdout() {
        let (code, out, err) = run_with(&["--version"]);
        assert_eq!(code, 0);
        assert_eq!(out, format!("stackwerk {}\n", stackwerk_core::VERSION));
        assert_eq!(err, "");
    }

    #[test]
    fn help_lists_the_commands() {
        let (code, out, _) = run_with(&["--help"]);
        assert_eq!(code, 0);
        assert!(out.contains("info"), "{out}");
    }

    #[test]
    fn missing_or_unknown_commands_are_usage_errors() {
        for args in [&[][..], &["bogus"], &["info", "--nope"]] {
            let (code, out, err) = run_with(args);
            assert_eq!(code, EXIT_USAGE, "{args:?}");
            assert_eq!(out, "");
            assert!(err.contains("Usage"), "{err}");
        }
    }

    #[test]
    fn info_prints_text() {
        let (code, out, err) = run_with(&["info"]);
        assert_eq!(code, 0);
        assert!(out.starts_with("StackWerk Engine "), "{out}");
        assert!(out.contains(&format!(
            "Platform: {}-{}",
            std::env::consts::OS,
            std::env::consts::ARCH
        )));
        assert_eq!(err, "");
    }

    #[test]
    fn info_prints_json() {
        let (code, out, _) = run_with(&["info", "--json"]);
        assert_eq!(code, 0);
        let value: serde_json::Value = serde_json::from_str(&out).unwrap();
        assert_eq!(value["version"], stackwerk_core::VERSION);
    }

    #[test]
    fn write_errors_fail_the_command() {
        let mut err = Vec::new();
        let args = ["stackwerk", "info"].map(OsString::from);
        let code = run(&args, &mut BrokenPipe, &mut err);
        assert_eq!(code, EXIT_FAILURE);
        assert_eq!(String::from_utf8(err).unwrap(), "stackwerk: pipe closed\n");
        assert!(BrokenPipe.flush().is_ok());
    }

    #[test]
    fn profile_names() {
        assert_eq!(profile_name(true), "debug");
        assert_eq!(profile_name(false), "release");
    }
}
