//! Minimal generic block tree used for blocks that are small enough to keep
//! in memory (wars, and later war goals / small metadata). Large sections
//! such as provinces are streamed instead of stored as a tree.

use crate::lexer::{decode_scalar, Lexer, Token};

#[derive(Debug, Clone, Default)]
pub struct Block {
    /// Ordered fields. Keys may repeat (e.g. dated history blocks).
    pub fields: Vec<(String, Value)>,
}

#[derive(Debug, Clone)]
pub enum Value {
    Scalar(String),
    Block(Block),
}

impl Block {
    pub fn get_scalar(&self, key: &str) -> Option<&str> {
        self.fields.iter().rev().find_map(|(k, v)| {
            if k.eq_ignore_ascii_case(key) {
                if let Value::Scalar(s) = v {
                    return Some(s.as_str());
                }
            }
            None
        })
    }

    pub fn get_block(&self, key: &str) -> Option<&Block> {
        self.fields.iter().rev().find_map(|(k, v)| {
            if k.eq_ignore_ascii_case(key) {
                if let Value::Block(b) = v {
                    return Some(b);
                }
            }
            None
        })
    }

    pub fn get_scalar_string(&self, key: &str) -> String {
        self.get_scalar(key).unwrap_or("").to_owned()
    }
}

pub struct TokenCursor<'a> {
    lexer: Lexer<'a>,
    peeked: Option<Token<'a>>,
}

impl<'a> TokenCursor<'a> {
    pub fn new(data: &'a [u8]) -> Self {
        Self {
            lexer: Lexer::new(data),
            peeked: None,
        }
    }

    pub fn next(&mut self) -> Token<'a> {
        match self.peeked.take() {
            Some(t) => t,
            None => self.lexer.next_token(),
        }
    }

    pub fn peek(&mut self) -> Token<'a> {
        if self.peeked.is_none() {
            self.peeked = Some(self.lexer.next_token());
        }
        self.peeked.unwrap()
    }

    /// Skips a value after `=`: a single scalar or a balanced `{ ... }` block.
    pub fn skip_value(&mut self) {
        match self.next() {
            Token::LBrace => {
                let mut depth = 1usize;
                loop {
                    match self.next() {
                        Token::LBrace => depth += 1,
                        Token::RBrace => {
                            depth -= 1;
                            if depth == 0 {
                                break;
                            }
                        }
                        Token::Eof => break,
                        _ => {}
                    }
                }
            }
            Token::Eof => {}
            _ => {}
        }
    }

    /// Parses a block assuming the opening `{` has already been consumed.
    pub fn parse_block(&mut self) -> Block {
        let mut block = Block::default();
        loop {
            match self.next() {
                Token::RBrace | Token::Eof => break,
                Token::Word(key) => {
                    let key = decode_scalar(key);
                    // Some blocks may contain bare values; ignore them.
                    if self.next() != Token::Eq {
                        continue;
                    }
                    let value = match self.next() {
                        Token::Word(v) => Value::Scalar(decode_scalar(v)),
                        Token::LBrace => Value::Block(self.parse_block()),
                        Token::Eq | Token::RBrace => continue,
                        Token::Eof => break,
                    };
                    block.fields.push((key, value));
                }
                // Stray tokens: ignore to stay resilient to minor format quirks.
                _ => {}
            }
        }
        block
    }

    /// Reads the value after `=` for a scalar; skips blocks.
    pub fn read_scalar(&mut self) -> Option<String> {
        match self.next() {
            Token::Word(v) => Some(decode_scalar(v)),
            Token::LBrace => {
                // We started reading a block where a scalar was expected.
                // Consume it and return None.
                let mut depth = 1usize;
                loop {
                    match self.next() {
                        Token::LBrace => depth += 1,
                        Token::RBrace => {
                            depth -= 1;
                            if depth == 0 {
                                break;
                            }
                        }
                        Token::Eof => break,
                        _ => {}
                    }
                }
                None
            }
            _ => None,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_nested_blocks_and_repeated_keys() {
        let src = br#"
            root = {
                name = "Test"
                history = {
                    1836.1.1 = { add_attacker = "AAA" }
                    1837.2.3 = { battle = { name = "X" } }
                }
            }
        "#;
        let mut cur = TokenCursor::new(src);
        assert_eq!(cur.next(), Token::Word(b"root"));
        assert_eq!(cur.next(), Token::Eq);
        assert_eq!(cur.next(), Token::LBrace);
        let block = cur.parse_block();
        assert_eq!(block.get_scalar("name"), Some("Test"));
        let history = block.get_block("history").unwrap();
        assert_eq!(history.fields.len(), 2);
        assert_eq!(history.fields[0].0, "1836.1.1");
    }
}
