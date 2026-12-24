//! Zero-copy tokenizer for Paradox Clausewitz / Victoria II save files.
//!
//! The tokenizer works over the raw bytes of the file. It understands:
//! - `{` and `}` blocks
//! - `=` assignments
//! - double quoted strings
//! - `#` comments until end of line
//! - UTF-8 BOM (and skips a UTF-16 BOM error clearly)
//!
//! Scalar values are returned as byte slices; use [`decode_scalar`] to turn
//! them into `String` (UTF-8 first, Windows-1252 fallback for old saves).

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Token<'a> {
    Word(&'a [u8]),
    LBrace,
    RBrace,
    Eq,
    Eof,
}

impl<'a> Token<'a> {
    pub fn as_bytes(self) -> Option<&'a [u8]> {
        match self {
            Token::Word(w) => Some(w),
            _ => None,
        }
    }

    pub fn is_word(self, expected: &str) -> bool {
        match self {
            Token::Word(w) => w.eq_ignore_ascii_case(expected.as_bytes()),
            _ => false,
        }
    }
}

pub struct Lexer<'a> {
    data: &'a [u8],
    pos: usize,
}

impl<'a> Lexer<'a> {
    pub fn new(data: &'a [u8]) -> Self {
        let mut pos = 0;
        // UTF-8 BOM
        if data.starts_with(&[0xEF, 0xBB, 0xBF]) {
            pos = 3;
        }
        Self { data, pos }
    }

    #[inline]
    fn peek(&self) -> Option<u8> {
        self.data.get(self.pos).copied()
    }

    fn skip_trivia(&mut self) {
        loop {
            match self.peek() {
                Some(b) if b.is_ascii_whitespace() => self.pos += 1,
                Some(b'#') => {
                    while let Some(b) = self.peek() {
                        self.pos += 1;
                        if b == b'\n' {
                            break;
                        }
                    }
                }
                _ => break,
            }
        }
    }

    pub fn next_token(&mut self) -> Token<'a> {
        self.skip_trivia();
        let Some(b) = self.peek() else {
            return Token::Eof;
        };
        match b {
            b'{' => {
                self.pos += 1;
                Token::LBrace
            }
            b'}' => {
                self.pos += 1;
                Token::RBrace
            }
            b'=' => {
                self.pos += 1;
                Token::Eq
            }
            b'"' => {
                self.pos += 1;
                let start = self.pos;
                while let Some(c) = self.peek() {
                    if c == b'"' {
                        let end = self.pos;
                        self.pos += 1;
                        return Token::Word(&self.data[start..end]);
                    }
                    // Skip escaped characters inside strings (\" or \\)
                    if c == b'\\' {
                        self.pos += 1;
                        if self.peek().is_some() {
                            self.pos += 1;
                        }
                    } else {
                        self.pos += 1;
                    }
                }
                // Unterminated string: take the rest of the file.
                Token::Word(&self.data[start..self.pos])
            }
            _ => {
                let start = self.pos;
                while let Some(c) = self.peek() {
                    if c.is_ascii_whitespace() || matches!(c, b'{' | b'}' | b'=' | b'#' | b'"') {
                        break;
                    }
                    self.pos += 1;
                }
                if self.pos == start {
                    // Safety valve: unknown byte, consume it so we never loop.
                    self.pos += 1;
                }
                Token::Word(&self.data[start..self.pos])
            }
        }
    }
}

/// Decodes a raw scalar from a save file: UTF-8 when valid, otherwise
/// Windows-1252 (superset of ISO-8859-1, which is what the game writes).
pub fn decode_scalar(bytes: &[u8]) -> String {
    match std::str::from_utf8(bytes) {
        Ok(s) => s.to_owned(),
        Err(_) => bytes.iter().map(|&b| cp1252_char(b)).collect(),
    }
}

fn cp1252_char(b: u8) -> char {
    const MAP: [char; 32] = [
        '\u{20AC}', '\u{0081}', '\u{201A}', '\u{0192}', '\u{201E}', '\u{2026}', '\u{2020}',
        '\u{2021}', '\u{02C6}', '\u{2030}', '\u{0160}', '\u{2039}', '\u{0152}', '\u{008D}',
        '\u{017D}', '\u{008F}', '\u{0090}', '\u{2018}', '\u{2019}', '\u{201C}', '\u{201D}',
        '\u{2022}', '\u{2013}', '\u{2014}', '\u{02DC}', '\u{2122}', '\u{0161}', '\u{203A}',
        '\u{0153}', '\u{009D}', '\u{017E}', '\u{0178}',
    ];
    match b {
        0x80..=0x9F => MAP[(b - 0x80) as usize],
        _ => b as char,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn words(input: &str) -> Vec<String> {
        let mut lex = Lexer::new(input.as_bytes());
        let mut out = Vec::new();
        loop {
            match lex.next_token() {
                Token::Word(w) => out.push(decode_scalar(w)),
                Token::Eof => break,
                Token::LBrace => out.push("{".into()),
                Token::RBrace => out.push("}".into()),
                Token::Eq => out.push("=".into()),
            }
        }
        out
    }

    #[test]
    fn tokenizes_basic_clausewitz() {
        let src = r#"
            # comment
            date="1841.9.1"
            previous_war=
            {
                name="War of {braces}"
                history={ 1836.3.3={ add_attacker="BRZ" } }
            }
        "#;
        let w = words(src);
        assert_eq!(
            w,
            vec![
                "date",
                "=",
                "1841.9.1",
                "previous_war",
                "=",
                "{",
                "name",
                "=",
                "War of {braces}",
                "history",
                "=",
                "{",
                "1836.3.3",
                "=",
                "{",
                "add_attacker",
                "=",
                "BRZ",
                "}",
                "}",
                "}"
            ]
        );
    }

    #[test]
    fn decodes_cp1252_fallback() {
        // 0xE9 in cp1252 is é
        assert_eq!(decode_scalar(&[b'T', 0xE9, b'n', b'i', b's']), "Ténis");
    }
}
