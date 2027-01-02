use std::fmt;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum EmulatorError {
    RomEmpty,
    RomTooLarge { size: usize, max: usize },
    StackOverflow,
    StackUnderflow,
    ProgramCounterOutOfBounds(u16),
    InvalidInstruction(u16),
}

impl fmt::Display for EmulatorError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::RomEmpty => write!(f, "ROM data is empty"),
            Self::RomTooLarge { size, max } => {
                write!(f, "ROM size ({size} bytes) exceeds maximum ({max} bytes)")
            }
            Self::StackOverflow => write!(f, "call stack overflow"),
            Self::StackUnderflow => write!(f, "call stack underflow"),
            Self::ProgramCounterOutOfBounds(pc) => {
                write!(f, "program counter out of bounds: {pc:#06X}")
            }
            Self::InvalidInstruction(opcode) => {
                write!(f, "invalid instruction: {opcode:#06X}")
            }
        }
    }
}

impl std::error::Error for EmulatorError {}
