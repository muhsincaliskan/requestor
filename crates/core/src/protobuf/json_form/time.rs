use crate::calendar::{civil_date, SECONDS_PER_DAY};
use crate::json_tree::JsonNode;

pub(in crate::protobuf) const SECONDS: &str = "seconds";
pub(in crate::protobuf) const NANOS: &str = "nanos";
pub(in crate::protobuf) const FIRST_SECOND: i64 = -62_135_596_800;
pub(in crate::protobuf) const LAST_SECOND: i64 = 253_402_300_799;
const NANOS_PER_SECOND: u64 = 1_000_000_000;
pub(in crate::protobuf) const NANO_DIGITS: usize = 9;
const DIGIT_GROUP: usize = 3;

struct Moment {
    seconds: i64,
    nanos: i64,
}

impl Moment {
    fn of(entries: &[(String, JsonNode)]) -> Self {
        let part = |wanted: &str| {
            entries
                .iter()
                .find(|(name, _)| name == wanted)
                .and_then(|(_, value)| match value {
                    JsonNode::String(text) => text.parse().ok(),
                    JsonNode::Number(number) => number.as_i64(),
                    _ => None,
                })
                .unwrap_or_default()
        };
        Moment {
            seconds: part(SECONDS),
            nanos: part(NANOS),
        }
    }

    fn has_valid_fraction(&self) -> bool {
        self.nanos.unsigned_abs() < NANOS_PER_SECOND
    }

    fn fraction(&self) -> String {
        let digits = format!("{:0NANO_DIGITS$}", self.nanos.unsigned_abs());
        let used = digits.trim_end_matches('0').len();
        match used.next_multiple_of(DIGIT_GROUP) {
            0 => String::new(),
            shown => format!(".{}", &digits[..shown]),
        }
    }
}

pub fn timestamp(entries: Vec<(String, JsonNode)>) -> JsonNode {
    let moment = Moment::of(&entries);
    let representable = (FIRST_SECOND..=LAST_SECOND).contains(&moment.seconds);
    if !representable || !moment.has_valid_fraction() {
        return JsonNode::Object(entries);
    }
    let day_length = SECONDS_PER_DAY as i64;
    let (year, month, day) = civil_date(moment.seconds.div_euclid(day_length));
    let time = moment.seconds.rem_euclid(day_length);
    JsonNode::String(format!(
        "{year:04}-{month:02}-{day:02}T{:02}:{:02}:{:02}{}Z",
        time / 3600,
        time / 60 % 60,
        time % 60,
        moment.fraction()
    ))
}

pub fn duration(entries: Vec<(String, JsonNode)>) -> JsonNode {
    let moment = Moment::of(&entries);
    if !moment.has_valid_fraction() {
        return JsonNode::Object(entries);
    }
    let sign = if moment.seconds < 0 || moment.nanos < 0 {
        "-"
    } else {
        ""
    };
    JsonNode::String(format!(
        "{sign}{}{}s",
        moment.seconds.unsigned_abs(),
        moment.fraction()
    ))
}
