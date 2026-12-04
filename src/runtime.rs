//! Runtime capability reporting and host/PE architecture diagnostics.
//!
//! Architecture assessment is advisory: it does not prove that Windows can
//! load a particular binary or that its required APIs are available.

use std::fmt;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SupportStatus {
    Implemented,
    Unsupported,
}

impl fmt::Display for SupportStatus {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Implemented => f.write_str("implemented"),
            Self::Unsupported => f.write_str("unsupported"),
        }
    }
}

#[derive(Debug, Clone)]
pub struct Capability {
    pub subsystem: &'static str,
    pub status: SupportStatus,
    pub details: &'static str,
}

pub trait RuntimeBackend {
    fn name(&self) -> &'static str;
    fn capabilities(&self) -> Vec<Capability>;
    fn can_launch_native_windows_executables(&self) -> bool;
}

// Variants for non-host architectures are intentionally retained so the
// assessment API can evaluate PE files across all supported host targets.
#[allow(dead_code)]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HostArchitecture {
    X86,
    X86_64,
    Arm64,
    Other,
}

impl HostArchitecture {
    pub const fn current() -> Self {
        #[cfg(target_arch = "x86")]
        {
            Self::X86
        }
        #[cfg(target_arch = "x86_64")]
        {
            Self::X86_64
        }
        #[cfg(target_arch = "aarch64")]
        {
            Self::Arm64
        }
        #[cfg(not(any(target_arch = "x86", target_arch = "x86_64", target_arch = "aarch64")))]
        {
            Self::Other
        }
    }

    pub const fn name(self) -> &'static str {
        match self {
            Self::X86 => "x86",
            Self::X86_64 => "x86_64",
            Self::Arm64 => "ARM64",
            Self::Other => "other/unknown",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ArchitectureAssessment {
    Native,
    WindowsCompatibilityLayerPossible,
    Unsupported,
    Unknown,
}

impl ArchitectureAssessment {
    pub const fn description(self) -> &'static str {
        match self {
            Self::Native => "matches the runner architecture",
            Self::WindowsCompatibilityLayerPossible => {
                "may run through Windows compatibility support; OS configuration is not verified"
            }
            Self::Unsupported => "not supported by this runner architecture",
            Self::Unknown => "machine type is not recognized by this tool",
        }
    }
}

/// Advisory machine compatibility; this does not test Windows loader behavior.
pub const fn assess_machine(machine: u16, host: HostArchitecture) -> ArchitectureAssessment {
    match machine {
        0x014c => match host {
            HostArchitecture::X86 => ArchitectureAssessment::Native,
            HostArchitecture::X86_64 | HostArchitecture::Arm64 => {
                ArchitectureAssessment::WindowsCompatibilityLayerPossible
            }
            HostArchitecture::Other => ArchitectureAssessment::Unsupported,
        },
        0x8664 => match host {
            HostArchitecture::X86_64 => ArchitectureAssessment::Native,
            HostArchitecture::Arm64 => ArchitectureAssessment::WindowsCompatibilityLayerPossible,
            HostArchitecture::X86 | HostArchitecture::Other => ArchitectureAssessment::Unsupported,
        },
        0xAA64 | 0xA641 => match host {
            HostArchitecture::Arm64 => ArchitectureAssessment::Native,
            _ => ArchitectureAssessment::Unsupported,
        },
        0x01c0 | 0x01c4 => ArchitectureAssessment::Unsupported,
        _ => ArchitectureAssessment::Unknown,
    }
}

/// Describes the functionality this project actually provides today.
pub struct WindowsProcessBackend;

impl RuntimeBackend for WindowsProcessBackend {
    fn name(&self) -> &'static str {
        "windows-process"
    }

    fn can_launch_native_windows_executables(&self) -> bool {
        cfg!(windows)
    }

    fn capabilities(&self) -> Vec<Capability> {
        vec![
            Capability {
                subsystem: "windows_process_creation",
                status: if cfg!(windows) {
                    SupportStatus::Implemented
                } else {
                    SupportStatus::Unsupported
                },
                details: "Starts executables supported by the host Windows installation.",
            },
            Capability {
                subsystem: "xbox_gdk_api_compatibility",
                status: SupportStatus::Unsupported,
                details: "No Xbox GDK API implementation or translation layer is present.",
            },
            Capability {
                subsystem: "xbox_kernel_services",
                status: SupportStatus::Unsupported,
                details: "No Xbox kernel or system-service implementation is present.",
            },
            Capability {
                subsystem: "xbox_graphics_translation",
                status: SupportStatus::Unsupported,
                details: "No Xbox graphics command or shader translation backend is present.",
            },
            Capability {
                subsystem: "xbox_title_execution",
                status: SupportStatus::Unsupported,
                details: "Xbox One and Series X|S title execution is not supported.",
            },
        ]
    }
}

pub fn print_capabilities() {
    let backend = WindowsProcessBackend;
    println!("Runtime backend: {}", backend.name());
    println!("Host OS: {}", std::env::consts::OS);
    println!("Host architecture: {}", HostArchitecture::current().name());
    println!("Pointer width: {}-bit", usize::BITS);
    println!(
        "Target endian: {}",
        if cfg!(target_endian = "little") {
            "little"
        } else {
            "big"
        }
    );

    let cpu = crate::cpu::detect();
    let features = cpu.detected_names();
    println!(
        "Host CPU features: {}",
        if features.is_empty() {
            "none detected".to_owned()
        } else {
            features.join(", ")
        }
    );
    let x86_register_args = crate::abi::X86_CDECL.register_argument_count(4);
    let x86_stack_args = crate::abi::X86_STDCALL.stack_argument_count(4);
    let x64_stack_valid = crate::abi::WINDOWS_X64
        .validate_stack(crate::abi::StackLayout {
            stack_pointer: 0x1000,
            required_alignment: crate::abi::WINDOWS_X64.stack_alignment,
            reserved_shadow_space: crate::abi::WINDOWS_X64.shadow_space,
        })
        .is_ok();
    println!(
        "ABI models: Windows x64 ({}-byte stack alignment, {}-byte shadow space), AAPCS64 ({}-byte stack alignment), x86 cdecl/stdcall",
        crate::abi::WINDOWS_X64.stack_alignment,
        crate::abi::WINDOWS_X64.shadow_space,
        crate::abi::AAPCS64.stack_alignment
    );
    println!(
        "Synthetic ABI checks: x86 cdecl register args={x86_register_args}, x86 stdcall stack args={x86_stack_args}, sample x64 stack valid={x64_stack_valid}"
    );
    println!("ABI models are descriptive test contracts, not a guest execution engine.");
    let mut guest_memory = crate::memory::MemorySpace::new(0x1_0000);
    let memory_check = guest_memory
        .map_region(
            0x1000,
            vec![0x41, 0x42, 0x43, 0x44],
            crate::memory::MemoryPermissions::READ_EXECUTE,
        )
        .and_then(|()| guest_memory.read(0x1000, 4))
        .map(|bytes| {
            format!(
                "{} bytes readable; execute permission={}",
                bytes.len(),
                guest_memory.validate_execute(0x1000).is_ok()
            )
        });
    println!(
        "Synthetic guest memory: {}",
        memory_check.unwrap_or_else(|error| format!("check failed: {error}"))
    );
    println!("Memory model uses owned buffers only; it does not access host or console memory.");
    println!(\n        "Static x86-64 decoder smoke test: {}",\n        if crate::decoder::decode_one(&[0x90]).is_ok() {\n            "NOP decoded"\n        } else {\n            "failed"\n        }\n    );
    println!("Decoder handles a limited opcode subset only; it does not execute instructions.");
    println!("Note: CPU feature detection describes this host only; it is not Xbox CPU emulation.");
    println!(
        "Native Windows executable launch: {}",
        backend.can_launch_native_windows_executables()
    );
    println!("Xbox One / Series X|S compatibility: NOT IMPLEMENTED");
    println!();
    for item in backend.capabilities() {
        println!("[{}] {}", item.status, item.subsystem);
        println!("  {}", item.details);
    }
    println!();
    println!("This report describes implemented code, not a compatibility claim.");
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn xbox_execution_is_never_reported_as_implemented() {
        let backend = WindowsProcessBackend;
        for item in backend
            .capabilities()
            .iter()
            .filter(|item| item.subsystem.starts_with("xbox_"))
        {
            assert_eq!(item.status, SupportStatus::Unsupported);
        }
    }

    #[test]
    fn backend_has_a_stable_name() {
        assert_eq!(WindowsProcessBackend.name(), "windows-process");
    }

    #[test]
    fn x64_host_assesses_x64_and_x86_machines() {
        assert_eq!(
            assess_machine(0x8664, HostArchitecture::X86_64),
            ArchitectureAssessment::Native
        );
        assert_eq!(
            assess_machine(0x014c, HostArchitecture::X86_64),
            ArchitectureAssessment::WindowsCompatibilityLayerPossible
        );
    }

    #[test]
    fn arm64_host_does_not_claim_xbox_support() {
        assert_eq!(
            assess_machine(0xAA64, HostArchitecture::Arm64),
            ArchitectureAssessment::Native
        );
        assert_eq!(
            assess_machine(0x8664, HostArchitecture::Arm64),
            ArchitectureAssessment::WindowsCompatibilityLayerPossible
        );
    }

    #[test]
    fn x86_and_other_host_architectures_are_assessed() {
        assert_eq!(
            assess_machine(0x014c, HostArchitecture::X86),
            ArchitectureAssessment::Native
        );
        assert_eq!(
            assess_machine(0x8664, HostArchitecture::X86),
            ArchitectureAssessment::Unsupported
        );
        assert_eq!(
            assess_machine(0x8664, HostArchitecture::Other),
            ArchitectureAssessment::Unsupported
        );
    }

    #[test]
    fn unknown_machine_is_not_misclassified() {
        assert_eq!(
            assess_machine(0xFFFF, HostArchitecture::X86_64),
            ArchitectureAssessment::Unknown
        );
    }
}
