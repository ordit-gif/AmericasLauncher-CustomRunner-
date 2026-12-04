mod abi;
mod cpu;
mod decoder;
mod interpreter;
mod memory;
mod pe;
mod runtime;

use std::{
    env,
    ffi::OsString,
    fs::{self, OpenOptions},
    io::Write,
    path::{Path, PathBuf},
    process::{Command, ExitCode},
    time::{SystemTime, UNIX_EPOCH},
};

const APP_NAME: &str = "AmericasLauncher";

fn main() -> ExitCode {
    let mut args = env::args_os().skip(1);
    let Some(first) = args.next() else {
        print_help();
        return ExitCode::from(2);
    };

    match first.to_string_lossy().as_ref() {
        "help" | "--help" | "-h" => {
            print_help();
            ExitCode::SUCCESS
        }
        "version" | "--version" | "-V" => {
            println!("victory {}", env!("CARGO_PKG_VERSION"));
            ExitCode::SUCCESS
        }
        "capabilities" => {
            runtime::print_capabilities();
            ExitCode::SUCCESS
        }
        "inspect" => match args.next() {
            Some(path) => inspect_executable(Path::new(&path)),
            None => {
                eprintln!("Missing executable path after 'inspect'.");
                ExitCode::from(2)
            }
        },
        "check" => match args.next() {
            Some(path) => check_executable(Path::new(&path)),
            None => {
                eprintln!("Missing executable path.");
                ExitCode::from(2)
            }
        },
        "run" => match args.next() {
            Some(path) => run_executable(path, args.collect()),
            None => {
                eprintln!("Missing executable path after 'run'.");
                ExitCode::from(2)
            }
        },
        _ => run_executable(first, args.collect()),
    }
}

fn print_help() {
    println!(
        "Americas Launcher Custom Runner\n\
         \n\
         Usage:\n\
           victory run <program.exe> [arguments...]\n\
           victory check <program.exe>\n\
           victory inspect <program.exe>\n\
           victory capabilities\n\
           victory <program.exe> [arguments...]\n\
           victory --help\n\
           victory --version\n\
         \n\
         Starts Windows executables, inspects PE metadata, and reports runtime capabilities.\n\
         Xbox One / Series X|S game execution is not implemented."
    );
}

fn resolve_executable(path: &Path) -> Result<PathBuf, String> {
    if !path.is_file() {
        return Err(format!(
            "File does not exist or is not a file: {}",
            path.display()
        ));
    }

    fs::canonicalize(path)
        .map_err(|error| format!("Could not resolve '{}': {error}", path.display()))
}

fn inspect_executable(path: &Path) -> ExitCode {
    match pe::inspect_file(path) {
        Ok(info) => {
            println!("PE format: valid");
            println!("Machine: {} (0x{:04X})", info.machine_name, info.machine);
            let host = runtime::HostArchitecture::current();
            let assessment = runtime::assess_machine(info.machine, host);
            println!("Host architecture: {}", host.name());
            println!("Architecture assessment: {}", assessment.description());
            println!("COFF timestamp: {}", info.timestamp);
            println!("COFF characteristics: 0x{:04X}", info.characteristics);
            println!("Entry point RVA: 0x{:08X}", info.entry_point_rva);
            println!("Image base: 0x{:016X}", info.image_base);
            println!("Optional header: 0x{:04X}", info.optional_header_magic);
            println!(
                "Subsystem: {} ({})",
                info.subsystem,
                pe::subsystem_name(info.subsystem)
            );
            println!("Sections: {}", info.section_count);
            for section in info.sections {
                println!(
                    "  {} RVA=0x{:X} virtual_size=0x{:X} raw_size=0x{:X} raw_offset=0x{:X} flags=0x{:08X}",
                    section.name,
                    section.virtual_address,
                    section.virtual_size,
                    section.raw_size,
                    section.raw_offset,
                    section.characteristics
                );
            }
            println!("Inspection is read-only; this does not establish Xbox game compatibility.");
            ExitCode::SUCCESS
        }
        Err(error) => {
            eprintln!("PE inspection failed: {error}");
            ExitCode::from(2)
        }
    }
}

fn check_executable(path: &Path) -> ExitCode {
    let resolved = match resolve_executable(path) {
        Ok(path) => path,
        Err(error) => {
            eprintln!("{error}");
            return ExitCode::from(2);
        }
    };

    let info = match pe::inspect_file(&resolved) {
        Ok(info) => info,
        Err(error) => {
            eprintln!("Executable validation failed: {error}");
            return ExitCode::from(2);
        }
    };

    let host = runtime::HostArchitecture::current();
    let assessment = runtime::assess_machine(info.machine, host);
    println!("Executable: {}", resolved.display());
    println!("PE validation: OK");
    println!("Machine: {} (0x{:04X})", info.machine_name, info.machine);
    println!("Host architecture: {}", host.name());
    println!("Architecture assessment: {}", assessment.description());
    println!(
        "Subsystem: {} ({})",
        info.subsystem,
        pe::subsystem_name(info.subsystem)
    );
    if info.subsystem == 14 {
        println!("Warning: Xbox subsystem detected; this runner cannot execute Xbox titles.");
    }
    println!(
        "Working directory: {}",
        resolved.parent().unwrap_or(Path::new(".")).display()
    );
    ExitCode::SUCCESS
}

fn run_executable(executable: OsString, arguments: Vec<OsString>) -> ExitCode {
    let requested_path = PathBuf::from(&executable);
    let resolved = match resolve_executable(&requested_path) {
        Ok(path) => path,
        Err(error) => {
            eprintln!("{error}");
            write_log(&format!("VALIDATION_ERROR: {error}"));
            return ExitCode::from(2);
        }
    };

    let working_dir = resolved.parent().unwrap_or(Path::new("."));

    // Do not log command-line arguments: applications may receive private tokens
    // or other sensitive values through their arguments.
    write_log(&format!(
        "START requested='{}' resolved='{}' cwd='{}'",
        requested_path.display(),
        resolved.display(),
        working_dir.display()
    ));

    println!("Starting: {}", resolved.display());
    println!("Working directory: {}", working_dir.display());
    println!("Log file: {}", log_path().display());

    let status = match Command::new(&resolved)
        .args(&arguments)
        .current_dir(working_dir)
        .status()
    {
        Ok(status) => status,
        Err(error) => {
            eprintln!("Process creation failed: {error}");
            write_log(&format!(
                "SPAWN_ERROR executable='{}' error='{error}'",
                resolved.display()
            ));
            return ExitCode::from(1);
        }
    };

    match status.code() {
        Some(code) => {
            println!("Process exited with code {code}.");
            write_log(&format!(
                "EXIT executable='{}' code={code}",
                resolved.display()
            ));

            if (0..=255).contains(&code) {
                ExitCode::from(code as u8)
            } else {
                ExitCode::from(1)
            }
        }
        None => {
            eprintln!("Process ended without a standard exit code.");
            write_log(&format!(
                "TERMINATED executable='{}' without_standard_exit_code",
                resolved.display()
            ));
            ExitCode::from(1)
        }
    }
}

fn log_path() -> PathBuf {
    let base = env::var_os("LOCALAPPDATA")
        .map(PathBuf::from)
        .unwrap_or_else(env::temp_dir);

    base.join(APP_NAME).join("logs").join("custom-runner.log")
}

fn write_log(message: &str) {
    let path = log_path();

    if let Some(parent) = path.parent() {
        if let Err(error) = fs::create_dir_all(parent) {
            eprintln!("Warning: could not create log directory: {error}");
            return;
        }
    }

    let timestamp = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|duration| duration.as_secs())
        .unwrap_or_default();

    match OpenOptions::new().create(true).append(true).open(&path) {
        Ok(mut file) => {
            if let Err(error) = writeln!(file, "[unix:{timestamp}] {message}") {
                eprintln!("Warning: could not write log: {error}");
            }
        }
        Err(error) => eprintln!("Warning: could not open log '{}': {error}", path.display()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn missing_file_is_rejected() {
        let path = PathBuf::from("__this_file_should_not_exist_custom_runner_test__.exe");
        assert!(resolve_executable(&path).is_err());
    }

    #[test]
    fn existing_file_resolves() {
        assert!(resolve_executable(Path::new(file!())).is_ok());
    }
}
