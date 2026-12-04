# Americas Launcher Custom Runner

A Rust-based Windows process launcher for applications you are authorized to run. It validates an executable path, starts the child process in its own directory, inherits console output, reports the exit code, and writes a diagnostic log.

## Scope

This is a **normal Windows executable launcher**, not an Xbox emulator or compatibility layer. It does not implement Xbox/GDK APIs, emulate console hardware, decrypt game files, defeat DRM, or bypass game/platform protections. It can only start programs that Windows can already execute.

## Requirements

- Windows 10/11 x64
- Rust stable toolchain (rustup and cargo)

## Build

    cargo test
    cargo build --release

Output: \`target/release/victory.exe\`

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
- Passes arguments as separate OS arguments (no shell-string concatenation).
- Inherits stdout/stderr so console output can be shown by the parent launcher.
- Waits for the child process and reports its exit code.
- Logs validation, process-start, and exit events.

## Logs

The log is written to:

    %LOCALAPPDATA%\AmericasLauncher\logs\custom-runner.log

If LOCALAPPDATA is unavailable, the system temporary directory is used.

## Exit codes

- 0: successful command / child exit code 0
- 1: process creation error, abnormal termination, or child exit code 1
- 2: invalid command or target executable missing
- Other child exit codes in the Windows byte range are propagated

A successful process start does not guarantee that the target application is compatible with Windows or that required runtimes, drivers, services, or permissions are available. The log helps identify whether validation or process creation failed; application-specific failures must be diagnosed from that application's own logs.
