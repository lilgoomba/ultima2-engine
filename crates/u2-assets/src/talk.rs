//! Talk files (`TLKXnn`, `TLKGnn`). See docs/SPEC.md §6.
//!
//! Each file is a 256-byte core (optionally followed by a 128-byte DOS
//! trailer). It begins with a NUL, then NUL-terminated dialogue strings.
//! Non-zero bytes are stored with bit 7 set: subtract 128 (equivalently,
//! XOR 0x80) to recover ASCII. Rows wrap at 30 columns; a CR (`0x0D`)
//! also ends a row.

use crate::error::Result;
use crate::split_core_trailer;

pub const TALK_CORE_SIZE: usize = 256;
/// Display wrap width used by the original, in characters.
pub const TALK_COLUMNS: usize = 30;

/// One NUL-terminated dialogue recovered from a talk file.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Dialogue {
    /// Decrypted ASCII, with original CR bytes preserved.
    pub text: String,
}

impl Dialogue {
    /// The text split into display rows (CR and the 30-column wrap).
    pub fn rows(&self) -> Vec<String> {
        let mut rows = Vec::new();
        let mut current = String::new();
        for ch in self.text.chars() {
            if ch == '\r' {
                rows.push(std::mem::take(&mut current));
            } else {
                current.push(ch);
                if current.len() == TALK_COLUMNS {
                    rows.push(std::mem::take(&mut current));
                }
            }
        }
        if !current.is_empty() {
            rows.push(current);
        }
        rows
    }
}

/// A decoded talk file: the leading NUL, then the dialogues that follow.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TalkFile {
    pub dialogues: Vec<Dialogue>,
}

impl TalkFile {
    pub fn parse(data: &[u8]) -> Result<Self> {
        let (core, _) = split_core_trailer(data, TALK_CORE_SIZE)?;
        let mut dialogues = Vec::new();
        let mut current = Vec::new();
        let mut started = false;
        for &b in core {
            if b == 0 {
                if started && !current.is_empty() {
                    dialogues.push(Dialogue { text: decode_bytes(&current) });
                    current.clear();
                }
                started = true;
                continue;
            }
            if !started {
                // A file that does not begin with NUL: treat the whole
                // core as one blob split on NULs from here.
                started = true;
            }
            current.push(b);
        }
        if !current.is_empty() {
            dialogues.push(Dialogue { text: decode_bytes(&current) });
        }
        Ok(TalkFile { dialogues })
    }
}

fn decode_bytes(raw: &[u8]) -> String {
    raw.iter().map(|&b| (b.wrapping_sub(128)) as char).collect()
}

/// Decrypt a single stored byte to ASCII (bit 7 cleared by subtracting 128).
pub fn decrypt_byte(b: u8) -> u8 {
    b.wrapping_sub(128)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn encode_text(s: &str) -> Vec<u8> {
        s.bytes().map(|b| b.wrapping_add(128)).collect()
    }

    #[test]
    fn decrypts_msb_ascii_and_splits_on_nul() {
        let mut data = vec![0u8; TALK_CORE_SIZE];
        data[0] = 0x00;
        let hello = encode_text("Hello\rthere");
        data[1..1 + hello.len()].copy_from_slice(&hello);
        data[1 + hello.len()] = 0;
        let second = encode_text("Second");
        let at = 2 + hello.len();
        data[at..at + second.len()].copy_from_slice(&second);
        data[at + second.len()] = 0;

        let f = TalkFile::parse(&data).unwrap();
        assert_eq!(f.dialogues[0].text, "Hello\rthere");
        assert_eq!(f.dialogues[0].rows(), vec!["Hello".to_string(), "there".to_string()]);
        assert_eq!(f.dialogues[1].text, "Second");
    }

    #[test]
    fn wrap_at_thirty_columns() {
        let line = "ABCDEFGHIJABCDEFGHIJABCDEFGHIJXYZ"; // 33 chars
        let d = Dialogue { text: line.into() };
        assert_eq!(d.rows()[0].len(), 30);
        assert_eq!(d.rows()[1], "XYZ");
    }

    #[test]
    fn accepts_optional_trailer() {
        let mut data = vec![0u8; TALK_CORE_SIZE + 128];
        data[TALK_CORE_SIZE] = 0x1A;
        assert_eq!(TalkFile::parse(&data).unwrap().dialogues.len(), 0);
        assert!(TalkFile::parse(&[0u8; 10]).is_err());
    }

    #[test]
    fn decrypt_byte_clears_high_bit() {
        assert_eq!(decrypt_byte(b'A'.wrapping_add(128)), b'A');
        assert_eq!(decrypt_byte(0), 128);
    }
}
