//! Keeps external monitors on the schedule's curve while Dango runs.

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, RwLock};

use time::{Date, Duration, OffsetDateTime, UtcOffset};

use super::curve::{level_at, resume_after, window};
use super::{lock, Presses};
use crate::config::{Config, ScheduleTable};
use crate::extension::{ActivationResult, Service};
use crate::platform::{BrightnessMonitors, Monitor};

const RETRY_EVERY: Duration = Duration::minutes(1);

/// Tries after a change that only some monitors took. Enough for a monitor
/// that answers DDC/CI later than the others after wake, and an end for one
/// that never answers.
const PARTIAL_RETRIES: u8 = 5;

const TICK: std::time::Duration = std::time::Duration::from_secs(5);
const SLICE: std::time::Duration = std::time::Duration::from_millis(200);

pub struct Clock<'a> {
    pub now: OffsetDateTime,
    pub offset_on: &'a dyn Fn(Date) -> UtcOffset,
}

#[derive(Default)]
pub struct State {
    seen: Option<ScheduleTable>,
    applied: Option<u8>,
    retry: Option<Retry>,
    failing: Vec<String>,
    silent: bool,
    names: Option<Vec<String>>,
}

impl State {
    /// Starts over on the level, keeping what was already logged.
    fn follow(&mut self, schedule: Option<&ScheduleTable>) {
        self.seen = schedule.cloned();
        self.applied = None;
        self.retry = None;
    }
}

struct Retry {
    target: u8,
    at: OffsetDateTime,
    /// `None` while no monitor answers, which is retried without end.
    left: Option<u8>,
}

pub struct Applied {
    pub took: usize,
    /// Monitors that reported a range, whether or not they took the level.
    pub answered: usize,
    /// Monitor name and log line, one per monitor that did not take the level.
    pub failed: Vec<(String, String)>,
}

pub(super) fn scaled(maximum: u16, percent: u8, scale: u8) -> u16 {
    let value = (u32::from(maximum) * u32::from(percent) * u32::from(scale) + 5_000) / 10_000;
    value.min(u32::from(maximum)) as u16
}

pub fn apply_all(
    monitors: Vec<Box<dyn Monitor>>,
    percent: u8,
    schedule: &ScheduleTable,
) -> Applied {
    let mut applied = Applied {
        took: 0,
        answered: 0,
        failed: Vec::new(),
    };
    for mut monitor in monitors {
        let name = monitor.name().to_string();
        let problem = match monitor.brightness() {
            Err(error) => Some(format!("brightness: {name} did not answer: {error}")),
            Ok(level) if level.maximum == 0 => Some(format!("brightness: {name} reports no range")),
            Ok(level) => {
                applied.answered += 1;
                monitor
                    .set_brightness(scaled(level.maximum, percent, schedule.scale(&name)))
                    .err()
                    .map(|error| format!("brightness: {name} refused: {error}"))
            }
        };
        match problem {
            Some(line) => applied.failed.push((name, line)),
            None => applied.took += 1,
        }
    }
    applied
}

pub fn tick(
    state: &mut State,
    presses: &Presses,
    schedule: Option<&ScheduleTable>,
    clock: &Clock<'_>,
    monitors: &dyn BrightnessMonitors,
    log: &mut dyn FnMut(String),
) {
    let Some(schedule) = schedule else {
        state.follow(None);
        return;
    };
    if state.seen.as_ref() != Some(schedule) {
        state.follow(Some(schedule));
        *lock(&presses.manual) = None;
    }
    let now = clock.now;
    let points = window(schedule, now, clock.offset_on);
    let Some(target) = level_at(&points, now) else {
        return;
    };
    {
        // One guard from read to clear, or a press landing in between is lost.
        let mut manual = lock(&presses.manual);
        if let Some(since) = *manual {
            if resume_after(&points, since).is_none_or(|resume| resume > now) {
                return;
            }
            *manual = None;
            state.applied = None;
            state.retry = None;
        }
    }
    if presses.missed.swap(false, Ordering::SeqCst) {
        state.applied = None;
        state.retry = None;
    }
    let due = match &state.retry {
        Some(retry) if retry.left.is_none() || retry.target == target => now >= retry.at,
        _ => state.applied != Some(target),
    };
    if !due {
        return;
    }

    let _bus = lock(&presses.bus);
    // A press may have landed since the check above.
    if lock(&presses.manual).is_some() {
        return;
    }
    let monitors = monitors.external();
    let mut names: Vec<String> = monitors
        .iter()
        .map(|monitor| monitor.name().to_string())
        .collect();
    names.sort();
    if state.names.as_ref() != Some(&names) {
        if !names.is_empty() {
            log(format!(
                "brightness schedule: monitors: {}",
                names.join(", ")
            ));
        }
        state.names = Some(names);
    }

    let applied = apply_all(monitors, target, schedule);
    let mut failing: Vec<String> = applied
        .failed
        .iter()
        .map(|(name, _)| name.clone())
        .collect();
    failing.sort();
    if failing != state.failing {
        for (_, line) in &applied.failed {
            log(line.clone());
        }
        state.failing = failing;
    }
    if applied.took == 0 {
        if !state.silent {
            log("brightness schedule: no monitor answers".to_string());
            state.silent = true;
        }
        state.applied = None;
        state.retry = Some(Retry {
            target,
            at: now + RETRY_EVERY,
            left: None,
        });
        return;
    }
    if state.silent {
        log("brightness schedule: monitors answer again".to_string());
        state.silent = false;
    }
    state.applied = Some(target);
    let left = match &state.retry {
        _ if applied.failed.is_empty() => 0,
        Some(Retry {
            target: retried,
            left: Some(left),
            ..
        }) if *retried == target => left - 1,
        _ => PARTIAL_RETRIES,
    };
    state.retry = (left > 0).then(|| Retry {
        target,
        at: now + RETRY_EVERY,
        left: Some(left),
    });
}

/// The offset in force on a day, read at its noon.
pub(super) fn local_offset(day: Date) -> UtcOffset {
    static REPORTED: AtomicBool = AtomicBool::new(false);
    let noon = day.midnight().assume_utc() + Duration::hours(12);
    UtcOffset::local_offset_at(noon).unwrap_or_else(|_| {
        if !REPORTED.swap(true, Ordering::SeqCst) {
            crate::log::append("brightness schedule: no local time offset, using UTC");
        }
        UtcOffset::UTC
    })
}

pub struct ScheduleService {
    pub monitors: Arc<dyn BrightnessMonitors>,
    pub config: Arc<RwLock<Config>>,
    pub presses: Arc<Presses>,
    pub running: Arc<AtomicBool>,
}

impl Service for ScheduleService {
    fn start(&self) -> ActivationResult {
        self.running.store(true, Ordering::SeqCst);
        let monitors = self.monitors.clone();
        let config = self.config.clone();
        let presses = self.presses.clone();
        let running = self.running.clone();
        std::thread::spawn(move || {
            let mut state = State::default();
            while running.load(Ordering::SeqCst) {
                let schedule = config
                    .read()
                    .ok()
                    .and_then(|config| config.display.schedule.clone());
                let clock = Clock {
                    now: OffsetDateTime::now_utc(),
                    offset_on: &local_offset,
                };
                tick(
                    &mut state,
                    &presses,
                    schedule.as_ref(),
                    &clock,
                    monitors.as_ref(),
                    &mut |line| crate::log::append(&line),
                );
                let waited = std::time::Instant::now();
                while running.load(Ordering::SeqCst) && waited.elapsed() < TICK {
                    std::thread::sleep(SLICE);
                }
            }
        });
        Ok(())
    }

    fn stop(&self) {
        self.running.store(false, Ordering::SeqCst);
    }
}

#[cfg(test)]
mod tests {
    use super::super::curve::tests::{schedule, utc};
    use super::super::tests::{at, Answer, FakeMonitors, Spec};
    use super::*;
    use std::sync::Mutex;
    use time::macros::datetime;

    struct Run {
        state: State,
        presses: Arc<Presses>,
        monitors: Arc<FakeMonitors>,
        lines: Vec<String>,
    }

    impl Run {
        fn new(specs: Vec<Spec>) -> Self {
            Self {
                state: State::default(),
                presses: Arc::default(),
                monitors: Arc::new(FakeMonitors::of(specs)),
                lines: Vec::new(),
            }
        }

        fn tick(&mut self, schedule: Option<&ScheduleTable>, now: OffsetDateTime) {
            let clock = Clock {
                now,
                offset_on: &utc,
            };
            let lines = &mut self.lines;
            tick(
                &mut self.state,
                &self.presses,
                schedule,
                &clock,
                self.monitors.as_ref(),
                &mut |line| lines.push(line),
            );
        }

        fn press(&self, now: OffsetDateTime) {
            *lock(&self.presses.manual) = Some(now);
        }

        fn calls(&self) -> usize {
            self.monitors.calls.load(Ordering::SeqCst)
        }
    }

    fn one(value: u16) -> (Run, Arc<Mutex<u16>>) {
        let (answer, level) = at(value);
        (Run::new(vec![answer.into()]), level)
    }

    fn named(name: &str, maximum: u16, value: u16) -> (Spec, Arc<Mutex<u16>>) {
        let (answer, level) = at(value);
        (
            Spec {
                answer,
                name: name.into(),
                maximum,
            },
            level,
        )
    }

    fn get(level: &Arc<Mutex<u16>>) -> u16 {
        *level.lock().unwrap()
    }

    const DAY: OffsetDateTime = datetime!(2026-12-02 00:00 UTC);

    fn clock(hour: i64, minute: i64) -> OffsetDateTime {
        DAY + Duration::hours(hour) + Duration::minutes(minute)
    }

    #[test]
    fn the_level_is_set_when_dango_starts() {
        let (mut run, level) = one(100);
        let curve = schedule(&[("08:00", 60), ("20:00", 60)]);
        run.tick(Some(&curve), clock(12, 0));
        assert_eq!(get(&level), 60);
        assert_eq!(run.lines, ["brightness schedule: monitors: Fake"]);
    }

    #[test]
    fn a_ramp_is_followed_in_small_steps() {
        let (mut run, level) = one(0);
        let curve = schedule(&[("08:00", 40), ("10:00", 80)]);
        let mut seen = Vec::new();
        for minute in (0..=120).step_by(3) {
            run.tick(Some(&curve), clock(8, minute));
            seen.push(get(&level));
        }
        assert_eq!(seen.first(), Some(&40));
        assert_eq!(seen.last(), Some(&80));
        assert!(
            seen.windows(2).all(|pair| pair[1] - pair[0] <= 1),
            "{seen:?}"
        );
    }

    #[test]
    fn a_flat_stretch_is_left_alone() {
        let (mut run, level) = one(0);
        let curve = schedule(&[("10:00", 80), ("16:00", 80), ("22:00", 20)]);
        run.tick(Some(&curve), clock(10, 30));
        assert_eq!(get(&level), 80);
        *level.lock().unwrap() = 50;
        let calls = run.calls();
        for hour in 11..16 {
            run.tick(Some(&curve), clock(hour, 0));
        }
        assert_eq!(get(&level), 50);
        assert_eq!(run.calls(), calls);
    }

    #[test]
    fn waking_hours_later_sets_the_level_the_curve_has_then() {
        let (mut run, level) = one(0);
        let curve = schedule(&[("16:00", 80), ("18:00", 30), ("06:00", 30), ("08:00", 80)]);
        run.tick(Some(&curve), clock(15, 0));
        assert_eq!(get(&level), 80);
        run.tick(Some(&curve), clock(23, 0));
        assert_eq!(get(&level), 30);
    }

    #[test]
    fn each_monitor_gets_the_share_of_its_own_range() {
        let (wide, wide_level) = named("Wide", 100, 0);
        let (narrow, narrow_level) = named("Narrow", 50, 0);
        let curve = schedule(&[("12:00", 50)]);
        let applied = apply_all(FakeMonitors::of(vec![wide, narrow]).external(), 50, &curve);
        assert_eq!(applied.took, 2);
        assert_eq!((get(&wide_level), get(&narrow_level)), (50, 25));
    }

    #[test]
    fn a_named_monitor_is_scaled_and_the_other_is_not() {
        let (small, small_level) = named("DELL U2717D", 100, 0);
        let (big, big_level) = named("DELL U4025QW", 100, 0);
        let mut curve = schedule(&[("12:00", 50)]);
        apply_all(
            FakeMonitors::of(vec![small.clone(), big.clone()]).external(),
            50,
            &curve,
        );
        assert_eq!((get(&small_level), get(&big_level)), (50, 50));

        curve.scale_percent.insert("dell u2717d".into(), 80);
        apply_all(FakeMonitors::of(vec![small, big]).external(), 50, &curve);
        assert_eq!((get(&small_level), get(&big_level)), (40, 50));
    }

    #[test]
    fn two_monitors_of_one_model_share_a_scale() {
        let (first, first_level) = named("Twin", 100, 0);
        let (second, second_level) = named("Twin", 100, 0);
        let mut curve = schedule(&[("12:00", 50)]);
        curve.scale_percent.insert("Twin".into(), 50);
        apply_all(FakeMonitors::of(vec![first, second]).external(), 60, &curve);
        assert_eq!((get(&first_level), get(&second_level)), (30, 30));
    }

    #[test]
    fn a_monitor_that_fails_is_named_and_the_other_changes() {
        let (works, level) = named("Works", 100, 0);
        let silent = Spec {
            answer: Answer::Silent,
            name: "Silent".into(),
            maximum: 100,
        };
        let no_range = Spec {
            answer: Answer::Refuses(0),
            name: "Empty".into(),
            maximum: 0,
        };
        let refuses = Spec {
            answer: Answer::Refuses(10),
            name: "Stubborn".into(),
            maximum: 100,
        };
        let curve = schedule(&[("12:00", 50)]);
        let applied = apply_all(
            FakeMonitors::of(vec![works, silent, no_range, refuses]).external(),
            70,
            &curve,
        );
        assert_eq!(applied.took, 1);
        assert_eq!(get(&level), 70);
        assert_eq!(
            applied.failed,
            [
                (
                    "Silent".to_string(),
                    "brightness: Silent did not answer: timeout".to_string()
                ),
                (
                    "Empty".to_string(),
                    "brightness: Empty reports no range".to_string()
                ),
                (
                    "Stubborn".to_string(),
                    "brightness: Stubborn refused: rejected".to_string()
                ),
            ]
        );
    }

    #[test]
    fn the_schedule_changes_every_monitor_whatever_the_pointer_setting() {
        let (first, first_level) = named("A", 100, 0);
        let (second, second_level) = named("B", 100, 0);
        let mut run = Run::new(vec![first, second]);
        *run.monitors.pointer.lock().unwrap() = 1;
        run.tick(Some(&schedule(&[("12:00", 45)])), clock(9, 0));
        assert_eq!((get(&first_level), get(&second_level)), (45, 45));
    }

    #[test]
    fn monitors_in_standby_are_asked_once_a_minute_until_they_answer() {
        let mut run = Run::new(vec![Answer::Silent.into()]);
        let curve = schedule(&[("16:00", 80), ("18:00", 30), ("06:00", 30)]);
        run.tick(Some(&curve), clock(17, 0));
        let first = run.calls();
        assert_eq!(first, 1);
        run.tick(Some(&curve), clock(17, 0) + Duration::seconds(30));
        assert_eq!(run.calls(), first, "not before a minute has passed");
        for minute in 1..=30 {
            run.tick(Some(&curve), clock(17, minute));
        }
        assert_eq!(
            run.calls(),
            first + 30,
            "the target moved, still one try a minute"
        );

        let (answer, level) = at(100);
        *run.monitors.specs.lock().unwrap() = vec![answer.into()];
        run.tick(Some(&curve), clock(20, 0));
        assert_eq!(get(&level), 30);
        let about_answering: Vec<&String> = run
            .lines
            .iter()
            .filter(|line| line.contains("answer"))
            .collect();
        assert_eq!(
            about_answering,
            [
                "brightness: Fake did not answer: timeout",
                "brightness schedule: no monitor answers",
                "brightness schedule: monitors answer again",
            ]
        );
    }

    #[test]
    fn a_monitor_that_answers_late_after_wake_gets_the_level() {
        let (early, early_level) = named("Early", 100, 100);
        let late = Spec {
            answer: Answer::Silent,
            name: "Late".into(),
            maximum: 100,
        };
        let mut run = Run::new(vec![early.clone(), late]);
        let curve = schedule(&[("20:00", 30), ("06:00", 30)]);
        run.tick(Some(&curve), clock(22, 0));
        run.tick(Some(&curve), clock(22, 1));
        assert_eq!(get(&early_level), 30);

        let (answers_now, late_level) = named("Late", 100, 100);
        *run.monitors.specs.lock().unwrap() = vec![early, answers_now];
        run.tick(Some(&curve), clock(22, 2));
        assert_eq!(get(&late_level), 30);

        let calls = run.calls();
        for minute in 3..30 {
            run.tick(Some(&curve), clock(22, minute));
        }
        assert_eq!(
            run.calls(),
            calls,
            "every monitor took it, so no more tries"
        );
    }

    #[test]
    fn a_monitor_that_never_answers_is_tried_five_more_times_and_logged_once() {
        let (works, level) = named("Works", 100, 0);
        let dead = Spec {
            answer: Answer::Silent,
            name: "Dead".into(),
            maximum: 100,
        };
        let mut run = Run::new(vec![works, dead]);
        let curve = schedule(&[("08:00", 50), ("09:00", 50), ("10:00", 60), ("12:00", 60)]);
        run.tick(Some(&curve), clock(8, 0));
        assert_eq!(get(&level), 50);
        let per_try = run.calls();
        for second in (10..=1200).step_by(10) {
            run.tick(Some(&curve), clock(8, 0) + Duration::seconds(second));
        }
        assert_eq!(run.calls(), per_try * 6, "the first try and five more");

        run.tick(Some(&curve), clock(11, 0));
        assert_eq!(get(&level), 60);
        let failures = run
            .lines
            .iter()
            .filter(|line| line.contains("did not answer"))
            .count();
        assert_eq!(failures, 1, "{:?}", run.lines);
        assert!(!run.lines.iter().any(|line| line.contains("no monitor")));
    }

    #[test]
    fn an_edited_point_applies_at_the_next_tick() {
        let (mut run, level) = one(0);
        run.tick(
            Some(&schedule(&[("08:00", 60), ("20:00", 60)])),
            clock(12, 0),
        );
        assert_eq!(get(&level), 60);
        run.tick(
            Some(&schedule(&[("08:00", 40), ("20:00", 40)])),
            clock(12, 0),
        );
        assert_eq!(get(&level), 40);
        assert_eq!(run.lines, ["brightness schedule: monitors: Fake"]);
    }

    #[test]
    fn an_edited_scale_applies_at_the_next_tick() {
        let (mut run, level) = one(0);
        let mut curve = schedule(&[("08:00", 60), ("20:00", 60)]);
        run.tick(Some(&curve), clock(12, 0));
        curve.scale_percent.insert("fake".into(), 50);
        run.tick(Some(&curve), clock(12, 0));
        assert_eq!(get(&level), 30);
    }

    #[test]
    fn removing_the_table_leaves_the_monitors_as_they_are() {
        let (mut run, level) = one(0);
        run.tick(
            Some(&schedule(&[("08:00", 60), ("20:00", 60)])),
            clock(12, 0),
        );
        let calls = run.calls();
        *level.lock().unwrap() = 15;
        for hour in 13..20 {
            run.tick(None, clock(hour, 0));
        }
        assert_eq!(get(&level), 15);
        assert_eq!(run.calls(), calls);
    }

    #[test]
    fn no_schedule_never_touches_a_monitor() {
        let (mut run, _) = one(70);
        for hour in 0..24 {
            run.tick(None, clock(hour, 0));
        }
        assert_eq!(run.calls(), 0);
        assert!(run.lines.is_empty());
    }

    #[test]
    fn the_names_are_logged_again_only_when_the_set_changes() {
        let (first, _) = named("A", 100, 0);
        let (second, _) = named("B", 100, 0);
        let mut run = Run::new(vec![first.clone()]);
        let curve = schedule(&[("08:00", 40), ("10:00", 80)]);
        run.tick(Some(&curve), clock(8, 0));
        run.tick(Some(&curve), clock(8, 30));
        *run.monitors.specs.lock().unwrap() = vec![second, first];
        run.tick(Some(&curve), clock(9, 0));
        run.tick(Some(&curve), clock(9, 30));
        assert_eq!(
            run.lines,
            [
                "brightness schedule: monitors: A",
                "brightness schedule: monitors: A, B"
            ]
        );
    }

    #[test]
    fn a_press_on_a_flat_stretch_holds_until_the_curve_moves() {
        let (mut run, level) = one(0);
        let curve = schedule(&[("10:00", 80), ("16:00", 80), ("18:00", 30)]);
        run.tick(Some(&curve), clock(11, 0));
        *level.lock().unwrap() = 70;
        run.press(clock(12, 0));
        run.tick(Some(&curve), clock(15, 59));
        assert_eq!(get(&level), 70);
        run.tick(Some(&curve), clock(16, 0));
        assert_eq!(get(&level), 80);
        run.tick(Some(&curve), clock(17, 0));
        assert_eq!(get(&level), 55);
    }

    #[test]
    fn a_press_during_a_ramp_holds_through_the_night() {
        let (mut run, level) = one(0);
        let curve = schedule(&[("16:00", 80), ("18:00", 30), ("06:00", 30), ("08:00", 80)]);
        run.tick(Some(&curve), clock(16, 30));
        *level.lock().unwrap() = 65;
        run.press(clock(17, 0));
        for hour in 18..30 {
            run.tick(Some(&curve), clock(hour, 0) - Duration::minutes(1));
            assert_eq!(get(&level), 65);
        }
        run.tick(Some(&curve), clock(30, 0));
        assert_eq!(get(&level), 30);
        run.tick(Some(&curve), clock(31, 0));
        assert_eq!(get(&level), 55);
    }

    #[test]
    fn a_press_on_a_curve_without_a_flat_stretch_holds_until_the_next_point() {
        let (mut run, level) = one(0);
        let curve = schedule(&[("12:00", 70), ("15:00", 55), ("18:00", 30)]);
        run.tick(Some(&curve), clock(12, 30));
        *level.lock().unwrap() = 90;
        run.press(clock(13, 0));
        run.tick(Some(&curve), clock(14, 59));
        assert_eq!(get(&level), 90);
        run.tick(Some(&curve), clock(15, 0));
        assert_eq!(get(&level), 55);
    }

    #[test]
    fn a_press_on_a_curve_with_one_level_holds_until_an_edit() {
        let (mut run, level) = one(0);
        let curve = schedule(&[("08:00", 70), ("20:00", 70)]);
        run.tick(Some(&curve), clock(9, 0));
        *level.lock().unwrap() = 60;
        run.press(clock(10, 0));
        for hour in 11..60 {
            run.tick(Some(&curve), clock(hour, 0));
        }
        assert_eq!(get(&level), 60);
        run.tick(
            Some(&schedule(&[("08:00", 75), ("20:00", 75)])),
            clock(60, 0),
        );
        assert_eq!(get(&level), 75);
    }

    #[test]
    fn an_edit_ends_a_pause() {
        let (mut run, level) = one(0);
        let curve = schedule(&[("10:00", 80), ("16:00", 80), ("18:00", 30)]);
        run.tick(Some(&curve), clock(11, 0));
        *level.lock().unwrap() = 70;
        run.press(clock(12, 0));
        run.tick(
            Some(&schedule(&[("10:00", 50), ("16:00", 50), ("18:00", 30)])),
            clock(12, 1),
        );
        assert_eq!(get(&level), 50);
        assert!(lock(&run.presses.manual).is_none());
    }

    #[test]
    fn a_fresh_start_forgets_a_pause() {
        let (mut run, level) = one(0);
        let curve = schedule(&[("08:00", 60), ("20:00", 60)]);
        run.tick(Some(&curve), clock(9, 0));
        *level.lock().unwrap() = 90;
        run.press(clock(10, 0));
        run.tick(Some(&curve), clock(11, 0));
        assert_eq!(get(&level), 90);

        let mut restarted = Run::new(run.monitors.specs.lock().unwrap().clone());
        restarted.tick(Some(&curve), clock(11, 0));
        assert_eq!(get(&level), 60);
    }

    #[test]
    fn a_press_that_lands_before_the_write_is_not_overwritten() {
        let (answer, level) = at(0);
        let monitors = Arc::new(FakeMonitors::of(vec![answer.into()]));
        let presses = Arc::new(Presses::default());
        let bus = lock(&presses.bus);
        let ticking = {
            let (monitors, presses) = (monitors.clone(), presses.clone());
            std::thread::spawn(move || {
                let clock = Clock {
                    now: clock(12, 0),
                    offset_on: &utc,
                };
                tick(
                    &mut State::default(),
                    &presses,
                    Some(&schedule(&[("08:00", 60), ("20:00", 60)])),
                    &clock,
                    monitors.as_ref(),
                    &mut |_| {},
                );
            })
        };
        // Room for the tick to pass its first pause check and wait on the bus.
        std::thread::sleep(std::time::Duration::from_millis(100));
        *level.lock().unwrap() = 85;
        *lock(&presses.manual) = Some(clock(12, 0));
        drop(bus);
        ticking.join().unwrap();
        assert_eq!(get(&level), 85);
        assert_eq!(monitors.calls.load(Ordering::SeqCst), 0);
    }
}
