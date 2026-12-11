const MONTHS: [&str; 12] = [
    "January",
    "February",
    "March",
    "April",
    "May",
    "June",
    "July",
    "August",
    "September",
    "October",
    "November",
    "December",
];

const WEEKDAYS: [&str; 7] = [
    "Monday",
    "Tuesday",
    "Wednesday",
    "Thursday",
    "Friday",
    "Saturday",
    "Sunday",
];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Moment {
    year: i32,
    month: u32,
    day: u32,
    hour: u32,
    minute: u32,
    second: u32,
}

#[derive(Debug, PartialEq, Eq)]
pub(crate) enum Formatted {
    Text(String),
    NeedsNames,
}

impl Moment {
    pub(crate) fn parse(value: &str) -> Option<Self> {
        let value = value.trim();
        let (date, time) = match value.split_once(['T', 't']) {
            Some((date, time)) => (date, Some(time)),
            None => (value, None),
        };
        let mut parts = date.splitn(3, '-');
        let year = number(parts.next()?, 4, 4)?;
        let month = number(parts.next()?, 2, 2)?;
        let day = number(parts.next()?, 2, 2)?;
        let year = i32::try_from(year).ok()?;
        if !(1..=12).contains(&month) || day == 0 || day > days_in_month(year, month) {
            return None;
        }
        let (hour, minute, second) = match time {
            Some(time) => clock(time)?,
            None => (0, 0, 0),
        };
        Some(Self {
            year,
            month,
            day,
            hour,
            minute,
            second,
        })
    }

    pub(crate) fn format(self, picture: &str, english: bool) -> Formatted {
        let mut out = String::new();
        let characters: Vec<char> = picture.chars().collect();
        let mut at = 0;
        while let Some(&character) = characters.get(at) {
            if character == '\'' {
                let close = characters
                    .get(at + 1..)
                    .and_then(|rest| rest.iter().position(|&next| next == '\''))
                    .map_or(characters.len(), |offset| at + 1 + offset);
                out.extend(characters.get(at + 1..close).unwrap_or_default());
                at = close.saturating_add(1);
                continue;
            }
            let rest = characters.get(at..).unwrap_or_default();
            if let Some(marker) = am_pm(rest) {
                if !english {
                    return Formatted::NeedsNames;
                }
                out.push_str(if self.hour < 12 { "AM" } else { "PM" });
                at += marker;
                continue;
            }
            let run = if is_pattern(character) {
                run_length(rest, character)
            } else {
                1
            };
            let piece = match character {
                'd' | 'D' => match run {
                    1 => Some(self.day.to_string()),
                    2 => Some(format!("{:02}", self.day)),
                    3 if english => Some(abbreviated(self.weekday_name())),
                    3 => return Formatted::NeedsNames,
                    _ if english => Some(self.weekday_name().to_string()),
                    _ => return Formatted::NeedsNames,
                },
                'M' => match run {
                    1 => Some(self.month.to_string()),
                    2 => Some(format!("{:02}", self.month)),
                    3 if english => Some(abbreviated(self.month_name())),
                    3 => return Formatted::NeedsNames,
                    _ if english => Some(self.month_name().to_string()),
                    _ => return Formatted::NeedsNames,
                },
                'y' | 'Y' => Some(if run <= 2 {
                    format!("{:02}", self.year.rem_euclid(100))
                } else {
                    format!("{:04}", self.year)
                }),
                'h' => Some(padded(self.hour_of_twelve(), run)),
                'H' => Some(padded(self.hour, run)),
                'm' => Some(padded(self.minute, run)),
                's' | 'S' => Some(padded(self.second, run)),
                _ => None,
            };
            match piece {
                Some(piece) => {
                    out.push_str(&piece);
                    at += run;
                }
                None => {
                    out.push(character);
                    at += 1;
                }
            }
        }
        Formatted::Text(out)
    }

    fn month_name(self) -> &'static str {
        let index = usize::try_from(self.month).unwrap_or(1).saturating_sub(1);
        MONTHS.get(index).copied().unwrap_or_default()
    }

    fn weekday_name(self) -> &'static str {
        WEEKDAYS.get(self.weekday()).copied().unwrap_or_default()
    }

    fn hour_of_twelve(self) -> u32 {
        match self.hour % 12 {
            0 => 12,
            hour => hour,
        }
    }

    fn weekday(self) -> usize {
        let days = days_from_civil(self.year, self.month, self.day);
        usize::try_from((days + 3).rem_euclid(7)).unwrap_or(0)
    }
}

pub(crate) fn is_english(language: &str) -> bool {
    let language = language.trim();
    if let Ok(code) = u32::from_str_radix(language, 16)
        && language.len() == 4
    {
        return code & 0x3ff == 0x09;
    }
    language
        .get(..2)
        .is_some_and(|prefix| prefix.eq_ignore_ascii_case("en"))
        && language
            .chars()
            .nth(2)
            .is_none_or(|next| next == '-' || next == '_')
}

fn is_pattern(character: char) -> bool {
    matches!(
        character,
        'd' | 'D' | 'M' | 'y' | 'Y' | 'h' | 'H' | 'm' | 's' | 'S'
    )
}

fn run_length(rest: &[char], character: char) -> usize {
    let run = rest.iter().take_while(|&&next| next == character).count();
    #[cfg(test)]
    SCANNED.with(|scanned| scanned.set(scanned.get().saturating_add(run)));
    run
}

#[cfg(test)]
thread_local! {
    static SCANNED: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
}

fn am_pm(rest: &[char]) -> Option<usize> {
    let marker: String = rest.iter().take(5).collect();
    marker.eq_ignore_ascii_case("am/pm").then_some(5)
}

fn abbreviated(name: &str) -> String {
    name.chars().take(3).collect()
}

fn padded(value: u32, run: usize) -> String {
    if run >= 2 {
        format!("{value:02}")
    } else {
        value.to_string()
    }
}

fn number(text: &str, min: usize, max: usize) -> Option<u32> {
    if !(min..=max).contains(&text.len()) || !text.bytes().all(|byte| byte.is_ascii_digit()) {
        return None;
    }
    text.parse().ok()
}

fn clock(time: &str) -> Option<(u32, u32, u32)> {
    let end = time.find(['Z', 'z', '+', '-']).unwrap_or(time.len());
    let (clock, zone) = time.split_at(end);
    if !zone.is_empty() && !is_zone(zone) {
        return None;
    }
    let clock = match clock.split_once('.') {
        Some((whole, fraction)) if fraction.bytes().all(|byte| byte.is_ascii_digit()) => whole,
        Some(_) => return None,
        None => clock,
    };
    let mut parts = clock.split(':');
    let hour = number(parts.next()?, 2, 2)?;
    let minute = number(parts.next()?, 2, 2)?;
    let second = match parts.next() {
        Some(second) => number(second, 2, 2)?,
        None => 0,
    };
    if parts.next().is_some() || hour > 23 || minute > 59 || second > 59 {
        return None;
    }
    Some((hour, minute, second))
}

fn is_zone(zone: &str) -> bool {
    if zone.eq_ignore_ascii_case("z") {
        return true;
    }
    let Some((hours, minutes)) = zone
        .strip_prefix(['+', '-'])
        .and_then(|offset| offset.split_once(':'))
    else {
        return false;
    };
    number(hours, 2, 2).is_some_and(|hours| hours <= 14)
        && number(minutes, 2, 2).is_some_and(|minutes| minutes <= 59)
}

fn is_leap(year: i32) -> bool {
    (year % 4 == 0 && year % 100 != 0) || year % 400 == 0
}

fn days_in_month(year: i32, month: u32) -> u32 {
    match month {
        2 if is_leap(year) => 29,
        2 => 28,
        4 | 6 | 9 | 11 => 30,
        _ => 31,
    }
}

fn days_from_civil(year: i32, month: u32, day: u32) -> i64 {
    let year = i64::from(year) - i64::from(month <= 2);
    let era = year.div_euclid(400);
    let year_of_era = year - era * 400;
    let month = i64::from(month);
    let shifted = if month > 2 { month - 3 } else { month + 9 };
    let day_of_year = (153 * shifted + 2) / 5 + i64::from(day) - 1;
    let day_of_era = year_of_era * 365 + year_of_era / 4 - year_of_era / 100 + day_of_year;
    era * 146_097 + day_of_era - 719_468
}

#[cfg(test)]
#[path = "dates.test.rs"]
mod tests;
