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

    #[allow(clippy::should_implement_trait)]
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
    ///
    /// Anonymous child blocks (for example the entries in
    /// `employees = { { province_pop_id = { ... } count = 36 } ... }`) are
    /// stored with an empty key so callers can still walk them. Braces and
    /// bare values (lists such as `expenses = { 1 2 3 }`) are skipped without
    /// swallowing tokens from the surrounding block.
    pub fn parse_block(&mut self) -> Block {
        let mut block = Block::default();
        loop {
            match self.next() {
                Token::RBrace | Token::Eof => break,
                Token::Word(key) => {
                    let key = decode_scalar(key);
                    if self.peek() != Token::Eq {
                        continue;
                    }
                    self.next(); // consume '='
                    let value = match self.next() {
                        Token::Word(v) => Value::Scalar(decode_scalar(v)),
                        Token::LBrace => Value::Block(self.parse_block()),
                        Token::RBrace | Token::Eof => break,
                        Token::Eq => continue,
                    };
                    block.fields.push((key, value));
                }
                Token::LBrace => {
                    let child = self.parse_block();
                    block.fields.push((String::new(), Value::Block(child)));
                }
                Token::Eq => {}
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

    #[test]
    fn parses_anonymous_blocks_and_bare_lists() {
        let src = br#"
            building = {
                building = "factory"
                expenses = { 1.0 2.0 3.0 }
                employment = {
                    state_province_id = 5
                    employees = {
                        {
                            province_pop_id = { province_id = 5 index = 0 type = 8 }
                            count = 2910
                        }
                        {
                            province_pop_id = { province_id = 5 index = 1 type = 8 }
                            count = 140
                        }
                    }
                }
                pops_paychecks = 12.5
            }
        "#;
        let mut cur = TokenCursor::new(src);
        // consume `building = {`
        assert_eq!(cur.next(), Token::Word(b"building"));
        assert_eq!(cur.next(), Token::Eq);
        assert_eq!(cur.next(), Token::LBrace);
        let block = cur.parse_block();
        assert_eq!(block.get_scalar("building"), Some("factory"));
        assert_eq!(block.get_scalar("pops_paychecks"), Some("12.5"));
        let employment = block.get_block("employment").unwrap();
        assert_eq!(employment.get_scalar("state_province_id"), Some("5"));
        let employees = employment.get_block("employees").unwrap();
        let entries: Vec<&Block> = employees
            .fields
            .iter()
            .filter_map(|(k, v)| {
                if k.is_empty() {
                    if let Value::Block(b) = v {
                        return Some(b);
                    }
                }
                None
            })
            .collect();
        assert_eq!(entries.len(), 2);
        assert_eq!(entries[0].get_scalar("count"), Some("2910"));
        assert_eq!(entries[1].get_scalar("count"), Some("140"));
        let pop_id = entries[0].get_block("province_pop_id").unwrap();
        assert_eq!(pop_id.get_scalar("type"), Some("8"));
    }
}
