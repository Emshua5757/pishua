use std::time::Duration;

pub fn time_text(duration: Duration) -> String {
    let total_secs = duration.as_secs();
    let hours = total_secs / 3600;
    let minutes = (total_secs % 3600) / 60;

    match (hours, minutes) {
        (0, 0) => format!("{total_secs} sec"),
        (0, m) => format!("{m} min"),
        (h, 0) => format!("{h} hr"),
        (h, m) => format!("{h} hr {m} min"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn short_times_are_in_seconds() {
        assert_eq!(time_text(Duration::ZERO), "0 sec");
        assert_eq!(time_text(Duration::from_secs(45)), "45 sec");
        assert_eq!(time_text(Duration::from_secs(59)), "59 sec");
    }

    #[test]
    fn minutes_drop_the_seconds() {
        assert_eq!(time_text(Duration::from_secs(60)), "1 min");
        assert_eq!(time_text(Duration::from_secs(10 * 60 + 59)), "10 min");
    }

    #[test]
    fn whole_hours_have_no_minutes() {
        assert_eq!(time_text(Duration::from_hours(1)), "1 hr");
        assert_eq!(time_text(Duration::from_secs(3 * 3600 + 59)), "3 hr");
    }

    #[test]
    fn hours_and_minutes_show_both() {
        assert_eq!(time_text(Duration::from_mins(90)), "1 hr 30 min");
        assert_eq!(
            time_text(Duration::from_secs(25 * 3600 + 60)),
            "25 hr 1 min"
        );
    }
}
