use crate::calendar::{days_of, SECONDS_PER_DAY};
use crate::json_tree::JsonNode;
use crate::protobuf::error::EncodeProblem;
use crate::protobuf::json_form::time::{FIRST_SECOND, LAST_SECOND, NANOS, NANO_DIGITS, SECONDS};

const TIMESTAMP: &str = "a time such as \"2027-01-31T09:30:00Z\"";
const DURATION: &str = "a duration such as \"1.5s\"";
const DURATION_UNIT: char = 's';
const DATE_TIME_LENGTH: usize = 19;
const DATE_TIME_MARKS: [(usize, u8); 5] =
    [(4, b'-'), (7, b'-'), (10, b'T'), (13, b':'), (16, b':')];
const UTC: &str = "Z";

pub fn timestamp(text: &str) -> Result<JsonNode, EncodeProblem> {
    instant(text)
        .filter(|(seconds, _)| (FIRST_SECOND..=LAST_SECOND).contains(seconds))
        .map(|(seconds, nanos)| parts(seconds, nanos))
        .ok_or(EncodeProblem::Expected(TIMESTAMP))
}

pub fn duration(text: &str) -> Result<JsonNode, EncodeProblem> {
    span(text).ok_or(EncodeProblem::Expected(DURATION))
}

fn parts(seconds: i64, nanos: i64) -> JsonNode {
    let entries = [(SECONDS, seconds), (NANOS, nanos)]
        .into_iter()
        .filter(|(_, amount)| *amount != 0)
        .map(|(name, amount)| (name.to_string(), JsonNode::Number(amount.into())))
        .collect();
    JsonNode::Object(entries)
}

fn instant(text: &str) -> Option<(i64, i64)> {
    let (date_time, rest) = text.split_at_checked(DATE_TIME_LENGTH)?;
    let marked = DATE_TIME_MARKS
        .iter()
        .all(|(position, mark)| date_time.as_bytes()[*position] == *mark);
    if !marked {
        return None;
    }
    let part = |start: usize, length: usize| digits(date_time.get(start..start + length)?);
    let day = days_of(part(0, 4)?, part(5, 2)? as u64, part(8, 2)? as u64)?;
    let time = clock_seconds(part(11, 2)?, part(14, 2)?, part(17, 2)?)?;
    let zone_start = rest.find(['Z', '+', '-'])?;
    let (fraction, zone) = rest.split_at(zone_start);
    let seconds = day * SECONDS_PER_DAY as i64 + time - zone_seconds(zone)?;
    let nanos = match fraction {
        "" => 0,
        _ => nanos(fraction.strip_prefix('.')?)?,
    };
    Some((seconds, nanos))
}

fn clock_seconds(hours: i64, minutes: i64, seconds: i64) -> Option<i64> {
    (hours < 24 && minutes < 60 && seconds < 60).then_some(hours * 3600 + minutes * 60 + seconds)
}

fn zone_seconds(zone: &str) -> Option<i64> {
    if zone == UTC {
        return Some(0);
    }
    let (sign, clock) = zone.split_at_checked(1)?;
    let (hours, minutes) = clock.split_once(':')?;
    let offset = clock_seconds(digits(hours)?, digits(minutes)?, 0)?;
    Some(if sign == "-" { -offset } else { offset })
}

fn span(text: &str) -> Option<JsonNode> {
    let amount = text.strip_suffix(DURATION_UNIT)?;
    let (sign, amount) = match amount.strip_prefix('-') {
        Some(rest) => (-1, rest),
        None => (1, amount),
    };
    let (seconds, fraction) = match amount.split_once('.') {
        Some((seconds, fraction)) => (seconds, nanos(fraction)?),
        None => (amount, 0),
    };
    Some(parts(sign * digits(seconds)?, sign * fraction))
}

fn nanos(fraction: &str) -> Option<i64> {
    let missing = NANO_DIGITS.checked_sub(fraction.len())?;
    Some(digits(fraction)? * 10_i64.pow(missing as u32))
}

fn digits(text: &str) -> Option<i64> {
    let only_digits = text.bytes().all(|byte| byte.is_ascii_digit());
    text.parse().ok().filter(|_| only_digits)
}
