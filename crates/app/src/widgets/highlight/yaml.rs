use std::ops::Range;

use super::tokens::TokenKind;

const COMMENT_START: char = '#';
const ITEM_MARK: &str = "- ";
const KEY_SEPARATOR: char = ':';
const QUOTES: [char; 2] = ['"', '\''];
const FLOW_OPENERS: [char; 2] = ['{', '['];
const KEYWORDS: [&str; 4] = ["true", "false", "null", "~"];

pub fn tokens(row: &str) -> Vec<(Range<usize>, TokenKind)> {
    let mut found = Vec::new();
    let content = item_start(row);
    let value = match key_end(&row[content..]) {
        Some(length) => content + length + KEY_SEPARATOR.len_utf8(),
        None => content,
    };
    let leading = if value > content || row[..content].trim().is_empty() {
        0
    } else {
        content
    };
    push(&mut found, 0..leading, TokenKind::Punctuation);
    push(&mut found, leading..value, TokenKind::Key);
    let comment = value + comment_start(&row[value..]);
    push(
        &mut found,
        value..comment,
        scalar_kind(&row[value..comment]),
    );
    push(&mut found, comment..row.len(), TokenKind::Comment);
    found
}

fn push(found: &mut Vec<(Range<usize>, TokenKind)>, range: Range<usize>, kind: TokenKind) {
    if !range.is_empty() {
        found.push((range, kind));
    }
}

fn item_start(row: &str) -> usize {
    let mut rest = row.trim_start();
    while let Some(after) = rest.strip_prefix(ITEM_MARK) {
        rest = after.trim_start();
    }
    row.len() - rest.len()
}

fn key_end(text: &str) -> Option<usize> {
    if text.starts_with(COMMENT_START) || text.starts_with(FLOW_OPENERS) {
        return None;
    }
    let searched = closing_quote(text).unwrap_or_default();
    text[searched..]
        .match_indices(KEY_SEPARATOR)
        .map(|(at, _)| searched + at)
        .find(|at| {
            let after = &text[at + KEY_SEPARATOR.len_utf8()..];
            after.is_empty() || after.starts_with(char::is_whitespace)
        })
        .filter(|at| *at < comment_start(text))
}

fn closing_quote(text: &str) -> Option<usize> {
    let quote = text.chars().next().filter(|first| QUOTES.contains(first))?;
    Some(text[1..].find(quote)? + 2)
}

fn comment_start(text: &str) -> usize {
    let mut quote = None;
    let mut previous = ' ';
    for (at, character) in text.char_indices() {
        match quote {
            Some(open) if open == character => quote = None,
            Some(_) => {}
            None if !previous.is_whitespace() => {}
            None if character == COMMENT_START => return at,
            None if QUOTES.contains(&character) => quote = Some(character),
            None => {}
        }
        previous = character;
    }
    text.len()
}

fn scalar_kind(value: &str) -> TokenKind {
    let value = value.trim();
    if KEYWORDS.contains(&value) {
        TokenKind::Keyword
    } else if value.parse::<f64>().is_ok() {
        TokenKind::Number
    } else if value.starts_with(QUOTES) {
        TokenKind::String
    } else {
        TokenKind::Text
    }
}

#[cfg(test)]
mod tests {
    use super::{tokens, TokenKind};

    fn kinds(row: &str) -> Vec<(&str, TokenKind)> {
        tokens(row)
            .into_iter()
            .map(|(range, kind)| (&row[range], kind))
            .collect()
    }

    #[test]
    fn keys_values_and_comments_are_told_apart() {
        assert_eq!(
            kinds("  - name: 12 # count"),
            [
                ("  - name:", TokenKind::Key),
                (" 12 ", TokenKind::Number),
                ("# count", TokenKind::Comment),
            ]
        );
        assert_eq!(kinds("\"200\":"), [("\"200\":", TokenKind::Key)]);
        assert_eq!(kinds("a: 'x # y'")[1], (" 'x # y'", TokenKind::String));
        assert_eq!(kinds("url: http://h/a#b")[1].1, TokenKind::Text);
    }

    #[test]
    fn every_character_is_covered_once() {
        for row in [
            "",
            "   ",
            "- ",
            "a",
            "# şu: bu",
            "ş: ğ",
            "- - a: {b: c}",
            "'x",
            "\":",
        ] {
            let joined: String = kinds(row).into_iter().map(|(text, _)| text).collect();
            assert_eq!(joined, row);
        }
    }
}
