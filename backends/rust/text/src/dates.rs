// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! The dates and the times of a language (docs/adr/0158, D4): CLDR's pattern of a length, in the
//! calendar CLDR says the language's region keeps.

use icu_calendar::preferences::CalendarPreferences;
use icu_calendar::types::RataDie;
use icu_calendar::{Date, Iso};
use icu_datetime::fieldsets::{T, YMD};
use icu_datetime::options::{Length as IcuLength, TimePrecision};
use icu_datetime::{DateTimeFormatter, DateTimeFormatterPreferences, NoCalendarFormatter};
use icu_locale::LocaleExpander;
use icu_locale_core::LanguageIdentifier;
use icu_time::{DateTime, Time};

use crate::format::{CivilDate, CivilDateTime};
use crate::plan::{Length, Precision};

const LOADED: &str = "the compiled data holds the patterns of every language";

/// The days of the 400 years after which the Gregorian calendar repeats.
const CYCLE_YEARS: i32 = 400;
const CYCLE_DAYS: i64 = 146_097;

/// 1970-01-01, in days of the calendar's count.
const UNIX_EPOCH: i64 = 719_163;

const DAY: i64 = 86_400;

fn length_of(length: Length) -> IcuLength {
    match length {
        Length::Long => IcuLength::Long,
        Length::Medium => IcuLength::Medium,
        Length::Short => IcuLength::Short,
    }
}

fn precision_of(precision: Precision) -> TimePrecision {
    match precision {
        Precision::Minute => TimePrecision::Minute,
        Precision::Second => TimePrecision::Second,
    }
}

/// What the dates of `language` are written by: its patterns, in the calendar of its region, or of
/// the region CLDR says is likely for a tag that names none (UTS #35 Part 1, "Likely Subtags").
fn preferences(language: &LanguageIdentifier) -> DateTimeFormatterPreferences {
    let mut likely = language.clone();
    LocaleExpander::new_extended().maximize(&mut likely);
    let calendar = CalendarPreferences::from(&likely).resolved_algorithm();
    let mut preferences = DateTimeFormatterPreferences::from(language);
    preferences.calendar_algorithm = Some(calendar);
    preferences
}

pub(crate) fn date_text(language: &LanguageIdentifier, date: &Date<Iso>, length: Length) -> String {
    DateTimeFormatter::try_new(preferences(language), YMD::for_length(length_of(length)))
        .expect(LOADED)
        .format(date)
        .to_string()
}

pub(crate) fn time_text(
    language: &LanguageIdentifier,
    time: &Time,
    length: Length,
    precision: Precision,
) -> String {
    let fields = T::for_length(length_of(length)).with_time_precision(precision_of(precision));
    NoCalendarFormatter::try_new(language.into(), fields)
        .expect(LOADED)
        .format(time)
        .to_string()
}

pub(crate) fn date_time_text(
    language: &LanguageIdentifier,
    moment: &DateTime<Iso>,
    length: Length,
    precision: Precision,
) -> String {
    let fields = YMD::for_length(length_of(length)).with_time(precision_of(precision));
    DateTimeFormatter::try_new(preferences(language), fields)
        .expect(LOADED)
        .format(moment)
        .to_string()
}

/// The day `days` of the calendar's count, where the formatting data's calendars reach it.
fn day(days: i64) -> Option<Date<Iso>> {
    let days = RataDie::new(days);
    let date = Date::from_rata_die(days, Iso);
    (date.to_rata_die() == days).then_some(date)
}

/// The date `civil` names, or `None` for one the calendar does not have or a year past 999999 on
/// either side.
pub(crate) fn date_of(civil: CivilDate) -> Option<Date<Iso>> {
    // ICU4X builds a date of a year of four digits. The calendar repeats, so the day is found in
    // the cycle that begins with the year 2000.
    let within = 2000 + civil.year.rem_euclid(CYCLE_YEARS);
    let cycles = i64::from(civil.year.div_euclid(CYCLE_YEARS) - 2000 / CYCLE_YEARS);
    let found = Date::try_new_iso(within, civil.month, civil.day).ok()?;
    day(found.to_rata_die().to_i64_date() + cycles * CYCLE_DAYS)
}

pub(crate) fn date_time_of(civil: CivilDateTime) -> Option<DateTime<Iso>> {
    Some(DateTime {
        date: date_of(civil.date)?,
        time: Time::try_new(civil.hour, civil.minute, civil.second, 0).ok()?,
    })
}

/// What a wall clock shows at `utc_ms` where it is ahead of UTC by the seconds `utc_offset_at`
/// answers of the instant in seconds.
pub(crate) fn date_time_at(
    utc_ms: i64,
    utc_offset_at: impl Fn(i64) -> Option<i32>,
) -> Option<DateTime<Iso>> {
    let utc = utc_ms.div_euclid(1000);
    let local = utc + i64::from(utc_offset_at(utc)?);
    let second = local.rem_euclid(DAY);
    let part = |count: i64| u8::try_from(count).ok();
    Some(DateTime {
        date: day(UNIX_EPOCH + local.div_euclid(DAY))?,
        time: Time::try_new(
            part(second / 3600)?,
            part(second / 60 % 60)?,
            part(second % 60)?,
            0,
        )
        .ok()?,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn civil(year: i32, month: u8, day: u8) -> CivilDate {
        CivilDate { year, month, day }
    }

    /// The year, the month and the day of a date, and its day of the calendar's count.
    fn fields(date: &Date<Iso>) -> (i32, u8, u8, i64) {
        (
            date.era_year().year,
            date.month().ordinal,
            date.day_of_month().0,
            date.to_rata_die().to_i64_date(),
        )
    }

    #[test]
    fn a_civil_date_is_a_day_of_the_calendar_in_any_year() {
        for (written, days) in [
            (civil(1970, 1, 1), Some(719_163)),
            (civil(2000, 2, 29), Some(730_179)),
            (civil(1, 1, 1), Some(1)),
            (civil(0, 12, 31), Some(0)),
            (civil(-4, 2, 29), Some(-1_767)),
            (civil(12_024, 2, 29), Some(4_391_370)),
            (civil(999_999, 12, 31), Some(365_242_134)),
            (civil(1_000_000, 1, 1), None),
            (civil(i32::MIN, 1, 1), None),
            (civil(i32::MAX, 12, 31), None),
            (civil(1900, 2, 29), None),
            (civil(2026, 13, 1), None),
            (civil(2026, 0, 1), None),
            (civil(2026, 4, 31), None),
        ] {
            let found = date_of(written).map(|date| fields(&date));
            let held = days.map(|days| (written.year, written.month, written.day, days));
            assert_eq!(found, held, "{written:?}");
        }
    }

    #[test]
    fn an_instant_is_what_the_clock_of_its_zone_shows() {
        let shown = |utc_ms: i64, offset: Option<i32>| {
            date_time_at(utc_ms, |_| offset).map(|moment| {
                let (year, month, day, _) = fields(&moment.date);
                let time = moment.time;
                let clock = (
                    time.hour.number(),
                    time.minute.number(),
                    time.second.number(),
                );
                (year, month, day, clock)
            })
        };
        for (utc_ms, offset, held) in [
            (0, Some(0), Some((1970, 1, 1, (0, 0, 0)))),
            (-1, Some(0), Some((1969, 12, 31, (23, 59, 59)))),
            (0, Some(32_400), Some((1970, 1, 1, (9, 0, 0)))),
            (0, Some(-1), Some((1969, 12, 31, (23, 59, 59)))),
            (
                1_798_761_599_999,
                Some(3_600),
                Some((2027, 1, 1, (0, 59, 59))),
            ),
            (0, None, None),
            (i64::MAX, Some(i32::MAX), None),
            (i64::MIN, Some(i32::MIN), None),
        ] {
            assert_eq!(shown(utc_ms, offset), held, "{utc_ms} {offset:?}");
        }
    }

    #[test]
    fn a_date_is_in_the_calendar_of_the_region_the_language_names_or_is_likely_in() {
        use icu_datetime::preferences::CalendarAlgorithm::{Buddhist, Gregory, Persian};
        for (language, calendar) in [
            ("en", Gregory),
            ("th", Buddhist),
            ("th-US", Gregory),
            ("en-TH", Buddhist),
            ("fa", Persian),
            ("ar", Gregory),
            ("und", Gregory),
        ] {
            let tag = LanguageIdentifier::try_from_str(language).expect("a language");
            let chosen = preferences(&tag).calendar_algorithm;
            assert_eq!(chosen, Some(calendar), "{language}");
        }
    }

    #[test]
    fn the_zone_is_asked_of_the_second_the_instant_is_in() {
        let asked = std::cell::Cell::new(None);
        date_time_at(-1, |utc| {
            asked.set(Some(utc));
            Some(0)
        });
        assert_eq!(asked.get(), Some(-1));
    }
}
