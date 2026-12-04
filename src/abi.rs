//! Descriptive ABI metadata and synthetic argument-layout helpers.
//!
//! This module does not execute guest code, switch CPU modes, or emulate registers.
//! It provides deterministic contracts that future, independently validated
//! runtime components can consume.

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GuestArchitecture {
    X86,
    X86_64,
    Arm64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CallingConvention {
    X86Cdecl,
    X86Stdcall,
    WindowsX64,
    Aapcs64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct AbiDescriptor {
    pub architecture: GuestArchitecture,
    pub convention: CallingConvention,
    pub pointer_width: u8,
    pub stack_alignment: u8,
    pub shadow_space: u16,
    pub integer_argument_registers: &'static [&'static str],
    pub integer_return_registers: &'static [&'static str],
}

pub const X86_CDECL: AbiDescriptor = AbiDescriptor {
    architecture: GuestArchitecture::X86,
    convention: CallingConvention::X86Cdecl,
    pointer_width: 4,
    stack_alignment: 4,
    shadow_space: 0,
    integer_argument_registers: &[],
    integer_return_registers: &["EAX", "EDX"],
};

pub const X86_STDCALL: AbiDescriptor = AbiDescriptor {
    convention: CallingConvention::X86Stdcall,
    ..X86_CDECL
};

pub const WINDOWS_X64: AbiDescriptor = AbiDescriptor {
    architecture: GuestArchitecture::X86_64,
    convention: CallingConvention::WindowsX64,
    pointer_width: 8,
    stack_alignment: 16,
    shadow_space: 32,
    integer_argument_registers: &["RCX", "RDX", "R8", "R9"],
    integer_return_registers: &["RAX", "RDX"],
};

pub const AAPCS64: AbiDescriptor = AbiDescriptor {
    architecture: GuestArchitecture::Arm64,
    convention: CallingConvention::Aapcs64,
    pointer_width: 8,
    stack_alignment: 16,
    shadow_space: 0,
    integer_argument_registers: &["X0", "X1", "X2", "X3", "X4", "X5", "X6", "X7"],
    integer_return_registers: &["X0", "X1"],
};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct StackLayout {
    pub stack_pointer: u64,
    pub required_alignment: u8,
    pub reserved_shadow_space: u16,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum AbiError {
    InvalidAlignment(u8),
    MisalignedStackPointer { value: u64, alignment: u8 },
    InsufficientShadowSpace { required: u16, provided: u16 },
}

impl std::fmt::Display for AbiError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::InvalidAlignment(value) => write!(f, "invalid stack alignment: {value}"),
            Self::MisalignedStackPointer { value, alignment } => {
                write!(
                    f,
                    "stack pointer 0x{value:X} is not aligned to {alignment} bytes"
                )
            }
            Self::InsufficientShadowSpace { required, provided } => write!(
                f,
                "insufficient shadow space: required {required} bytes, provided {provided}"
            ),
        }
    }
}

impl std::error::Error for AbiError {}

impl AbiDescriptor {
    /// Validates a supplied synthetic stack layout; does not inspect a live thread.
    pub fn validate_stack(&self, layout: StackLayout) -> Result<(), AbiError> {
        let alignment = layout.required_alignment;
        if alignment == 0 || !alignment.is_power_of_two() {
            return Err(AbiError::InvalidAlignment(alignment));
        }
        if !layout.stack_pointer.is_multiple_of(u64::from(alignment)) {
            return Err(AbiError::MisalignedStackPointer {
                value: layout.stack_pointer,
                alignment,
            });
        }
        if layout.reserved_shadow_space < self.shadow_space {
            return Err(AbiError::InsufficientShadowSpace {
                required: self.shadow_space,
                provided: layout.reserved_shadow_space,
            });
        }
        Ok(())
    }

    /// Number of integer arguments assigned to registers by this simplified model.
    pub fn register_argument_count(&self, argument_count: usize) -> usize {
        argument_count.min(self.integer_argument_registers.len())
    }

    /// Number of remaining integer arguments placed on the stack by this simplified model.
    pub fn stack_argument_count(&self, argument_count: usize) -> usize {
        argument_count.saturating_sub(self.integer_argument_registers.len())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn windows_x64_uses_four_integer_argument_registers_and_shadow_space() {
        assert_eq!(WINDOWS_X64.register_argument_count(6), 4);
        assert_eq!(WINDOWS_X64.stack_argument_count(6), 2);
        assert_eq!(WINDOWS_X64.shadow_space, 32);
    }

    #[test]
    fn aapcs64_uses_eight_integer_argument_registers() {
        assert_eq!(AAPCS64.register_argument_count(10), 8);
        assert_eq!(AAPCS64.stack_argument_count(10), 2);
        assert_eq!(AAPCS64.integer_return_registers, &["X0", "X1"]);
    }

    #[test]
    fn x86_conventions_use_stack_arguments_in_this_model() {
        assert_eq!(X86_CDECL.register_argument_count(3), 0);
        assert_eq!(X86_CDECL.stack_argument_count(3), 3);
        assert_eq!(X86_STDCALL.convention, CallingConvention::X86Stdcall);
    }

    #[test]
    fn windows_x64_rejects_misaligned_stack() {
        let error = WINDOWS_X64
            .validate_stack(StackLayout {
                stack_pointer: 0x1008,
                required_alignment: 16,
                reserved_shadow_space: 32,
            })
            .unwrap_err();
        assert_eq!(
            error,
            AbiError::MisalignedStackPointer {
                value: 0x1008,
                alignment: 16
            }
        );
    }

    #[test]
    fn windows_x64_requires_shadow_space() {
        let error = WINDOWS_X64
            .validate_stack(StackLayout {
                stack_pointer: 0x1000,
                required_alignment: 16,
                reserved_shadow_space: 0,
            })
            .unwrap_err();
        assert_eq!(
            error,
            AbiError::InsufficientShadowSpace {
                required: 32,
                provided: 0
            }
        );
    }

    #[test]
    fn valid_windows_x64_stack_layout_is_accepted() {
        assert!(WINDOWS_X64
            .validate_stack(StackLayout {
                stack_pointer: 0x1000,
                required_alignment: 16,
                reserved_shadow_space: 32,
            })
            .is_ok());
    }

    #[test]
    fn invalid_alignment_is_rejected() {
        assert_eq!(
            AAPCS64.validate_stack(StackLayout {
                stack_pointer: 0x1000,
                required_alignment: 3,
                reserved_shadow_space: 0,
            }),
            Err(AbiError::InvalidAlignment(3))
        );
    }
}
