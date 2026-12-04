//! Bounded, read-only decoder for a deliberately small x86-64 instruction subset.
//! This parses bytes only; it never executes guest instructions.

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum InstructionKind {
    Nop,
    Return,
    Breakpoint,
    CallRelative { displacement: i32 },
    JumpRelative { displacement: i32, width: u8 },
    PushRegister { register: u8 },
    PopRegister { register: u8 },
    MoveRegisterImmediate { register: u8, value: u64 },
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DecodedInstruction {
    pub length: u8,
    pub bytes: Vec<u8>,
    pub kind: InstructionKind,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DecodeError {
    EmptyInput,
    InstructionTooLong,
    TruncatedInstruction,
    UnsupportedOpcode,
    InvalidPrefixSequence,
}

pub fn decode_one(input: &[u8]) -> Result<DecodedInstruction, DecodeError> {
    if input.is_empty() {
        return Err(DecodeError::EmptyInput);
    }
    let mut cursor = 0usize;
    let mut rex = 0u8;
    while cursor < input.len() && cursor < 15 {
        let byte = input[cursor];
        if (0x40..=0x4f).contains(&byte) {
            if rex != 0 {
                return Err(DecodeError::InvalidPrefixSequence);
            }
            rex = byte;
            cursor += 1;
        } else if matches!(
            byte,
            0x66 | 0x67 | 0xf0 | 0xf2 | 0xf3 | 0x2e | 0x36 | 0x3e | 0x26 | 0x64 | 0x65
        ) {
            return Err(DecodeError::UnsupportedOpcode);
        } else {
            break;
        }
    }
    if cursor >= 15 {
        return Err(DecodeError::InstructionTooLong);
    }
    let opcode = *input.get(cursor).ok_or(DecodeError::TruncatedInstruction)?;
    cursor += 1;
    let kind = match opcode {
        0x90 if rex == 0 => InstructionKind::Nop,
        0xc3 if rex == 0 => InstructionKind::Return,
        0xcc if rex == 0 => InstructionKind::Breakpoint,
        0xe8 if rex == 0 => InstructionKind::CallRelative {
            displacement: i32::from_le_bytes(take::<4>(input, &mut cursor)?),
        },
        0xe9 if rex == 0 => InstructionKind::JumpRelative {
            displacement: i32::from_le_bytes(take::<4>(input, &mut cursor)?),
            width: 32,
        },
        0xeb if rex == 0 => InstructionKind::JumpRelative {
            displacement: i32::from(take::<1>(input, &mut cursor)?[0] as i8),
            width: 8,
        },
        0x50..=0x57 => InstructionKind::PushRegister {
            register: opcode - 0x50 + ((rex & 1) << 3),
        },
        0x58..=0x5f => InstructionKind::PopRegister {
            register: opcode - 0x58 + ((rex & 1) << 3),
        },
        0xb8..=0xbf if rex & 8 != 0 => InstructionKind::MoveRegisterImmediate {
            register: opcode - 0xb8 + ((rex & 1) << 3),
            value: u64::from_le_bytes(take::<8>(input, &mut cursor)?),
        },
        _ => return Err(DecodeError::UnsupportedOpcode),
    };
    if cursor > 15 {
        return Err(DecodeError::InstructionTooLong);
    }
    Ok(DecodedInstruction {
        length: cursor as u8,
        bytes: input[..cursor].to_vec(),
        kind,
    })
}

fn take<const N: usize>(input: &[u8], cursor: &mut usize) -> Result<[u8; N], DecodeError> {
    let end = cursor
        .checked_add(N)
        .ok_or(DecodeError::TruncatedInstruction)?;
    if end > input.len() {
        return Err(DecodeError::TruncatedInstruction);
    }
    let value = input[*cursor..end].try_into().expect("fixed-size slice");
    *cursor = end;
    Ok(value)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn simple_opcodes() {
        assert_eq!(decode_one(&[0x90]).unwrap().kind, InstructionKind::Nop);
        assert_eq!(decode_one(&[0xc3]).unwrap().kind, InstructionKind::Return);
        assert_eq!(
            decode_one(&[0xcc]).unwrap().kind,
            InstructionKind::Breakpoint
        );
    }

    #[test]
    fn relative_branches() {
        assert_eq!(
            decode_one(&[0xe8, 1, 0, 0, 0]).unwrap().kind,
            InstructionKind::CallRelative { displacement: 1 }
        );
        assert_eq!(
            decode_one(&[0xeb, 0xfe]).unwrap().kind,
            InstructionKind::JumpRelative {
                displacement: -2,
                width: 8
            }
        );
    }

    #[test]
    fn register_and_immediate() {
        assert_eq!(
            decode_one(&[0x50]).unwrap().kind,
            InstructionKind::PushRegister { register: 0 }
        );
        assert_eq!(
            decode_one(&[0x5f]).unwrap().kind,
            InstructionKind::PopRegister { register: 7 }
        );
        assert_eq!(
            decode_one(&[0x41, 0x50]).unwrap().kind,
            InstructionKind::PushRegister { register: 8 }
        );
        assert_eq!(
            decode_one(&[0x41, 0x5f]).unwrap().kind,
            InstructionKind::PopRegister { register: 15 }
        );
        assert_eq!(
            decode_one(&[0x49, 0xb8, 1, 0, 0, 0, 0, 0, 0, 0])
                .unwrap()
                .kind,
            InstructionKind::MoveRegisterImmediate {
                register: 8,
                value: 1
            }
        );
    }

    #[test]
    fn errors_are_explicit() {
        assert_eq!(decode_one(&[]), Err(DecodeError::EmptyInput));
        assert_eq!(
            decode_one(&[0xe8, 1]),
            Err(DecodeError::TruncatedInstruction)
        );
        assert_eq!(
            decode_one(&[0x0f, 0x05]),
            Err(DecodeError::UnsupportedOpcode)
        );
        assert_eq!(
            decode_one(&[0x48, 0x49, 0x90]),
            Err(DecodeError::InvalidPrefixSequence)
        );
        // Repeated REX prefixes are rejected as an invalid prefix sequence
        // before the architectural 15-byte instruction limit is reached.
        assert_eq!(
            decode_one(&[0x40; 15]),
            Err(DecodeError::InvalidPrefixSequence)
        );
    }

    #[test]
    fn consumes_one_instruction_only() {
        let d = decode_one(&[0x90, 0xc3]).unwrap();
        assert_eq!(d.length, 1);
        assert_eq!(d.bytes, vec![0x90]);
    }
}
