# Americas Launcher Custom Runner Template

A minimal Rust project demonstrating the build layout expected by the Americas Launcher custom-runner feature.

> **Important:** This repository is only a build template. It is not an Xbox emulator, GDK compatibility layer, game loader, or functional runner. It does not launch games.

## Build contract

The launcher README describes custom runners as projects that:

- Build with `cargo build --release`
- Produce `target/release/victory.exe`

This project names its binary `victory`, so Cargo creates that executable automatically.

## Requirements

- Windows 10/11 64-bit
- Rust stable toolchain (rustup + cargo)

## Build locally

```powershell
cargo build --release
```

Expected output:

```text
target\release\victory.exe
```

Running this executable only prints a diagnostic message and exits. It deliberately contains no game execution or compatibility code.

## Project layout

```text
.
├── Cargo.toml
├── README.md
└── src
    └── main.rs
```

## Safety and scope

Only develop and test compatibility software for games and files you are legally authorized to use. Review third-party source code before building or executing it.
