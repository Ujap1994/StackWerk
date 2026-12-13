//! `stackwerk demo`: write the synthetic demo stack.

use std::io::Write;
use std::path::PathBuf;

use clap::Args;
use stackwerk_pipeline::write_demo_stack;

use crate::CliError;

/// Arguments of `stackwerk demo`.
#[derive(Debug, Clone, Args)]
pub(crate) struct DemoArgs {
    /// The folder for the frames (created if needed).
    directory: PathBuf,
    /// Number of frames.
    #[arg(long, default_value_t = 12)]
    frames: usize,
    /// Width in pixels.
    #[arg(long, default_value_t = 1600)]
    width: usize,
    /// Height in pixels.
    #[arg(long, default_value_t = 1000)]
    height: usize,
}

pub(crate) fn run(args: &DemoArgs, out: &mut dyn Write) -> Result<(), CliError> {
    let paths = write_demo_stack(&args.directory, args.frames, args.width, args.height)?;
    let message = format!(
        "Wrote {} frames to {}\n",
        paths.len(),
        args.directory.display()
    );
    out.write_all(message.as_bytes())?;
    Ok(())
}
