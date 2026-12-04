# Xbox One / Series X|S Compatibility: Engineering Status

## Current status

**Xbox game execution is not implemented.** This repository currently provides a Windows process launcher, a read-only PE/COFF metadata inspector, host CPU diagnostics, and runtime capability reporting. It does not run Xbox One or Xbox Series X|S games.

The `victory capabilities` command is the source of truth for the functionality currently represented in code. Unsupported subsystems are reported explicitly rather than being presented as working features.

## Implemented foundation

- Windows process launch and exit-code reporting.
- Read-only PE/COFF parser for DOS signature, PE signature, machine type, COFF timestamp and characteristics, optional-header format, subsystem, and per-section RVA, raw-file offset, sizes, and characteristics.
- Bounds-checked parsing with malformed/truncated input tests, DOS/PE header overlap checks, known machine/optional-header consistency checks, and section raw-data range validation.
- Host architecture detection and advisory PE machine assessment, with explicit tests for x86, x64, ARM64, and unknown machine types.
- Host CPU feature detection for x86/x64 features exposed by the Rust runtime feature-detection macros, plus the AArch64 NEON baseline. Reports include pointer width and target endianness.
- Deterministic synthetic guest memory map with checked address arithmetic, overlap detection, region permissions, bounded reads/writes, and unmapping; this is an owned-buffer model, not console memory management or guest execution.
- Bounded, read-only x86-64 instruction decoder for a limited opcode subset, with explicit errors and unit tests; it does not execute guest instructions.\n- Descriptive ABI metadata for x86 cdecl/stdcall, Windows x64, and AAPCS64, with synthetic argument-register counts and stack-alignment/shadow-space validation.
- CI checks for formatting, tests, Clippy, and release builds.

ABI descriptors are simplified, synthetic contracts; they do not capture every type-classification, floating-point/vector, variadic, unwind, or platform-specific ABI rule. They do not switch calling conventions or execute guest code.

CPU feature detection is diagnostic only. It describes the host CPU and OS-enabled feature state; it is not an instruction translator, an Xbox CPU model, or proof that any console title can execute.

## Why a launcher or PE parser is insufficient

Xbox console titles depend on platform-specific executable/container handling, runtime contracts, system services, graphics behavior, storage, networking, identity, and title lifecycle behavior. Starting a Windows executable with Rust `Command` does not provide those contracts. Reading PE metadata does not implement them either.

Xbox One and Series X|S compatibility would require substantial independent implementations and validation for each subsystem. There is no single command-line flag or generic API wrapper that converts this launcher into a console emulator.

## Architecture direction

Keep responsibilities separated:

1. **Host and process layer** — host OS detection, process lifecycle, diagnostics, crash reporting.
2. **Executable inspection** — read-only format and metadata inspection for legally obtained test binaries. Container/package support requires independently documented format research.
3. **CPU/runtime compatibility** — documented instruction and ABI behavior, implemented and tested independently. Host feature detection is groundwork for selecting safe host code paths, not emulation.
4. **Platform API surface** — documented API compatibility research and isolated, testable interfaces.
5. **Graphics abstraction** — renderer-independent resource and command interfaces; no claim of Xbox GPU compatibility until validated.
6. **System services** — explicit service contracts with deterministic test doubles.
7. **Compatibility test harness** — synthetic tests, API conformance fixtures, regression tracking, and reproducible results.

A subsystem must not be marked implemented until it has working code and tests that exercise its behavior. Stubs and research notes must remain marked unsupported or experimental.

## Security and legal boundaries

This project does not implement credential theft, DRM circumvention, signature-check bypasses, console authentication bypass, or unauthorized access to proprietary services. Research and tests should use synthetic fixtures, documented interfaces, and software the developer is authorized to inspect.

Official Xbox GDK integration requires the appropriate Microsoft developer access and licensed tooling. This repository does not claim to include or replace that SDK.

## Validation policy

Every claimed capability needs:

- a documented scope and known limitations;
- unit tests for deterministic behavior;
- integration tests where a host implementation exists;
- CI evidence from a clean build;
- reproducible instructions and expected output.

Passing the Windows launcher CI does not establish Xbox compatibility. GTA VI compatibility must remain unclaimed until an authorized, reproducible end-to-end test actually launches and exercises the title.
