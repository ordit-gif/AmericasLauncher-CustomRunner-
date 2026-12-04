#![allow(dead_code)] // Public API is an isolated prototype, not wired into the launcher.

//! Experimental interpreter for the tiny instruction subset understood by decoder.
//! This is a deterministic test harness, not an Xbox CPU or production x86-64 runtime.

use crate::decoder::{decode_one, DecodeError, InstructionKind};

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ExecutionError {
    Decode(DecodeError),
    InstructionPointerOutOfBounds,
    InvalidBranchTarget,
    StackOverflow,
    StackUnderflow,
    StepLimitExceeded,
    Breakpoint,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StopReason {
    Returned,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ExecutionResult {
    pub registers: [u64; 16],
    pub instruction_pointer: usize,
    pub steps: usize,
    pub stop_reason: StopReason,
}

/// Execute a bounded byte slice using a deliberately small x86-64 subset.
/// The stack is an isolated Rust vector; no host memory or native code is touched.
pub fn execute(
    code: &[u8],
    max_steps: usize,
    max_stack_words: usize,
) -> Result<ExecutionResult, ExecutionError> {
    let mut registers = [0u64; 16];
    let mut stack: Vec<u64> = Vec::new();
    let mut ip = 0usize;

    for steps in 0..max_steps {
        let bytes = code
            .get(ip..)
            .ok_or(ExecutionError::InstructionPointerOutOfBounds)?;
        let instruction = decode_one(bytes).map_err(ExecutionError::Decode)?;
        let next_ip = ip
            .checked_add(usize::from(instruction.length))
            .ok_or(ExecutionError::InvalidBranchTarget)?;

        match instruction.kind {
            InstructionKind::Nop => ip = next_ip,
            InstructionKind::MoveRegisterImmediate { register, value } => {
                registers[usize::from(register)] = value;
                ip = next_ip;
            }
            InstructionKind::PushRegister { register } => {
                if stack.len() >= max_stack_words {
                    return Err(ExecutionError::StackOverflow);
                }
                stack.push(registers[usize::from(register)]);
                ip = next_ip;
            }
            InstructionKind::PopRegister { register } => {
                registers[usize::from(register)] = stack
                    .pop()
                    .ok_or(ExecutionError::StackUnderflow)?;
                ip = next_ip;
            }
            InstructionKind::CallRelative { displacement } => {
                let target = branch_target(next_ip, displacement, code.len())?;
                if stack.len() >= max_stack_words {
                    return Err(ExecutionError::StackOverflow);
                }
                stack.push(
                    u64::try_from(next_ip).map_err(|_| ExecutionError::InvalidBranchTarget)?,
                );
                ip = target;
            }
            InstructionKind::JumpRelative { displacement, .. } => {
                ip = branch_target(next_ip, displacement, code.len())?;
            }
            InstructionKind::Return => {
                if let Some(return_ip) = stack.pop() {
                    ip = usize::try_from(return_ip)
                        .map_err(|_| ExecutionError::InvalidBranchTarget)?;
                    if ip > code.len() {
                        return Err(ExecutionError::InvalidBranchTarget);
                    }
                } else {
                    return Ok(ExecutionResult {
                        registers,
                        instruction_pointer: ip,
                        steps: steps + 1,
                        stop_reason: StopReason::Returned,
                    });
                }
            }
            InstructionKind::Breakpoint => return Err(ExecutionError::Breakpoint),
        }
    }
    Err(ExecutionError::StepLimitExceeded)
}

fn branch_target(
    next_ip: usize,
    displacement: i32,
    code_len: usize,
) -> Result<usize, ExecutionError> {
    let target = next_ip
        .checked_add_signed(displacement as isize)
        .ok_or(ExecutionError::InvalidBranchTarget)?;
    if target >= code_len {
        return Err(ExecutionError::InvalidBranchTarget);
    }
    Ok(target)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn moves_extended_register_and_returns() {
        let result = execute(&[0x49, 0xb8, 0x2a, 0, 0, 0, 0, 0, 0, 0, 0xc3], 4, 8).unwrap();
        assert_eq!(result.registers[8], 42);
        assert_eq!(result.steps, 2);
    }

    #[test]
    fn push_pop_round_trip() {
        let code = [0x48, 0xb8, 7, 0, 0, 0, 0, 0, 0, 0, 0x50, 0x5b, 0xc3];
        let result = execute(&code, 5, 4).unwrap();
        assert_eq!(result.registers[3], 7);
    }

    #[test]
    fn relative_call_and_return() {
        // call +1; ret; mov rax, 9; ret
        let code = [
            0xe8, 1, 0, 0, 0, 0xc3, 0x48, 0xb8, 9, 0, 0, 0, 0, 0, 0, 0, 0xc3,
        ];
        let result = execute(&code, 8, 4).unwrap();
        assert_eq!(result.registers[0], 9);
    }

    #[test]
    fn rejects_unbounded_or_invalid_execution() {
        assert_eq!(
            execute(&[0xeb, 0xfe], 3, 4),
            Err(ExecutionError::StepLimitExceeded)
        );
        assert_eq!(
            execute(&[0x58, 0xc3], 3, 4),
            Err(ExecutionError::StackUnderflow)
        );
        assert_eq!(execute(&[0xcc], 3, 4), Err(ExecutionError::Breakpoint));
        assert_eq!(
            execute(&[0x90], 0, 4),
            Err(ExecutionError::StepLimitExceeded)
        );
    }
}
