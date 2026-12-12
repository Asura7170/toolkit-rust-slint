use std::time::{Duration, Instant};

/// Parses `90s`, `5m`, `5h` or a combination such as `1h30m` into whole seconds.
pub fn parse_duration_seconds(query: &str) -> Option<u64> {
    let text = query.trim().to_ascii_lowercase();
    if text.is_empty() {
        return None;
    }

    let mut rest = text.as_str();
    let mut total = 0.0f64;
    while !rest.is_empty() {
        let number_len = rest
            .find(|c: char| !(c.is_ascii_digit() || c == '.'))
            .unwrap_or(rest.len());
        if number_len == 0 {
            return None;
        }
        let amount: f64 = rest[..number_len].parse().ok()?;
        if !amount.is_finite() || amount <= 0.0 {
            return None;
        }
        let multiplier = match rest[number_len..].chars().next()? {
            's' => 1.0,
            'm' => 60.0,
            'h' => 3600.0,
            _ => return None,
        };
        total += amount * multiplier;
        rest = &rest[number_len + 1..];
    }

    let seconds = total.round();
    // Cap at a year: past that the countdown cannot be represented, and the
    // Bar must not offer a Timer that then silently fails to start.
    const MAX_SECONDS: f64 = 366.0 * 24.0 * 60.0 * 60.0;
    (1.0..=MAX_SECONDS)
        .contains(&seconds)
        .then_some(seconds as u64)
}

/// A countdown that expires at a deadline; the resident loop checks it.
#[derive(Clone, Copy, Debug)]
pub struct Countdown {
    deadline: Instant,
}

impl Countdown {
    pub fn new(now: Instant, seconds: u64) -> Option<Self> {
        now.checked_add(Duration::from_secs(seconds))
            .map(|deadline| Self { deadline })
    }

    pub fn expired(&self, now: Instant) -> bool {
        now >= self.deadline
    }
}

#[cfg(test)]
mod tests {
    use super::{parse_duration_seconds, Countdown};
    use std::time::{Duration, Instant};

    #[test]
    fn durations_parse_to_seconds() {
        assert_eq!(parse_duration_seconds("5m"), Some(300));
        assert_eq!(parse_duration_seconds("5h"), Some(18_000));
        assert_eq!(parse_duration_seconds("90s"), Some(90));
        assert_eq!(parse_duration_seconds(" 90S "), Some(90));
    }

    #[test]
    fn combined_durations_add_up() {
        assert_eq!(parse_duration_seconds("1h30m"), Some(5_400));
        assert_eq!(parse_duration_seconds("2m30s"), Some(150));
    }

    #[test]
    fn absurd_durations_are_rejected() {
        assert_eq!(parse_duration_seconds("8784h"), Some(31_622_400));
        assert_eq!(parse_duration_seconds("8785h"), None);
        assert_eq!(parse_duration_seconds("18446744073709551615s"), None);
    }

    #[test]
    fn malformed_or_non_positive_durations_are_rejected() {
        for query in ["", "5", "5x", "0s", "-5m", "abc", "5m30", "1h 30m"] {
            assert_eq!(parse_duration_seconds(query), None, "{query:?}");
        }
    }

    #[test]
    fn a_countdown_expires_at_its_deadline_and_not_before() {
        let now = Instant::now();
        let countdown = Countdown::new(now, 5).expect("a five second timer fits");

        assert!(!countdown.expired(now + Duration::from_secs(4)));
        assert!(countdown.expired(now + Duration::from_secs(5)));
    }
}
