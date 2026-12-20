use std::process::ExitCode;
use tabard_desktop::{Command, USAGE, parse_arguments, run};

fn main() -> ExitCode {
    let result = parse_arguments(std::env::args_os().skip(1))
        .map_err(|error| Box::new(error) as Box<dyn std::error::Error>)
        .and_then(|command| match command {
            Command::Help => {
                println!("{USAGE}");
                Ok(())
            },
            Command::Run { library } => run(library),
        });
    match result {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("tabard: {error}");
            ExitCode::FAILURE
        },
    }
}
