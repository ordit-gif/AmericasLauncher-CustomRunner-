# Americas Launcher Custom Runner

A Rust-based Windows process launcher with read-only PE/COFF metadata inspection and explicit runtime capability diagnostics.

> **Xbox One / Series X|S game execution: not implemented.** This project is not yet an Xbox emulator or compatibility layer.

## Current features

- Validates an executable path, parses its PE headers, and reports host-architecture and subsystem diagnostics.
- Starts Windows executables with arguments passed as separate OS arguments (no shell concatenation).
- Uses the target executable's parent directory as its working directory.
- Inherits stdout/stderr, waits for process completion, and propagates the exit code.
- Writes diagnostic events without recording command-line arguments.
- Inspects PE/COFF headers without loading or executing the inspected file: machine type, COFF timestamp and characteristics, entry-point RVA, image base, optional-header format, subsystem, and per-section RVA, raw-file offset, sizes, and characteristics.
- Reports host CPU architecture, pointer width, endianness, and runtime-detected x86/x64 SIMD and instruction features (or the AArch64 NEON baseline).
- Provides a bounds-checked synthetic guest address space with non-overlapping regions, read/write/execute permissions, safe reads/writes, and explicit unmapping. It uses owned buffers only and does not access host or other-process memory.
- Includes an experimental, step-limited interpreter for the decoder's small instruction subset (NOP, RET, INT3, relative CALL/JMP, register PUSH/POP, and REX.W MOV immediate). It uses isolated registers and a bounded in-memory stack; it is not connected to the launcher and is not an Xbox runtime.
- Includes a bounded, read-only x86-64 decoder for NOP, RET, INT3, relative CALL/JMP, register PUSH/POP, and REX.W MOV immediate; unsupported and truncated encodings are rejected. Decoded instructions are never executed.
- Defines synthetic ABI descriptors for x86 cdecl/stdcall, Windows x64, and AAPCS64, including argument-register metadata, return registers, stack alignment, and Windows x64 shadow-space validation.
- Reports an advisory PE machine-compatibility assessment; this does not guarantee loader support.
- Rejects malformed PE headers, known machine/optional-header mismatches, and section raw-data ranges outside the file.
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

Inspect PE metadata (read-only):

```powershell
.\target\release\victory.exe inspect "C:\Path\To\YourApp.exe"
```

Launch an authorized Windows executable:

```powershell
.\target\release\victory.exe run "C:\Path\To\YourApp.exe" --example-argument
```

Print the runtime and host CPU capability report:

```powershell
.\target\release\victory.exe capabilities
```

Show help/version:

```powershell
.\target\release\victory.exe --help
.\target\release\victory.exe --version
```

## Xbox compatibility

Xbox One and Xbox Series X|S game execution is **not supported**. The PE inspector is a generic metadata parser; an x86-64 PE file or an Xbox subsystem marker alone does not prove that a file is a runnable Xbox game. Host CPU feature detection reports the current PC's capabilities only; it does not emulate the Xbox CPU or translate console instructions. The current backend does not implement Xbox GDK APIs, Xbox system services, console graphics translation, console executable loading, or console title lifecycle behavior.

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
- `2`: invalid command, target executable missing, or PE inspection error
- Other child exit codes in the Windows byte range are propagated

## Security

Only run software you are authorized to execute. PE inspection is read-only and does not bypass signing, DRM, authentication, or platform security. Command-line arguments are intentionally excluded from logs because they may contain private tokens or other sensitive values.
