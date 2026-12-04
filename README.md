# Americas Launcher Custom Runner

A Rust-based Windows process launcher for applications you are authorized to run. It validates an executable path, starts the child process in its own directory, inherits console output, reports the exit code, and writes a diagnostic log.

## Scope and limitations

This project is a **normal Windows executable launcher**, not an Xbox emulator or compatibility layer. It does not implement Xbox/GDK APIs, emulate console hardware, decrypt game files, defeat DRM, or bypass game/platform protections. It can only start programs that Windows can already execute.

A successful process start does not guarantee that the target application is compatible with Windows or that its required runtimes, drivers, services, permissions, or platform APIs are available.

## Requirements

- Windows 10/11 x64
- Rust stable toolchain (rustup and cargo)

## Build

    cargo test --all-targets
    cargo build --release

Output: target/release/victory.exe

## Usage

Check that a program exists and resolve its full path:

    .\target\release\victory.exe check "C:\Path\To\YourApp.exe"

Launch an authorized Windows executable:

    .\target\release\victory.exe run "C:\Path\To\YourApp.exe" --example-argument

Direct invocation is also supported:

    .\target\release\victory.exe "C:\Path\To\YourApp.exe" --example-argument

Show help or version:

    .\target\release\victory.exe --help
    .\target\release\victory.exe --version

## Runtime behavior

- Validates that the target is an existing file and resolves it to an absolute path.
- Uses the executable's parent directory as the child's working directory.
- Passes arguments as separate OS arguments; it does not concatenate them into a shell command.
- Inherits stdout/stderr from the parent launcher.
- Waits for the child process and reports its exit code.
- Logs validation, process-start, and exit events.

## Logs

The log is written to:

    %LOCALAPPDATA%\AmericasLauncher\logs\custom-runner.log

If LOCALAPPDATA is unavailable, the system temporary directory is used.

## Exit codes

- 0: command succeeded / child returned exit code 0
- 1: process creation error, abnormal termination, or child exit code 1
- 2: invalid command or target executable missing
- Other child exit codes in the Windows byte range are propagated

## CI

GitHub Actions checks formatting, runs tests, runs Clippy with warnings treated as errors, builds the release executable on Windows, and verifies that target/release/victory.exe exists.

Review third-party programs and their dependencies before running them.
