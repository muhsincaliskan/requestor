pub const SECONDS_PER_DAY: u64 = 24 * 60 * 60;

pub fn civil_date(days: i64) -> (i64, u64, u64) {
    let shifted = days + 719_468;
    let era = shifted.div_euclid(146_097);
    let day_of_era = shifted.rem_euclid(146_097) as u64;
    let year_of_era =
        (day_of_era - day_of_era / 1460 + day_of_era / 36_524 - day_of_era / 146_096) / 365;
    let day_of_year = day_of_era - (365 * year_of_era + year_of_era / 4 - year_of_era / 100);
    let month_index = (5 * day_of_year + 2) / 153;
    let day = day_of_year - (153 * month_index + 2) / 5 + 1;
    let month = if month_index < 10 {
        month_index + 3
    } else {
        month_index - 9
    };
    let year = year_of_era as i64 + era * 400 + i64::from(month <= 2);
    (year, month, day)
}

pub fn days_of(year: i64, month: u64, day: u64) -> Option<i64> {
    let counted_year = year - i64::from(month <= 2);
    let era = counted_year.div_euclid(400);
    let year_of_era = counted_year.rem_euclid(400);
    let month_index = (month as i64 + 9) % 12;
    let day_of_year = (153 * month_index + 2) / 5 + day as i64 - 1;
    let day_of_era = year_of_era * 365 + year_of_era / 4 - year_of_era / 100 + day_of_year;
    let days = era * 146_097 + day_of_era - 719_468;
    (civil_date(days) == (year, month, day)).then_some(days)
}

#[cfg(test)]
mod tests {
    use super::{civil_date, days_of};

    #[test]
    fn dates_follow_the_civil_calendar() {
        assert_eq!(civil_date(-1), (1969, 12, 31));
        assert_eq!(civil_date(0), (1970, 1, 1));
        assert_eq!(civil_date(19_723), (2024, 1, 1));
        assert_eq!(civil_date(20_416), (2025, 11, 24));
    }

    #[test]
    fn days_are_counted_back_from_real_dates_only() {
        for days in (-800_000..800_000).step_by(37) {
            let (year, month, day) = civil_date(days);
            assert_eq!(days_of(year, month, day), Some(days));
        }
        assert_eq!(days_of(2025, 2, 29), None);
        assert_eq!(days_of(2025, 13, 1), None);
        assert_eq!(days_of(2025, 0, 1), None);
    }
}
