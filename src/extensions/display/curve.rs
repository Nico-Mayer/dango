//! Reading the schedule's curve. Pure: the caller brings the time and the
//! local offset.

use time::{Date, Duration, OffsetDateTime, UtcOffset};

use crate::config::{Anchor, CurvePoint, ScheduleTable, SunEvent};

const MILLIS_PER_DAY: i64 = 86_400_000;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Point {
    pub at: OffsetDateTime,
    pub percent: u8,
}

/// The points of one local day, in the order they were written. Sun points
/// are left out on a day the sun does not rise or does not set.
pub fn resolve(schedule: &ScheduleTable, day: Date, offset: UtcOffset) -> Vec<Point> {
    let sun = sun_times(schedule, day, offset);
    schedule
        .curve
        .iter()
        .filter_map(|point| {
            Some(Point {
                at: instant(point, day, offset, sun)?,
                percent: point.percent,
            })
        })
        .collect()
}

/// Today's points in time order, each with the point it was written as.
pub fn today<'a>(
    schedule: &'a ScheduleTable,
    now: OffsetDateTime,
    offset_on: &dyn Fn(Date) -> UtcOffset,
) -> Vec<(OffsetDateTime, &'a CurvePoint)> {
    let day = now.to_offset(offset_on(now.date())).date();
    let offset = offset_on(day);
    let sun = sun_times(schedule, day, offset);
    let mut points: Vec<_> = schedule
        .curve
        .iter()
        .filter_map(|point| Some((instant(point, day, offset, sun)?, point)))
        .collect();
    points.sort_by_key(|(at, _)| *at);
    points
}

fn instant(
    point: &CurvePoint,
    day: Date,
    offset: UtcOffset,
    sun: Option<(OffsetDateTime, OffsetDateTime)>,
) -> Option<OffsetDateTime> {
    Some(match point.at {
        Anchor::Clock(time) => day.with_time(time).assume_offset(offset),
        Anchor::Sun {
            event,
            offset_minutes,
        } => {
            let (sunrise, sunset) = sun?;
            let event = match event {
                SunEvent::Sunrise => sunrise,
                SunEvent::Noon => sunrise + (sunset - sunrise) / 2,
                SunEvent::Sunset => sunset,
            };
            event + Duration::minutes(i64::from(offset_minutes))
        }
    })
}

/// Sunrise and sunset of a local day, `None` when either does not happen.
pub(super) fn sun_times(
    schedule: &ScheduleTable,
    day: Date,
    offset: UtcOffset,
) -> Option<(OffsetDateTime, OffsetDateTime)> {
    // Local noon, so the crate's rounding to the nearest solar day picks this one.
    let asked = day.with_hms(12, 0, 0).ok()?.assume_offset(offset);
    let asked_millis = asked.unix_timestamp() * 1000;
    let event = |phase| {
        let millis = sun::time_at_phase(
            asked_millis,
            phase,
            schedule.latitude,
            schedule.longitude,
            0.0,
        );
        // `sun` answers 0 for an event that does not happen.
        ((millis - asked_millis).abs() <= MILLIS_PER_DAY)
            .then(|| asked + Duration::milliseconds(millis - asked_millis))
    };
    Some((
        event(sun::SunPhase::Sunrise)?,
        event(sun::SunPhase::Sunset)?,
    ))
}

/// The points of the days around `now`, in time order. Two days each way: a
/// sun point's offset can carry it into the next or the previous day, and the
/// curve must still reach from one whole day before `now` to one after.
/// Points on the same instant keep the order they were written in.
pub fn window(
    schedule: &ScheduleTable,
    now: OffsetDateTime,
    offset_on: &dyn Fn(Date) -> UtcOffset,
) -> Vec<Point> {
    let today = now.to_offset(offset_on(now.date())).date();
    let mut points: Vec<Point> = (-2..=2)
        .filter_map(|days| today.checked_add(Duration::days(days)))
        .flat_map(|day| resolve(schedule, day, offset_on(day)))
        .collect();
    points.sort_by_key(|point| point.at);
    points
}

pub fn level_at(points: &[Point], now: OffsetDateTime) -> Option<u8> {
    let after = points.partition_point(|point| point.at <= now);
    let before = after.checked_sub(1).and_then(|index| points.get(index));
    match (before, points.get(after)) {
        (Some(from), Some(to)) => {
            let span = (to.at - from.at).as_seconds_f64();
            let done = (now - from.at).as_seconds_f64();
            let level = f64::from(from.percent)
                + (f64::from(to.percent) - f64::from(from.percent)) * done / span;
            Some(level.round() as u8)
        }
        (Some(only), None) | (None, Some(only)) => Some(only.percent),
        (None, None) => None,
    }
}

/// When a manual change made at `since` stops holding: the first later point
/// whose level differs from the next point's.
pub fn resume_after(points: &[Point], since: OffsetDateTime) -> Option<OffsetDateTime> {
    points
        .windows(2)
        .find(|pair| pair[0].at > since && pair[0].percent != pair[1].percent)
        .map(|pair| pair[0].at)
}

#[cfg(test)]
pub(super) mod tests {
    use super::*;
    use time::macros::{date, datetime, offset};

    const FRANKFURT: (f64, f64) = (50.11, 8.68);
    const TROMSO: (f64, f64) = (69.65, 18.96);

    pub fn schedule_at(place: (f64, f64), points: &[(&str, u8)]) -> ScheduleTable {
        ScheduleTable {
            latitude: place.0,
            longitude: place.1,
            curve: points
                .iter()
                .map(|(at, percent)| CurvePoint {
                    at: at.parse().unwrap(),
                    percent: *percent,
                })
                .collect(),
            scale_percent: Default::default(),
        }
    }

    pub fn schedule(points: &[(&str, u8)]) -> ScheduleTable {
        schedule_at(FRANKFURT, points)
    }

    pub fn utc(_: Date) -> UtcOffset {
        UtcOffset::UTC
    }

    fn level(points: &[(&str, u8)], now: OffsetDateTime) -> Option<u8> {
        level_at(&window(&schedule(points), now, &utc), now)
    }

    fn resume(points: &[(&str, u8)], since: OffsetDateTime) -> Option<OffsetDateTime> {
        resume_after(&window(&schedule(points), since, &utc), since)
    }

    #[test]
    fn a_clock_point_falls_on_its_local_time() {
        let points = resolve(
            &schedule(&[("23:00", 20)]),
            date!(2026 - 12 - 02),
            offset!(+1),
        );
        assert_eq!(
            points,
            [Point {
                at: datetime!(2026-12-02 23:00 +1),
                percent: 20
            }]
        );
    }

    #[test]
    fn a_clock_point_stays_on_the_wall_clock_across_a_daylight_saving_change() {
        let curve = schedule(&[("07:00", 50)]);
        let before = resolve(&curve, date!(2026 - 03 - 28), offset!(+1));
        let after = resolve(&curve, date!(2026 - 03 - 30), offset!(+2));
        assert_eq!(before[0].at, datetime!(2026-03-28 06:00 UTC));
        assert_eq!(after[0].at, datetime!(2026-03-30 05:00 UTC));
    }

    #[test]
    fn sunset_in_frankfurt_matches_the_published_time() {
        let points = resolve(
            &schedule(&[("sunset", 40)]),
            date!(2026 - 06 - 21),
            offset!(+2),
        );
        let published = datetime!(2026-06-21 21:38 +2);
        assert!(
            (points[0].at - published).abs() <= Duration::minutes(3),
            "{}",
            points[0].at
        );
    }

    #[test]
    fn a_sun_point_with_an_offset_is_that_far_from_the_event() {
        let day = date!(2026 - 12 - 02);
        let plain = resolve(&schedule(&[("sunset", 55)]), day, offset!(+1));
        let early = resolve(&schedule(&[("sunset-30m", 55)]), day, offset!(+1));
        assert_eq!(plain[0].at - early[0].at, Duration::minutes(30));
        assert_eq!(early[0].percent, 55);
    }

    #[test]
    fn noon_is_halfway_between_sunrise_and_sunset() {
        let points = resolve(
            &schedule(&[("sunrise", 1), ("noon", 2), ("sunset", 3)]),
            date!(2026 - 12 - 02),
            offset!(+1),
        );
        assert_eq!(points[1].at - points[0].at, points[2].at - points[1].at);
        let clock_noon = datetime!(2026-12-02 12:00 +1);
        assert!((points[1].at - clock_noon).abs() < Duration::hours(1));
    }

    #[test]
    fn a_sun_point_moves_with_the_season() {
        let curve = schedule(&[("sunset", 40)]);
        let june = resolve(&curve, date!(2026 - 06 - 21), offset!(+2))[0].at;
        let december = resolve(&curve, date!(2026 - 12 - 21), offset!(+1))[0].at;
        let hours = |at: OffsetDateTime| f64::from(at.hour()) + f64::from(at.minute()) / 60.0;
        assert!(hours(june) - hours(december) > 4.5, "{june} {december}");
    }

    #[test]
    fn the_polar_night_keeps_only_the_clock_point() {
        let curve = schedule_at(TROMSO, &[("sunrise", 80), ("sunset", 30), ("23:00", 20)]);
        let points = resolve(&curve, date!(2026 - 12 - 15), offset!(+1));
        assert_eq!(points.len(), 1);
        assert_eq!(points[0].percent, 20);
        let now = datetime!(2026-12-15 10:00 UTC);
        assert_eq!(level_at(&window(&curve, now, &utc), now), Some(20));
    }

    #[test]
    fn today_lists_the_points_in_time_order_with_their_anchors() {
        let curve = schedule(&[("23:00", 20), ("sunset-30m", 55)]);
        let now = datetime!(2026-12-02 10:00 UTC);
        let points = today(&curve, now, &utc);
        let (sunrise, sunset) = sun_times(&curve, date!(2026 - 12 - 02), UtcOffset::UTC).unwrap();
        assert!(sunrise < sunset);
        assert_eq!(points.len(), 2);
        assert_eq!(points[0].0, sunset - Duration::minutes(30));
        assert_eq!(points[0].1.at.to_string(), "sunset-30m");
        assert_eq!(points[1].0, datetime!(2026-12-02 23:00 UTC));
        assert_eq!(points[1].1.percent, 20);
    }

    #[test]
    fn today_in_the_polar_night_keeps_only_the_clock_point() {
        let curve = schedule_at(TROMSO, &[("sunrise", 80), ("23:00", 20)]);
        let now = datetime!(2026-12-15 10:00 UTC);
        assert_eq!(
            sun_times(&curve, date!(2026 - 12 - 15), UtcOffset::UTC),
            None
        );
        let points = today(&curve, now, &utc);
        assert_eq!(points.len(), 1);
        assert_eq!(points[0].1.percent, 20);
    }

    #[test]
    fn only_sun_points_in_the_polar_night_give_no_level() {
        let curve = schedule_at(TROMSO, &[("sunrise", 80), ("sunset", 30)]);
        let now = datetime!(2026-12-15 10:00 UTC);
        assert_eq!(level_at(&window(&curve, now, &utc), now), None);
    }

    #[test]
    fn the_midnight_sun_also_drops_the_sun_points() {
        let curve = schedule_at(TROMSO, &[("sunrise", 80), ("12:00", 60)]);
        let points = resolve(&curve, date!(2026 - 06 - 21), offset!(+2));
        assert_eq!(points.len(), 1);
    }

    #[test]
    fn halfway_between_two_points() {
        let curve = [("08:00", 40), ("10:00", 80)];
        assert_eq!(level(&curve, datetime!(2026-12-02 09:00 UTC)), Some(60));
        assert_eq!(level(&curve, datetime!(2026-12-02 08:00 UTC)), Some(40));
        assert_eq!(level(&curve, datetime!(2026-12-02 09:30 UTC)), Some(70));
    }

    #[test]
    fn two_points_with_the_same_level_stay_flat() {
        let curve = [("10:00", 80), ("16:00", 80), ("22:00", 20)];
        for now in [
            datetime!(2026-12-02 10:00 UTC),
            datetime!(2026-12-02 13:17 UTC),
            datetime!(2026-12-02 16:00 UTC),
        ] {
            assert_eq!(level(&curve, now), Some(80));
        }
    }

    #[test]
    fn the_curve_wraps_over_midnight() {
        let curve = [("22:00", 20), ("06:00", 60)];
        assert_eq!(level(&curve, datetime!(2026-12-02 02:00 UTC)), Some(40));
        assert_eq!(level(&curve, datetime!(2026-12-02 23:00 UTC)), Some(25));
    }

    #[test]
    fn one_point_is_one_level_all_day() {
        let curve = [("noon", 70)];
        for hour in [0, 7, 12, 23] {
            let now = datetime!(2026-12-02 00:00 UTC) + Duration::hours(hour);
            assert_eq!(level(&curve, now), Some(70));
        }
    }

    #[test]
    fn points_written_out_of_order_are_the_same_curve() {
        let ordered = [("06:00", 60), ("sunset", 40), ("23:00", 20)];
        let shuffled = [("23:00", 20), ("06:00", 60), ("sunset", 40)];
        for hour in 0..24 {
            let now = datetime!(2026-12-02 00:30 UTC) + Duration::hours(hour);
            assert_eq!(level(&ordered, now), level(&shuffled, now));
        }
    }

    #[test]
    fn a_clock_point_and_a_sun_point_swap_places() {
        let curve = schedule(&[("17:00", 40), ("sunset", 60)]);
        let order = |day: Date, offset: UtcOffset| {
            let mut points = resolve(&curve, day, offset);
            points.sort_by_key(|point| point.at);
            [points[0].percent, points[1].percent]
        };
        assert_eq!(order(date!(2026 - 12 - 21), offset!(+1)), [60, 40]);
        assert_eq!(order(date!(2026 - 06 - 21), offset!(+2)), [40, 60]);
    }

    #[test]
    fn points_on_the_same_instant_step_to_the_one_written_later() {
        let mut curve = schedule(&[("12:00", 80), ("17:00", 40)]);
        curve.curve.push(CurvePoint {
            at: "17:00".parse().unwrap(),
            percent: 60,
        });
        let at = |now| level_at(&window(&curve, now, &utc), now);
        assert_eq!(at(datetime!(2026-12-02 14:30 UTC)), Some(60));
        assert_eq!(at(datetime!(2026-12-02 16:59:59 UTC)), Some(40));
        assert_eq!(at(datetime!(2026-12-02 17:00 UTC)), Some(60));
    }

    #[test]
    fn a_sun_point_carried_past_midnight_still_shapes_the_night() {
        let curve = schedule(&[("sunset+8h", 20), ("05:00", 60)]);
        let summer = |_: Date| offset!(+2);
        let at = |now| level_at(&window(&curve, now, &summer), now).unwrap();
        let before_midnight = at(datetime!(2026-06-21 23:59 +2));
        let after_midnight = at(datetime!(2026-06-22 00:01 +2));
        assert!(before_midnight.abs_diff(after_midnight) <= 1);
        assert!((50..58).contains(&at(datetime!(2026-06-22 02:00 +2))));
    }

    #[test]
    fn a_day_without_points_runs_between_its_neighbours() {
        let points = [
            Point {
                at: datetime!(2026-12-01 22:00 UTC),
                percent: 20,
            },
            Point {
                at: datetime!(2026-12-03 06:00 UTC),
                percent: 60,
            },
        ];
        assert_eq!(level_at(&points, datetime!(2026-12-02 14:00 UTC)), Some(40));
    }

    #[test]
    fn a_press_on_a_flat_stretch_holds_until_the_curve_moves() {
        let curve = [("10:00", 80), ("16:00", 80), ("18:00", 30)];
        assert_eq!(
            resume(&curve, datetime!(2026-12-02 12:00 UTC)),
            Some(datetime!(2026-12-02 16:00 UTC))
        );
    }

    #[test]
    fn a_press_during_a_ramp_holds_through_the_night() {
        let curve = [("16:00", 80), ("18:00", 30), ("06:00", 30), ("08:00", 80)];
        assert_eq!(
            resume(&curve, datetime!(2026-12-02 17:00 UTC)),
            Some(datetime!(2026-12-03 06:00 UTC))
        );
    }

    #[test]
    fn a_press_on_a_curve_without_a_flat_stretch_holds_until_the_next_point() {
        let curve = [("12:00", 70), ("15:00", 55), ("18:00", 30)];
        assert_eq!(
            resume(&curve, datetime!(2026-12-02 13:00 UTC)),
            Some(datetime!(2026-12-02 15:00 UTC))
        );
    }

    #[test]
    fn a_press_before_two_points_on_one_instant_holds_until_that_instant() {
        let mut curve = schedule(&[("12:00", 40), ("17:00", 40)]);
        curve.curve.push(CurvePoint {
            at: "17:00".parse().unwrap(),
            percent: 60,
        });
        let since = datetime!(2026-12-02 16:00 UTC);
        assert_eq!(
            resume_after(&window(&curve, since, &utc), since),
            Some(datetime!(2026-12-02 17:00 UTC))
        );
    }

    #[test]
    fn a_curve_with_one_level_never_ends_a_pause() {
        let curve = [("08:00", 70), ("20:00", 70)];
        assert_eq!(resume(&curve, datetime!(2026-12-02 13:00 UTC)), None);
    }
}
