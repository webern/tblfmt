use std::process::ExitCode;

mod args;
mod table;

fn main() -> ExitCode {
    let args: args::Args = argh::from_env();
    match args.run() {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("error: {e}");
            ExitCode::FAILURE
        }
    }
}
