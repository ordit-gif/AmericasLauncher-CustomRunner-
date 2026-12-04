# Americas Launcher Custom Runner

A Rust-based Windows process launcher with explicit runtime capability diagnostics.

> **Xbox One / Series X|S status: not implemented.** This project is not an Xbox emulator or compatibility layer.

## Current features

- Validates an executable path and resolves it to an absolute path.
- Starts Windows executables with arguments passed as separate OS arguments (no shell concatenation).
- Uses the target executable's parent directory as its working directory.
- Inherits stdout/stderr, waits for process completion, and propagates the exit code.
- Writes diagnostic events without recording command-line arguments.
- Reports implemented and unsupported runtime capabilities.
- Includes unit tests and Windows CI checks for formatting, tests, Clippy, and release builds.

## Requirements

- Windows 10/11 x64
- Rust stable toolchain (rustup and cargo)

## Build

```powershell
cargo fmt --all -- --check
cargo test --all-targets
cargo clippy --all-targets -- -D warnings
cargo build --release
```

Output: `target/release/victory.exe`

## Usage

Check an executable:

```powershell
.\target\release\victory.exe check "C:\Path\To\YourApp.exe"
```

Launch an authorized Windows executable:

```powershell
.\target\release\victory.exe run "C:\Path\To\YourApp.exe" --example-argument
```

Print the runtime capability report:

```powershell
.\target\release\victory.exe capabilities
```

Show help/version:

```powershell
.\target\release\victory.exe --help
.\target\release\victory.exe --version
```

## Xbox compatibility

Xbox One and Xbox Series X|S game execution is **not supported**. The current backend only launches programs that the host Windows installation can execute. It does not implement Xbox GDK APIs, Xbox system services, console graphics translation, console executable loading, or console title lifecycle behavior.

See [docs/XBOX_COMPATIBILITY_STATUS.md](docs/XBOX_COMPATIBILITY_STATUS.md) for the architecture boundary, limitations, security scope, and validation requirements.

## Logs

Logs are written to:

```
%LOCALAPPDATA%\AmericasLauncher\logs\custom-runner.log
```

If `LOCALAPPDATA` is unavailable, the system temporary directory is used.

## Exit codes

- `0`: command succeeded / child returned exit code 0
- `1`: process creation error, abnormal termination, or child exit code 1
- `2`: invalid command or target executable missing
- Other child exit codes in the Windows byte range are propagated

## Security

Only run software you are authorized to execute. Command-line arguments are intentionally excluded from logs because they may contain private tokens or other sensitive values.
