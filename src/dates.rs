//! Dates in the words of the interface. The library that reads the clock only
//! has English names.

use crate::i18n::{Locale, t_in, t_with_in};
use jiff::civil::{Date, DateTime};

/// "décembre 2026".
pub fn month(date: Date, locale: Locale) -> String {
    let month = t_in(locale, &format!("month_{}", date.month()));
    format!("{month} {}", date.year())
}

/// "mardi".
pub fn weekday(date: Date, locale: Locale) -> &'static str {
    let day = date.weekday().to_monday_one_offset();
    t_in(locale, &format!("weekday_{day}"))
}

/// The time of today's photos, the day of the others: what is written under one.
pub fn caption(taken: DateTime, today: Date, locale: Locale) -> String {
    if taken.date() == today {
        return time(taken);
    }
    let format = match locale {
        Locale::Fr => "%d/%m/%Y",
        Locale::En => "%-d %b %Y",
    };
    taken.strftime(format).to_string()
}

pub fn time(taken: DateTime) -> String {
    taken.strftime("%H:%M").to_string()
}

/// "512 Mo".
pub fn size(bytes: u64, locale: Locale) -> String {
    const STEP: f64 = 1000.0;
    let mut value = bytes as f64 / STEP;
    let mut unit = "unit_kilo";
    for next in ["unit_mega", "unit_giga"] {
        if value.round() < STEP {
            break;
        }
        (value, unit) = (value / STEP, next);
    }
    // "2.0" for two, "14" for fourteen: as many digits as anyone reads.
    let digits = usize::from(value < 9.95 && unit != "unit_kilo");
    let mut value = format!("{value:.digits$}");
    if locale == Locale::Fr {
        value = value.replace('.', ",");
    }
    t_with_in(locale, unit, &[("value", &value)])
}

/// "3 831" in French, "3,831" in English.
pub fn count(number: usize, locale: Locale) -> String {
    let digits = number.to_string();
    let mark = if locale == Locale::Fr { '\u{a0}' } else { ',' };
    let mut written = String::new();
    for (rank, digit) in digits.chars().enumerate() {
        if rank > 0 && (digits.len() - rank).is_multiple_of(3) {
            written.push(mark);
        }
        written.push(digit);
    }
    written
}

#[cfg(test)]
mod tests {
    use super::*;
    use jiff::civil::date;

    #[test]
    fn dates_are_written_in_both_languages() {
        let day = date(2026, 12, 22);
        assert_eq!(month(day, Locale::Fr), "décembre 2026");
        assert_eq!(month(day, Locale::En), "December 2026");
        assert_eq!(weekday(day, Locale::Fr), "mardi");
        assert_eq!(weekday(date(2026, 12, 27), Locale::En), "Sunday");
        let taken = day.at(14, 7, 33, 0);
        assert_eq!(caption(taken, day, Locale::Fr), "14:07");
        let later = date(2027, 1, 2);
        assert_eq!(caption(taken, later, Locale::Fr), "22/12/2026");
        assert_eq!(caption(taken, later, Locale::En), "22 Dec 2026");
    }

    #[test]
    fn sizes_and_counts_have_the_signs_of_the_language() {
        for (bytes, french, english) in [
            (0, "0 Ko", "0 kB"),
            (147_300, "147 Ko", "147 kB"),
            (999_700, "1,0 Mo", "1.0 MB"),
            (12_600_000, "13 Mo", "13 MB"),
            (2_040_000_000, "2,0 Go", "2.0 GB"),
        ] {
            assert_eq!(size(bytes, Locale::Fr), french);
            assert_eq!(size(bytes, Locale::En), english);
        }
        assert_eq!(count(3_831, Locale::En), "3,831");
        assert_eq!(count(1_234_567, Locale::Fr), "1\u{a0}234\u{a0}567");
        assert_eq!(count(100, Locale::Fr), "100");
    }
}
