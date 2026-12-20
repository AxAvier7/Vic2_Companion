//! Save file loading: single streaming pass that can extract metadata, wars
//! and (in the next milestone) economy data.

use std::fs;
use std::io;
use std::path::Path;

use crate::lexer::Token;
use crate::model::*;
use crate::value::TokenCursor;
use crate::wars::war_from_block;

pub struct SaveFile {
    data: Vec<u8>,
}

#[derive(Debug, Clone, Copy, Default)]
pub struct ParseOptions {
    pub wars: bool,
    /// Reserved for the economy module (milestone 2).
    pub economy: bool,
}

impl SaveFile {
    pub fn open(path: impl AsRef<Path>) -> io::Result<Self> {
        let data = fs::read(path)?;
        Ok(Self { data })
    }

    pub fn from_bytes(data: Vec<u8>) -> Self {
        Self { data }
    }

    pub fn bytes(&self) -> &[u8] {
        &self.data
    }

    /// Reads only the top-level metadata (`date`, `player`, `start_date`).
    ///
    /// This is much cheaper than [`parse_wars`](Self::parse_wars) when the goal
    /// is just listing saves in a folder before deciding which ones to analyse.
    pub fn parse_metadata(&self) -> SaveMetadata {
        let mut cursor = TokenCursor::new(&self.data);
        let mut meta = SaveMetadata::default();
        let mut depth = 0usize;

        loop {
            match cursor.next() {
                Token::Eof => break,
                Token::LBrace => depth += 1,
                Token::RBrace => depth = depth.saturating_sub(1),
                Token::Eq => {}
                Token::Word(key_bytes) => {
                    if depth != 0 {
                        continue;
                    }
                    let key = crate::lexer::decode_scalar(key_bytes);
                    if cursor.peek() != Token::Eq {
                        continue;
                    }
                    cursor.next(); // consume '='
                    match key.as_str() {
                        "date" => {
                            if let Some(v) = cursor.read_scalar() {
                                if meta.date.is_empty() {
                                    meta.date = v;
                                }
                            }
                        }
                        "player" => {
                            if let Some(v) = cursor.read_scalar() {
                                meta.player = v;
                            }
                        }
                        "start_date" => {
                            if let Some(v) = cursor.read_scalar() {
                                if meta.start_date.is_empty() {
                                    meta.start_date = v;
                                }
                            }
                        }
                        _ => cursor.skip_value(),
                    }
                    if !meta.date.is_empty()
                        && !meta.player.is_empty()
                        && !meta.start_date.is_empty()
                    {
                        break;
                    }
                }
            }
        }
        meta
    }

    /// Parses metadata and (optionally) all wars in a single pass.
    pub fn parse_wars(&self) -> WarReport {
        let mut cursor = TokenCursor::new(&self.data);
        let mut report = WarReport::default();
        let mut seen_date = false;
        let mut seen_start_date = false;

        loop {
            match cursor.next() {
                Token::Eof => break,
                Token::Word(key_bytes) => {
                    let key = crate::lexer::decode_scalar(key_bytes);
                    if cursor.next() != Token::Eq {
                        continue;
                    }
                    match key.as_str() {
                        "date" => {
                            if let Some(v) = cursor.read_scalar() {
                                if !seen_date {
                                    report.metadata.date = v;
                                    seen_date = true;
                                }
                            }
                        }
                        "start_date" => {
                            if let Some(v) = cursor.read_scalar() {
                                if !seen_start_date {
                                    report.metadata.start_date = v;
                                    seen_start_date = true;
                                }
                            }
                        }
                        "player" => {
                            if let Some(v) = cursor.read_scalar() {
                                report.metadata.player = v;
                            }
                        }
                        "active_war" | "previous_war" => {
                            let active = key == "active_war";
                            if cursor.peek() == Token::LBrace {
                                cursor.next();
                                let block = cursor.parse_block();
                                report.wars.push(war_from_block(&block, active));
                            } else {
                                cursor.skip_value();
                            }
                        }
                        _ => cursor.skip_value(),
                    }
                }
                Token::LBrace | Token::RBrace | Token::Eq => {}
            }
        }
        report
    }
}

/// High level result of reading a save file. Right now it only carries the
/// war report; economy data will be added as `Option<EconomyReport>`.
#[derive(Debug, Clone, Default)]
pub struct SaveData {
    pub wars: WarReport,
}

impl SaveData {
    pub fn load(path: impl AsRef<Path>) -> io::Result<Self> {
        let file = SaveFile::open(path)?;
        Ok(Self {
            wars: file.parse_wars(),
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_only_top_level_metadata_and_stops_early() {
        let data = br#"
            date="1849.4.7"
            player="MUS"
            flags=
            {
                date="9999.1.1"
                player="FRA"
            }
            something=
            {
                start_date="1900.1.1"
            }
            start_date="1836.1.1"
            history=
            {
                date="1850.1.1"
            }
        "#;
        let meta = SaveFile::from_bytes(data.to_vec()).parse_metadata();
        assert_eq!(meta.date, "1849.4.7");
        assert_eq!(meta.player, "MUS");
        assert_eq!(meta.start_date, "1836.1.1");
    }

    #[test]
    fn metadata_defaults_when_missing() {
        let meta = SaveFile::from_bytes(b"alpha=1\nbeta={ x=2 }\n".to_vec()).parse_metadata();
        assert!(meta.date.is_empty());
        assert!(meta.player.is_empty());
        assert!(meta.start_date.is_empty());
    }
}
