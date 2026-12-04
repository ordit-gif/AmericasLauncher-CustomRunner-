use std::{env, path::Path, process::{Command, ExitCode}};

fn main() -> ExitCode {
    let mut args = env::args_os().skip(1);
    let first = match args.next() {
        Some(value) => value,
        None => {
            eprintln!("Usage: victory run <game.exe> [arguments...]");
            return ExitCode::from(2);
        }
    };

    let executable = if first == "run" {
        match args.next() {
            Some(value) => value,
            None => {
                eprintln!("Missing executable path after 'run'.");
                return ExitCode::from(2);
            }
        }
    } else {
        first
    };

    let path = Path::new(&executable);
    if !path.is_file() {
        eprintln!("Executable not found: {}", path.display());
        return ExitCode::from(2);
    }

    let working_dir = path.parent().unwrap_or_else(|| Path::new("."));
    let status = match Command::new(path).args(args).current_dir(working_dir).status() {
        Ok(status) => status,
        Err(error) => {
            eprintln!("Windows could not start the executable: {error}");
            return ExitCode::from(1);
        }
    };

    match status.code() {
        Some(code) if (0..=255).contains(&code) => ExitCode::from(code as u8),
        _ => ExitCode::from(1),
    }
}
