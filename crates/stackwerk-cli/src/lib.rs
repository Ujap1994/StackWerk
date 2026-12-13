//! Implementation of the `stackwerk` command-line tool.
//!
//! [`run`] takes the arguments and the output streams, so every command can
//! be tested without starting a process.

mod commands;
pub mod memory;

use std::ffi::OsString;
use std::io::{self, Write};
use std::path::PathBuf;

use clap::{Args, Parser, Subcommand, ValueEnum};
use thiserror::Error;

/// Exit code for a failed command (for example, a file could not be read).
pub const EXIT_FAILURE: u8 = 1;

/// Exit code for invalid usage (unknown command, option or value).
pub const EXIT_USAGE: u8 = 2;

/// Why a command failed.
#[derive(Debug, Error)]
pub enum CliError {
    /// Output could not be written.
    #[error(transparent)]
    Output(#[from] io::Error),
    /// An image could not be read or written.
    #[error(transparent)]
    Image(#[from] stackwerk_io::IoError),
    /// A color conversion failed.
    #[error(transparent)]
    Color(#[from] stackwerk_color::ColorError),
    /// The frames cannot be aligned.
    #[error(transparent)]
    Align(#[from] stackwerk_align::AlignError),
    /// The arguments do not make sense together.
    #[error("{0}")]
    Usage(String),
}

impl From<stackwerk_pipeline::PipelineError> for CliError {
    fn from(error: stackwerk_pipeline::PipelineError) -> Self {
        use stackwerk_pipeline::PipelineError;
        match error {
            PipelineError::Io(e) => Self::Image(e),
            PipelineError::Color(e) => Self::Color(e),
            // A bad manual order is a usage error.
            PipelineError::Align(stackwerk_align::AlignError::InvalidOrder(message)) => {
                Self::Usage(format!("invalid frame order: {message}"))
            }
            PipelineError::Align(e) => Self::Align(e),
            PipelineError::Invalid(message) => Self::Usage(message),
            PipelineError::Cancelled => Self::Usage("cancelled".into()),
        }
    }
}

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

/// Demosaicing methods for RAW files.
#[derive(Debug, Clone, Copy, PartialEq, Eq, ValueEnum)]
enum DemosaicArg {
    Linear,
    Vng,
    Ppg,
    Ahd,
    Dcb,
    Dht,
    Aahd,
}

/// How RAW files are decoded.
#[derive(Debug, Clone, Copy, Args)]
struct RawArgs {
    /// Demosaicing method for RAW files.
    #[arg(long, value_enum, default_value_t = DemosaicArg::Ahd)]
    demosaic: DemosaicArg,
    /// Decode RAW files at half size (fast previews).
    #[arg(long)]
    half_size: bool,
}

#[derive(Subcommand)]
enum Command {
    /// Show information about the engine, or about image files.
    Info {
        /// Image files to describe (none: describe the engine).
        files: Vec<PathBuf>,
        /// Print machine-readable JSON instead of text.
        #[arg(long)]
        json: bool,
    },
    /// Convert an image to TIFF, PNG, JPEG or DNG, with color management.
    Convert(commands::convert::ConvertArgs),
    /// Align the frames of a focus stack and write them as TIFF files.
    Align(Box<commands::align::AlignArgs>),
    /// Align and fuse a focus stack into one sharp image.
    Stack(Box<commands::stack::StackArgs>),
    /// Write the synthetic demo stack (no photographs) to try StackWerk.
    Demo(commands::demo::DemoArgs),
    /// Measure performance on your own files.
    Benchmark {
        #[command(subcommand)]
        what: commands::benchmark::BenchmarkCommand,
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
                if matches!(error, CliError::Usage(_)) {
                    EXIT_USAGE
                } else {
                    EXIT_FAILURE
                }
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

fn execute(cli: &Cli, out: &mut dyn Write) -> Result<(), CliError> {
    match &cli.command {
        Command::Info { files, json } => commands::info::run(files, *json, out),
        Command::Convert(args) => commands::convert::run(args, out),
        Command::Align(args) => commands::align::run(args, out),
        Command::Stack(args) => commands::stack::run(args, out),
        Command::Demo(args) => commands::demo::run(args, out),
        Command::Benchmark { what } => commands::benchmark::run(what, out),
    }
}

impl RawArgs {
    fn decode_options(self) -> stackwerk_io::DecodeOptions {
        use stackwerk_io::Demosaic;
        let demosaic = match self.demosaic {
            DemosaicArg::Linear => Demosaic::Linear,
            DemosaicArg::Vng => Demosaic::Vng,
            DemosaicArg::Ppg => Demosaic::Ppg,
            DemosaicArg::Ahd => Demosaic::Ahd,
            DemosaicArg::Dcb => Demosaic::Dcb,
            DemosaicArg::Dht => Demosaic::Dht,
            DemosaicArg::Aahd => Demosaic::Aahd,
        };
        stackwerk_io::DecodeOptions {
            raw: stackwerk_io::RawOptions {
                demosaic,
                half_size: self.half_size,
            },
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pipeline_errors_map() {
        use stackwerk_pipeline::PipelineError;
        let order = PipelineError::Align(stackwerk_align::AlignError::InvalidOrder("x".into()));
        assert!(matches!(CliError::from(order), CliError::Usage(_)));
        assert!(matches!(
            CliError::from(PipelineError::Align(stackwerk_align::AlignError::Empty)),
            CliError::Align(_)
        ));
        assert!(matches!(
            CliError::from(PipelineError::Cancelled),
            CliError::Usage(_)
        ));
        assert!(matches!(
            CliError::from(PipelineError::Invalid("x".into())),
            CliError::Usage(_)
        ));
    }
}
