# Xbox One / Series X|S Compatibility: Engineering Status

## Current status

**Not supported.** This repository currently provides a Windows process launcher and a runtime capability-reporting interface. It does not run Xbox One or Xbox Series X|S games.

The `victory capabilities` command is the source of truth for the functionality currently represented in code. Unsupported subsystems are reported explicitly rather than being presented as working features.

## Why a launcher is insufficient

Xbox console titles depend on platform-specific runtime contracts, system services, executable formats, graphics behavior, storage, networking, identity, and title lifecycle behavior. Starting a Windows executable with `CreateProcess`/Rust `Command` does not provide those contracts.

Xbox One and Series X|S compatibility would require substantial independent implementations and validation for each subsystem. There is no single command-line flag or GDK package that converts this launcher into a console emulator.

## Architecture direction

The current `RuntimeBackend` trait in `src/runtime.rs` establishes a narrow boundary between the launcher and runtime capability reporting.

Future work should keep these responsibilities separated:

1. **Host and process layer** — host OS detection, process lifecycle, diagnostics, crash reporting.
2. **Executable inspection** — read-only format and metadata inspection for legally obtained test binaries.
3. **Platform API surface** — documented API compatibility research and isolated, testable interfaces.
4. **Graphics abstraction** — renderer-independent resource and command interfaces; no claim of Xbox GPU compatibility until validated.
5. **System services** — explicit service contracts with deterministic test doubles.
6. **Compatibility test harness** — synthetic tests, API conformance fixtures, regression tracking, and reproducible results.

A subsystem must not be marked implemented until it has working code and tests that exercise its behavior. Stubs and research notes must remain marked unsupported or experimental.

## Security and legal boundaries

This project does not implement credential theft, DRM circumvention, signature-check bypasses, console authentication bypass, or unauthorized access to proprietary services. Research and tests should use synthetic fixtures, documented interfaces, and software the developer is authorized to inspect.

## Validation policy

Every claimed capability needs:

- a documented scope and known limitations;
- unit tests for deterministic behavior;
- integration tests where a host implementation exists;
- CI evidence from a clean build;
- reproducible instructions and expected output.

Passing the Windows launcher CI does not establish Xbox compatibility.
