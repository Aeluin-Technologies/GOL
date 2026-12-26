//! Flat bounded scanner shared by the compiler and archive reader.

use std::collections::BTreeSet;

use super::{Error, MAX_BYTES, MAX_STATEMENTS};

const MAX_TOKEN: usize = 128;
const MAX_WORDS: usize = 160;

pub(super) fn normalize(mut text: &str) -> Result<String, Error> {
    if text.len() > MAX_BYTES {
        return Err(Error::Limit);
    }
    let mut lines = BTreeSet::new();
    let mut words = Vec::new();
    let mut bytes = 0;
    while !text.is_empty() {
        if let Some(rest) = trivia(text)? {
            text = rest;
        } else if let Some(rest) = text.strip_prefix(';') {
            let line = statement(&words)?;
            bytes += line.len();
            if bytes > MAX_BYTES || lines.len() >= MAX_STATEMENTS {
                return Err(Error::Limit);
            }
            if !lines.insert(line) {
                return Err(Error::Syntax);
            }
            words.clear();
            text = rest;
        } else {
            let (word, rest) = token(text)?;
            if words.len() >= MAX_WORDS || word.len() > MAX_TOKEN {
                return Err(Error::Limit);
            }
            words.push(word);
            text = rest;
        }
    }
    if !words.is_empty() || lines.is_empty() {
        return Err(Error::Syntax);
    }
    Ok(lines.into_iter().collect())
}

fn trivia(text: &str) -> Result<Option<&str>, Error> {
    let trimmed = text.trim_ascii_start();
    if trimmed.len() != text.len() {
        return Ok(Some(trimmed));
    }
    if let Some(line) = text.strip_prefix("//") {
        return Ok(Some(
            line.split_once(['\n', '\r']).map_or("", |(_, rest)| rest),
        ));
    }
    if let Some(block) = text.strip_prefix("/*") {
        return Ok(Some(block.split_once("*/").ok_or(Error::Syntax)?.1));
    }
    Ok(None)
}

fn token(text: &str) -> Result<(&str, &str), Error> {
    let length = if let Some(pin) = text.strip_prefix('"') {
        let end = pin.find('"').ok_or(Error::Syntax)?;
        let version = pin.get(..end).ok_or(Error::Syntax)?;
        if !version.bytes().all(|c| {
            c.is_ascii_alphanumeric() || matches!(c, b'-' | b'.' | b'+')
        }) {
            return Err(Error::Syntax);
        }
        end + 2
    } else if text.starts_with("->") {
        2
    } else if text.starts_with([':', '=']) {
        1
    } else {
        text.bytes()
            .take_while(|c| {
                c.is_ascii_alphanumeric() || matches!(*c, b'.' | b'_')
            })
            .count()
    };
    if length == 0 {
        return Err(Error::Syntax);
    }
    text.split_at_checked(length).ok_or(Error::Syntax)
}

fn statement(words: &[&str]) -> Result<String, Error> {
    let fixed = match words.first().copied() {
        None => return Err(Error::Syntax),
        Some("action") => 12,
        Some("port" | "source") => 10,
        Some(_) => words.len(),
    };
    let (prefix, rest) = words.split_at_checked(fixed).ok_or(Error::Syntax)?;
    let mut line = prefix.join(" ");
    let mut restrictions = rest.chunks(2).collect::<Vec<_>>();
    restrictions.sort_unstable();
    for pair in restrictions {
        let [kind, name] = pair else {
            return Err(Error::Syntax);
        };
        line.push(' ');
        line.push_str(kind);
        line.push(' ');
        line.push_str(name);
    }
    line.push_str(";\n");
    Ok(line)
}
