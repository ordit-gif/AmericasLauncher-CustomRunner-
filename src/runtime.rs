//! Runtime capability reporting.
//!
//! This module deliberately distinguishes a Windows process launcher from an
//! Xbox runtime. No Xbox execution backend is implemented in this repository.

use std::fmt;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SupportStatus {
    Implemented,
    Partial,
    Unsupported,
}

impl fmt::Display for SupportStatus {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Implemented => f.write_str("implemented"),
            Self::Partial => f.write_str("partial"),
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
        let xbox_items = backend.capabilities();
        for item in xbox_items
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
}
