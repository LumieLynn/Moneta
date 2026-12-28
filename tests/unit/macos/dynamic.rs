use super::{DAY, Schedule};
use serde_json::json;

#[test]
fn wraps_at_midnight_and_schedules_the_next_valid_transition() {
    let schedule = Schedule::parse(
        &json!({"ti": [
            {"t": 0.75, "i": 1}, {"t": 0.25, "i": 0}, {"t": -1, "i": 1},
            {"t": 0.5, "i": 2}, {"t": 1.25, "i": 0}, {"i": 0}
        ]}),
        2,
    );
    assert_eq!(schedule.at(0.0), (1, 21_600.0));
    assert_eq!(schedule.at(21_600.0), (0, 64_800.0));
    assert_eq!(schedule.at(64_800.0), (1, DAY + 21_600.0));
}

#[test]
fn appearance_and_solar_indices_are_bounded_by_the_image_count() {
    let plan = Schedule::parse(&json!({"l": 1, "d": 0}), 2);
    assert_eq!((plan.light, plan.dark), (1, 0));
    let solar = Schedule::parse(&json!({"ap": {"l": 2, "d": 9}}), 3);
    assert_eq!((solar.light, solar.dark), (2, 2));
}
