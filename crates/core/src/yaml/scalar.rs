use std::borrow::Cow;

use saphyr_parser::{ScalarStyle, Tag};
use serde_json::{Number, Value};

const STRING_TAG: &str = "str";
const HEXADECIMAL_PREFIX: &str = "0x";
const OCTAL_PREFIX: &str = "0o";
const HEXADECIMAL_RADIX: u32 = 16;
const OCTAL_RADIX: u32 = 8;

pub struct Scalar<'input> {
    pub text: Cow<'input, str>,
    pub style: ScalarStyle,
    pub tag: Option<Cow<'input, Tag>>,
}

impl Scalar<'_> {
    pub fn to_value(&self) -> Value {
        if !self.is_plain() || self.is_tagged_as_string() {
            return Value::String(self.text.to_string());
        }
        match self.text.as_ref() {
            "" | "~" | "null" | "Null" | "NULL" => Value::Null,
            "true" | "True" | "TRUE" => Value::Bool(true),
            "false" | "False" | "FALSE" => Value::Bool(false),
            text => number(text).map_or_else(|| Value::String(text.to_string()), Value::Number),
        }
    }

    pub fn is_plain(&self) -> bool {
        self.style == ScalarStyle::Plain
    }

    fn is_tagged_as_string(&self) -> bool {
        self.tag
            .as_ref()
            .is_some_and(|tag| tag.is_yaml_core_schema() && tag.suffix == STRING_TAG)
    }
}

fn number(text: &str) -> Option<Number> {
    if let Some(digits) = text.strip_prefix(HEXADECIMAL_PREFIX) {
        return radix_number(digits, HEXADECIMAL_RADIX);
    }
    if let Some(digits) = text.strip_prefix(OCTAL_PREFIX) {
        return radix_number(digits, OCTAL_RADIX);
    }
    let looks_numeric = text.contains(|character: char| character.is_ascii_digit())
        && text
            .chars()
            .all(|character| character.is_ascii_digit() || "+-.eE".contains(character));
    if !looks_numeric {
        return None;
    }
    if let Ok(integer) = text.parse::<i64>() {
        return Some(integer.into());
    }
    if let Ok(integer) = text.parse::<u64>() {
        return Some(integer.into());
    }
    text.parse().ok().and_then(Number::from_f64)
}

fn radix_number(digits: &str, radix: u32) -> Option<Number> {
    let is_plain = digits.chars().all(|digit| digit.is_digit(radix));
    is_plain
        .then(|| u64::from_str_radix(digits, radix).ok())
        .flatten()
        .map(Number::from)
}
