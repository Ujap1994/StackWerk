//! The `stackwerk` command-line tool.

use std::process::ExitCode;

#[global_allocator]
static ALLOCATOR: stackwerk_cli::memory::CountingAllocator =
    stackwerk_cli::memory::CountingAllocator;

fn main() -> ExitCode {
    let args: Vec<_> = std::env::args_os().collect();
    let code = stackwerk_cli::run(
        &args,
        &mut std::io::stdout().lock(),
        &mut std::io::stderr().lock(),
    );
    ExitCode::from(code)
}
