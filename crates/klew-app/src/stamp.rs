//! The moment of a run, in the two shapes the rest of the app needs: a
//! filename fragment, and the plain date a review record writes.

/// Now, as seconds since the epoch.
pub fn unix_now() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|since| since.as_secs() as i64)
        .unwrap_or(0)
}

/// `2026-08-06_1432` — the moment of the run, for the filename.
///
/// Sorts the way it reads, which is what lets the next run pick the newest
/// report in a folder by name alone. Local time is not used: a report named in
/// one timezone and read in another should still say when it was made, and the
/// report itself carries the timestamp the reader sees.
pub fn stamp(seconds: i64) -> String {
    let (y, m, d) = civil_date(seconds);
    let time = seconds.rem_euclid(86_400);
    format!(
        "{y:04}-{m:02}-{d:02}_{:02}{:02}",
        time / 3600,
        (time % 3600) / 60
    )
}

/// `2026-08-06`, for a review entry's date field.
pub fn today() -> String {
    let (y, m, d) = civil_date(unix_now());
    format!("{y:04}-{m:02}-{d:02}")
}

/// Days-from-civil, inverted — Howard Hinnant's algorithm, which is the one
/// every implementation of this reaches for.
fn civil_date(seconds: i64) -> (i64, i64, i64) {
    let days = seconds.div_euclid(86_400);
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z.rem_euclid(146_097);
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let y = yoe + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let y = if m <= 2 { y + 1 } else { y };
    (y, m, d)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_stamp_reads_and_sorts_as_the_moment_of_the_run() {
        // Every one of these is a date and time somebody can check by hand.
        assert_eq!(stamp(0), "1970-01-01_0000");
        assert_eq!(stamp(86_399), "1970-01-01_2359");
        // 2000 was a leap year; 1900 was not, which is where naive code breaks.
        assert_eq!(stamp(951_782_400), "2000-02-29_0000");
        // 1_770_000_000 is 20_486 whole days plus 9_600 seconds, and 9_600
        // seconds is 02:40.
        assert_eq!(stamp(1_770_000_000), "2026-02-02_0240");

        // Sorting by name has to be sorting by time, because that is how the
        // next run finds the report to carry decisions forward from.
        let mut names = [stamp(1_770_000_000), stamp(0), stamp(951_782_400)];
        names.sort();
        assert_eq!(names[0], stamp(0));
        assert_eq!(names[2], stamp(1_770_000_000));
    }

    #[test]
    fn today_is_the_date_half_of_the_stamp() {
        assert_eq!(today(), stamp(unix_now())[..10]);
    }
}
