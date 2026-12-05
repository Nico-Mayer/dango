//! The `display` built-in: brightness steps for external monitors over DDC/CI.

mod curve;
mod schedule;
mod status;

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, PoisonError, RwLock};

use time::OffsetDateTime;

use crate::config::{BrightnessTarget, Config, ScheduleTable};
use crate::extension::{
    ActionOutcome, CommandDecl, Extension, FormValues, InvocationMode, Manifest, Service,
    NAMED_ICON,
};
use crate::invocation::{Command, InvocationContext, Outcome};
use crate::platform::{BrightnessMonitors, Level, Monitor};
use schedule::Clock;
use status::Reading;

pub const EXTENSION_ID: &str = "dango.display";
pub const COMMAND_INCREASE: &str = "increase-brightness";
pub const COMMAND_DECREASE: &str = "decrease-brightness";
pub const COMMAND_STATUS: &str = "display-status";

pub const NO_MONITOR: &str = "Turn on DDC/CI in your monitor's menu to change brightness";
pub const REFUSED: &str = "Couldn't change monitor brightness";
const UNAVAILABLE: &str = "That action isn't available";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Direction {
    Up,
    Down,
}

/// What every press shares. One step takes about a quarter second over two
/// monitors, so presses made meanwhile add up in `pending` and the next step
/// applies them all at once.
#[derive(Default)]
pub struct Presses {
    /// Two steps talking to one monitor at once interleave their I2C
    /// messages, which monitors answer with garbage or not at all.
    bus: Mutex<()>,
    /// Signed tenths not yet applied.
    pending: Mutex<i32>,
    /// When a brightness command last changed a monitor. The schedule holds
    /// off from then until its curve next moves on.
    manual: Mutex<Option<OffsetDateTime>>,
    /// "Follow schedule now" missed a monitor. The service's own record
    /// may still claim the level is set, so it must write again.
    missed: AtomicBool,
}

/// The value a step of `tenths` tenths of the monitor's own range moves to,
/// clamped. `None` for a monitor that reports no range, which counts as not
/// answering.
pub fn stepped(level: Level, tenths: i32) -> Option<u16> {
    if level.maximum == 0 {
        return None;
    }
    let step = i64::from(level.maximum.div_ceil(10));
    let current = i64::from(level.value.min(level.maximum));
    let target = (current + step * i64::from(tenths)).clamp(0, i64::from(level.maximum));
    u16::try_from(target).ok()
}

pub fn percent(value: u16, maximum: u16) -> u32 {
    let (value, maximum) = (u32::from(value), u32::from(maximum));
    (value * 100 + maximum / 2) / maximum
}

/// "Brightness set to 60%", listing each distinct level, lowest first.
pub fn message(percents: &[u32]) -> String {
    let mut levels = percents.to_vec();
    levels.sort_unstable();
    levels.dedup();
    let words: Vec<String> = levels.iter().map(|level| format!("{level}%")).collect();
    let list = match words.as_slice() {
        [] => String::new(),
        [one] => one.clone(),
        [first, second] => format!("{first} and {second}"),
        [rest @ .., last] => format!("{}, and {last}", rest.join(", ")),
    };
    format!("Brightness set to {list}")
}

pub struct DisplayExtension {
    manifest: Manifest,
    monitors: Arc<dyn BrightnessMonitors>,
    config: Arc<RwLock<Config>>,
    presses: Arc<Presses>,
}

impl DisplayExtension {
    pub fn new(monitors: Arc<dyn BrightnessMonitors>, config: Arc<RwLock<Config>>) -> Self {
        Self {
            manifest: manifest(),
            monitors,
            config,
            presses: Arc::default(),
        }
    }

    /// Ends a pause and applies the curve's level at once, then shows the
    /// monitors as they are after it.
    fn follow_now(&self, clock: &Clock<'_>) -> ActionOutcome {
        let schedule = schedule_of(&self.config);
        let (Some(schedule), Some(level)) = (
            schedule.as_ref(),
            status::level_now(schedule.as_ref(), clock),
        ) else {
            return ActionOutcome::Failed(UNAVAILABLE.into());
        };
        let (applied, readings) = {
            let _bus = lock(&self.presses.bus);
            *lock(&self.presses.manual) = None;
            let applied = schedule::apply_all(self.monitors.external(), level, schedule);
            if !applied.failed.is_empty() {
                self.presses.missed.store(true, Ordering::SeqCst);
            }
            (applied, read_all(self.monitors.external()))
        };
        for (_, line) in &applied.failed {
            crate::log::append(line);
        }
        match (applied.took, applied.answered) {
            (0, 0) => ActionOutcome::Failed(NO_MONITOR.into()),
            (0, _) => ActionOutcome::Failed(REFUSED.into()),
            _ => ActionOutcome::Replaced(Box::new(status::view(
                Some(schedule),
                None,
                clock,
                Some(&readings),
            ))),
        }
    }
}

impl Extension for DisplayExtension {
    fn manifest(&self) -> &Manifest {
        &self.manifest
    }

    /// A new service with its own stop flag on every activation, so a loop
    /// still winding down after a stop is not revived by the next start.
    fn services(&self) -> Vec<Arc<dyn Service>> {
        vec![Arc::new(schedule::ScheduleService {
            monitors: self.monitors.clone(),
            config: self.config.clone(),
            presses: self.presses.clone(),
            running: Arc::new(AtomicBool::new(false)),
        })]
    }

    fn command(&self, command_id: &str) -> Option<Arc<dyn Command>> {
        let direction = match command_id {
            COMMAND_INCREASE => Direction::Up,
            COMMAND_DECREASE => Direction::Down,
            COMMAND_STATUS => {
                return Some(Arc::new(DisplayStatus {
                    monitors: self.monitors.clone(),
                    config: self.config.clone(),
                    presses: self.presses.clone(),
                }))
            }
            _ => return None,
        };
        Some(Arc::new(BrightnessStep {
            monitors: self.monitors.clone(),
            config: self.config.clone(),
            presses: self.presses.clone(),
            direction,
        }))
    }

    fn perform_action(
        &self,
        item_id: &str,
        action_id: &str,
        _values: &FormValues,
    ) -> ActionOutcome {
        match (action_id, status::monitor_name(item_id)) {
            (status::ACTION_COPY_NAME, Some(name)) => ActionOutcome::CopyToClipboard(name.into()),
            (status::ACTION_FOLLOW, _) => self.follow_now(&clock()),
            _ => ActionOutcome::Failed(UNAVAILABLE.into()),
        }
    }
}

pub(crate) fn manifest() -> Manifest {
    Manifest {
        manifest_version: 1,
        id: EXTENSION_ID.into(),
        name: "Display".into(),
        icon: None,
        commands: vec![
            command(
                COMMAND_INCREASE,
                "Increase Brightness",
                "sun",
                InvocationMode::NoView,
                true,
                &["brightness", "brighter", "monitor", "display", "screen"],
            ),
            command(
                COMMAND_DECREASE,
                "Decrease Brightness",
                "sun-dim",
                InvocationMode::NoView,
                true,
                &[
                    "brightness",
                    "dim",
                    "dimmer",
                    "monitor",
                    "display",
                    "screen",
                ],
            ),
            command(
                COMMAND_STATUS,
                "Display Status",
                "monitor",
                InvocationMode::View,
                false,
                &[
                    "brightness",
                    "monitor",
                    "display",
                    "screen",
                    "schedule",
                    "status",
                ],
            ),
        ],
        root_items: false,
        services: true,
    }
}

fn command(
    id: &str,
    title: &str,
    icon: &str,
    mode: InvocationMode,
    repeats: bool,
    keywords: &[&str],
) -> CommandDecl {
    CommandDecl {
        id: id.into(),
        title: title.into(),
        mode,
        repeats,
        icon: Some(format!("{NAMED_ICON}{icon}")),
        keywords: keywords.iter().map(|k| (*k).to_string()).collect(),
        alias: None,
    }
}

pub struct BrightnessStep {
    monitors: Arc<dyn BrightnessMonitors>,
    config: Arc<RwLock<Config>>,
    presses: Arc<Presses>,
    direction: Direction,
}

impl BrightnessStep {
    fn target(&self) -> BrightnessTarget {
        self.config
            .read()
            .map(|config| config.display.monitors)
            .unwrap_or_default()
    }
}

impl Command for BrightnessStep {
    /// Never checks `is_cancelled`: a quick second press supersedes this run,
    /// and the press still has to count and show its level.
    fn invoke(&self, ctx: &InvocationContext) {
        let press = match self.direction {
            Direction::Up => 1,
            Direction::Down => -1,
        };
        *lock(&self.presses.pending) += press;
        let _bus = lock(&self.presses.bus);
        // An earlier press may already have applied this one along with its own.
        let tenths = std::mem::take(&mut *lock(&self.presses.pending));
        if tenths == 0 {
            return ctx.report(Outcome::Success(None));
        }
        let monitors = match self.target() {
            BrightnessTarget::All => self.monitors.external(),
            BrightnessTarget::Pointer => self.monitors.under_pointer(),
        };
        let outcome = step_all(monitors, tenths, &mut |line| crate::log::append(&line));
        if outcome.is_ok() {
            *lock(&self.presses.manual) = Some(OffsetDateTime::now_utc());
        }
        ctx.report(match outcome {
            Ok(message) => Outcome::Success(Some(message)),
            Err(message) => Outcome::Failure(message.into()),
        });
    }
}

pub struct DisplayStatus {
    monitors: Arc<dyn BrightnessMonitors>,
    config: Arc<RwLock<Config>>,
    presses: Arc<Presses>,
}

fn schedule_of(config: &RwLock<Config>) -> Option<ScheduleTable> {
    config
        .read()
        .ok()
        .and_then(|config| config.display.schedule.clone())
}

fn clock() -> Clock<'static> {
    Clock {
        now: OffsetDateTime::now_utc(),
        offset_on: &schedule::local_offset,
    }
}

fn read_all(monitors: Vec<Box<dyn Monitor>>) -> Vec<Reading> {
    monitors
        .into_iter()
        .map(|mut monitor| {
            let level = monitor.brightness().ok();
            Reading::new(monitor.name().to_string(), level)
        })
        .collect()
}

impl Command for DisplayStatus {
    fn invoke(&self, ctx: &InvocationContext) {
        let manual = *lock(&self.presses.manual);
        ctx.push_view(status::view(
            schedule_of(&self.config).as_ref(),
            manual,
            &clock(),
            None,
        ));
        // The pause is read under the lock too, so a "Follow schedule now"
        // that ran meanwhile is not shown undone.
        let (readings, schedule, manual) = {
            let _bus = lock(&self.presses.bus);
            let readings = read_all(self.monitors.external());
            (
                readings,
                schedule_of(&self.config),
                *lock(&self.presses.manual),
            )
        };
        ctx.push_view(status::view(
            schedule.as_ref(),
            manual,
            &clock(),
            Some(&readings),
        ));
    }
}

/// A status view for UI tests outside this module, on UTC.
#[cfg(test)]
pub(crate) fn status_view(
    points: &[(&str, u8)],
    manual: Option<OffsetDateTime>,
    now: OffsetDateTime,
    monitors: &[(&str, u16)],
) -> crate::protocol::ViewTree {
    let readings: Vec<Reading> = monitors
        .iter()
        .map(|(name, value)| {
            let level = Level {
                value: *value,
                maximum: 100,
            };
            Reading::new((*name).into(), Some(level))
        })
        .collect();
    let clock = Clock {
        now,
        offset_on: &curve::tests::utc,
    };
    status::view(
        Some(&curve::tests::schedule(points)),
        manual,
        &clock,
        Some(&readings),
    )
}

fn lock<T>(mutex: &Mutex<T>) -> std::sync::MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}

fn step_all(
    monitors: Vec<Box<dyn Monitor>>,
    tenths: i32,
    log: &mut dyn FnMut(String),
) -> Result<String, &'static str> {
    let mut answered = false;
    let mut percents = Vec::new();
    for mut monitor in monitors {
        let level = match monitor.brightness() {
            Ok(level) => level,
            Err(error) => {
                log(format!(
                    "brightness: {} did not answer: {error}",
                    monitor.name()
                ));
                continue;
            }
        };
        let Some(value) = stepped(level, tenths) else {
            log(format!("brightness: {} reports no range", monitor.name()));
            continue;
        };
        answered = true;
        match monitor.set_brightness(value) {
            Ok(()) => percents.push(percent(value, level.maximum)),
            Err(error) => log(format!("brightness: {} refused: {error}", monitor.name())),
        }
    }
    match (percents.is_empty(), answered) {
        (false, _) => Ok(message(&percents)),
        (true, true) => Err(REFUSED),
        (true, false) => Err(NO_MONITOR),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::invocation::Sink;
    use crate::platform::MonitorError;
    use std::sync::atomic::{AtomicUsize, Ordering};
    use std::time::Duration;

    #[derive(Clone)]
    pub(in crate::extensions::display) enum Answer {
        Level(Arc<Mutex<u16>>),
        Silent,
        Refuses(u16),
    }

    #[derive(Clone)]
    pub(in crate::extensions::display) struct Spec {
        pub answer: Answer,
        pub name: String,
        pub maximum: u16,
    }

    impl From<Answer> for Spec {
        fn from(answer: Answer) -> Self {
            Self {
                answer,
                name: "Fake".into(),
                maximum: 100,
            }
        }
    }

    struct FakeMonitor {
        spec: Spec,
        calls: Arc<AtomicUsize>,
    }

    impl Monitor for FakeMonitor {
        fn name(&self) -> &str {
            &self.spec.name
        }
        fn brightness(&mut self) -> Result<Level, MonitorError> {
            self.calls.fetch_add(1, Ordering::SeqCst);
            let value = match &self.spec.answer {
                Answer::Level(level) => *level.lock().unwrap(),
                Answer::Silent => return Err(MonitorError("timeout".into())),
                Answer::Refuses(value) => *value,
            };
            // Room for an overlapping step to read the same level.
            std::thread::sleep(Duration::from_millis(5));
            Ok(Level {
                value,
                maximum: self.spec.maximum,
            })
        }
        fn set_brightness(&mut self, value: u16) -> Result<(), MonitorError> {
            self.calls.fetch_add(1, Ordering::SeqCst);
            match &self.spec.answer {
                Answer::Level(level) => {
                    *level.lock().unwrap() = value;
                    Ok(())
                }
                _ => Err(MonitorError("rejected".into())),
            }
        }
    }

    pub(in crate::extensions::display) struct FakeMonitors {
        pub specs: Mutex<Vec<Spec>>,
        pub pointer: Mutex<usize>,
        /// Every read and write asked of any monitor.
        pub calls: Arc<AtomicUsize>,
    }

    impl FakeMonitors {
        fn new(answers: Vec<Answer>) -> Self {
            Self::of(answers.into_iter().map(Spec::from).collect())
        }

        pub fn of(specs: Vec<Spec>) -> Self {
            Self {
                specs: Mutex::new(specs),
                pointer: Mutex::new(0),
                calls: Arc::default(),
            }
        }

        fn monitor(&self, spec: &Spec) -> Box<dyn Monitor> {
            Box::new(FakeMonitor {
                spec: spec.clone(),
                calls: self.calls.clone(),
            })
        }
    }

    impl BrightnessMonitors for FakeMonitors {
        fn external(&self) -> Vec<Box<dyn Monitor>> {
            let specs = self.specs.lock().unwrap();
            specs.iter().map(|spec| self.monitor(spec)).collect()
        }
        fn under_pointer(&self) -> Vec<Box<dyn Monitor>> {
            let specs = self.specs.lock().unwrap();
            specs
                .get(*self.pointer.lock().unwrap())
                .map(|spec| self.monitor(spec))
                .into_iter()
                .collect()
        }
    }

    /// Superseded like every press but the last; keeps what `report` delivers
    /// and drops what `finish` would.
    #[derive(Default)]
    struct SupersededSink(Mutex<Option<Outcome>>);

    impl Sink for SupersededSink {
        fn push_view(&self, _tree: crate::protocol::ViewTree) {}
        fn finish(&self, _outcome: Outcome) {}
        fn report(&self, outcome: Outcome) {
            *self.0.lock().unwrap() = Some(outcome);
        }
        fn superseded(&self) -> bool {
            true
        }
    }

    fn run(answers: Vec<Answer>, direction: Direction) -> (Outcome, Vec<String>) {
        let tenths = match direction {
            Direction::Up => 1,
            Direction::Down => -1,
        };
        let mut lines = Vec::new();
        let monitors = FakeMonitors::new(answers).external();
        let outcome = match step_all(monitors, tenths, &mut |line| lines.push(line)) {
            Ok(message) => Outcome::Success(Some(message)),
            Err(message) => Outcome::Failure(message.into()),
        };
        (outcome, lines)
    }

    pub(in crate::extensions::display) fn at(value: u16) -> (Answer, Arc<Mutex<u16>>) {
        let level = Arc::new(Mutex::new(value));
        (Answer::Level(level.clone()), level)
    }

    fn press(
        monitors: &Arc<dyn BrightnessMonitors>,
        presses: &Arc<Presses>,
        direction: Direction,
    ) -> std::thread::JoinHandle<Option<Outcome>> {
        press_with(monitors, &Arc::default(), presses, direction)
    }

    fn press_with(
        monitors: &Arc<dyn BrightnessMonitors>,
        config: &Arc<RwLock<Config>>,
        presses: &Arc<Presses>,
        direction: Direction,
    ) -> std::thread::JoinHandle<Option<Outcome>> {
        let command = BrightnessStep {
            monitors: monitors.clone(),
            config: config.clone(),
            presses: presses.clone(),
            direction,
        };
        std::thread::spawn(move || {
            let sink = Arc::new(SupersededSink::default());
            command.invoke(&InvocationContext::for_test("display.x", sink.clone()));
            let outcome = sink.0.lock().unwrap().clone();
            outcome
        })
    }

    #[test]
    fn three_quick_presses_each_count_and_every_step_reports() {
        let (answer, level) = at(50);
        let monitors: Arc<dyn BrightnessMonitors> = Arc::new(FakeMonitors::new(vec![answer]));
        let presses = Arc::new(Presses::default());
        let outcomes: Vec<_> = (0..3)
            .map(|_| press(&monitors, &presses, Direction::Up))
            .collect::<Vec<_>>()
            .into_iter()
            .map(|handle| handle.join().unwrap())
            .collect();
        assert_eq!(*level.lock().unwrap(), 80);
        let reported: Vec<_> = outcomes
            .iter()
            .filter(|outcome| matches!(outcome, Some(Outcome::Success(Some(_)))))
            .collect();
        assert!(!reported.is_empty());
        assert!(outcomes.iter().all(Option::is_some), "every press reports");
    }

    #[test]
    fn presses_during_a_step_are_applied_together() {
        let (answer, level) = at(50);
        let monitors: Arc<dyn BrightnessMonitors> = Arc::new(FakeMonitors::new(vec![answer]));
        let presses = Arc::new(Presses::default());
        let bus = lock(&presses.bus);
        let waiting: Vec<_> = (0..4)
            .map(|_| press(&monitors, &presses, Direction::Up))
            .collect();
        while *lock(&presses.pending) < 4 {
            std::thread::sleep(Duration::from_millis(1));
        }
        drop(bus);
        let outcomes: Vec<_> = waiting
            .into_iter()
            .map(|handle| handle.join().unwrap())
            .collect();
        assert_eq!(*level.lock().unwrap(), 90);
        let messages: Vec<_> = outcomes
            .iter()
            .filter_map(|outcome| match outcome {
                Some(Outcome::Success(Some(message))) => Some(message.as_str()),
                _ => None,
            })
            .collect();
        assert_eq!(
            messages,
            ["Brightness set to 90%"],
            "one step applied all four"
        );
    }

    #[test]
    fn up_and_down_during_a_step_cancel_out() {
        let (answer, level) = at(50);
        let monitors: Arc<dyn BrightnessMonitors> = Arc::new(FakeMonitors::new(vec![answer]));
        let presses = Arc::new(Presses::default());
        let bus = lock(&presses.bus);
        let up = press(&monitors, &presses, Direction::Up);
        while *lock(&presses.pending) != 1 {
            std::thread::sleep(Duration::from_millis(1));
        }
        let down = press(&monitors, &presses, Direction::Down);
        while *lock(&presses.pending) != 0 {
            std::thread::sleep(Duration::from_millis(1));
        }
        drop(bus);
        up.join().unwrap();
        down.join().unwrap();
        assert_eq!(*level.lock().unwrap(), 50);
    }

    fn following_the_pointer() -> Arc<RwLock<Config>> {
        Arc::new(RwLock::new(
            Config::parse(r#"display = { monitors = "pointer" }"#).unwrap(),
        ))
    }

    fn press_once(
        monitors: &Arc<FakeMonitors>,
        config: &Arc<RwLock<Config>>,
        direction: Direction,
    ) -> Option<Outcome> {
        let monitors: Arc<dyn BrightnessMonitors> = monitors.clone();
        press_with(&monitors, config, &Arc::default(), direction)
            .join()
            .unwrap()
    }

    #[test]
    fn only_the_monitor_under_the_pointer_changes() {
        let (a, a_level) = at(30);
        let (b, b_level) = at(60);
        let monitors = Arc::new(FakeMonitors::new(vec![a, b]));
        *monitors.pointer.lock().unwrap() = 1;
        let outcome = press_once(&monitors, &following_the_pointer(), Direction::Up);
        assert_eq!(*a_level.lock().unwrap(), 30);
        assert_eq!(*b_level.lock().unwrap(), 70);
        assert_eq!(
            outcome,
            Some(Outcome::Success(Some("Brightness set to 70%".into())))
        );
    }

    #[test]
    fn moving_the_pointer_moves_the_target() {
        let (a, a_level) = at(50);
        let (b, b_level) = at(50);
        let monitors = Arc::new(FakeMonitors::new(vec![a, b]));
        let config = following_the_pointer();
        press_once(&monitors, &config, Direction::Down);
        *monitors.pointer.lock().unwrap() = 1;
        press_once(&monitors, &config, Direction::Down);
        assert_eq!(*a_level.lock().unwrap(), 40);
        assert_eq!(*b_level.lock().unwrap(), 40);
    }

    #[test]
    fn a_silent_monitor_under_the_pointer_fails_and_leaves_the_other_alone() {
        let (other, other_level) = at(50);
        let monitors = Arc::new(FakeMonitors::new(vec![Answer::Silent, other]));
        let outcome = press_once(&monitors, &following_the_pointer(), Direction::Up);
        assert_eq!(outcome, Some(Outcome::Failure(NO_MONITOR.into())));
        assert_eq!(*other_level.lock().unwrap(), 50);
    }

    #[test]
    fn no_external_monitor_under_the_pointer_fails() {
        let (only, level) = at(50);
        let monitors = Arc::new(FakeMonitors::new(vec![only]));
        *monitors.pointer.lock().unwrap() = 1;
        let outcome = press_once(&monitors, &following_the_pointer(), Direction::Up);
        assert_eq!(outcome, Some(Outcome::Failure(NO_MONITOR.into())));
        assert_eq!(*level.lock().unwrap(), 50);
    }

    #[test]
    fn the_setting_applies_from_the_next_press() {
        let (a, a_level) = at(50);
        let (b, b_level) = at(50);
        let monitors = Arc::new(FakeMonitors::new(vec![a, b]));
        let config = Arc::new(RwLock::new(Config::default()));
        press_once(&monitors, &config, Direction::Up);
        *config.write().unwrap() = Config::parse(r#"display = { monitors = "pointer" }"#).unwrap();
        press_once(&monitors, &config, Direction::Up);
        assert_eq!(*a_level.lock().unwrap(), 70);
        assert_eq!(*b_level.lock().unwrap(), 60);
    }

    #[test]
    fn a_press_that_changes_a_monitor_marks_a_manual_change() {
        let (answer, _) = at(50);
        let monitors: Arc<dyn BrightnessMonitors> = Arc::new(FakeMonitors::new(vec![answer]));
        let presses = Arc::new(Presses::default());
        press(&monitors, &presses, Direction::Up).join().unwrap();
        assert!(lock(&presses.manual).is_some());
    }

    #[test]
    fn a_failed_command_does_not_pause_the_schedule() {
        let monitors: Arc<dyn BrightnessMonitors> =
            Arc::new(FakeMonitors::new(vec![Answer::Silent]));
        let presses = Arc::new(Presses::default());
        let outcome = press(&monitors, &presses, Direction::Up).join().unwrap();
        assert_eq!(outcome, Some(Outcome::Failure(NO_MONITOR.into())));
        assert!(lock(&presses.manual).is_none());
    }

    /// A ramp whose points are hours away from now, whenever the test runs.
    fn ramp_around_now() -> crate::config::ScheduleTable {
        let hour = i64::from(OffsetDateTime::now_utc().hour());
        let table = format!(
            r#"
            latitude = 50.1
            longitude = 8.7
            curve = [{{ at = "{:02}:00", percent = 10 }}, {{ at = "{:02}:00", percent = 90 }}]
            scale-percent = {{ "Fake" = 80 }}
            "#,
            (hour + 6) % 24,
            (hour + 18) % 24
        );
        toml::from_str(&table).unwrap()
    }

    #[test]
    fn a_press_on_one_monitor_pauses_the_schedule_for_all() {
        let (a, a_level) = at(50);
        let (b, b_level) = at(50);
        let monitors = Arc::new(FakeMonitors::new(vec![a, b]));
        let presses = Arc::new(Presses::default());
        let curve = ramp_around_now();
        let mut state = schedule::State::default();
        let mut run = |now| {
            let clock = schedule::Clock {
                now,
                offset_on: &|_| time::UtcOffset::UTC,
            };
            schedule::tick(
                &mut state,
                &presses,
                Some(&curve),
                &clock,
                monitors.as_ref(),
                &mut |_| {},
            );
        };
        run(OffsetDateTime::now_utc());
        let followed = *b_level.lock().unwrap();
        assert_ne!(followed, 50, "the schedule set the level first");

        let dynamic: Arc<dyn BrightnessMonitors> = monitors.clone();
        press_with(&dynamic, &following_the_pointer(), &presses, Direction::Up)
            .join()
            .unwrap();
        let pressed = *a_level.lock().unwrap();
        run(OffsetDateTime::now_utc() + time::Duration::hours(2));
        assert_eq!(*a_level.lock().unwrap(), pressed);
        assert_eq!(*b_level.lock().unwrap(), followed);
    }

    #[test]
    fn a_brightness_command_ignores_the_scale() {
        let (answer, level) = at(40);
        let monitors = Arc::new(FakeMonitors::new(vec![answer]));
        let mut config = Config::default();
        config.display.schedule = Some(ramp_around_now());
        let config = Arc::new(RwLock::new(config));
        let outcome = press_once(&monitors, &config, Direction::Up);
        assert_eq!(*level.lock().unwrap(), 50);
        assert_eq!(
            outcome,
            Some(Outcome::Success(Some("Brightness set to 50%".into())))
        );
    }

    struct Switch(AtomicBool);

    impl crate::extension::EnabledStore for Switch {
        fn is_enabled(&self, _: &str) -> bool {
            self.0.load(Ordering::SeqCst)
        }
    }

    fn soon(mut done: impl FnMut() -> bool) -> bool {
        for _ in 0..200 {
            if done() {
                return true;
            }
            std::thread::sleep(Duration::from_millis(10));
        }
        false
    }

    /// Services and their loops, each of which holds the shared presses.
    fn holders(extension: &DisplayExtension) -> usize {
        Arc::strong_count(&extension.presses) - 1
    }

    fn extension() -> DisplayExtension {
        DisplayExtension::new(Arc::new(FakeMonitors::new(vec![])), Arc::default())
    }

    #[test]
    fn the_schedule_runs_while_the_extension_is_enabled() {
        let extension = Arc::new(extension());
        let switch = Arc::new(Switch(AtomicBool::new(true)));
        let mut host = crate::extension::ExtensionHost::new(switch.clone());
        assert!(host.register(extension.clone()).unwrap().is_clean());
        assert_eq!(holders(&extension), 2, "the service and its loop");

        switch.0.store(false, Ordering::SeqCst);
        host.reload_enabled();
        assert!(
            soon(|| holders(&extension) == 0),
            "disabling stops the schedule"
        );

        switch.0.store(true, Ordering::SeqCst);
        host.reload_enabled();
        assert_eq!(holders(&extension), 2);
        switch.0.store(false, Ordering::SeqCst);
        host.reload_enabled();
        assert!(soon(|| holders(&extension) == 0));
    }

    #[test]
    fn the_running_schedule_sets_a_monitor_from_the_config() {
        let (answer, level) = at(100);
        let mut config = Config::default();
        config.display.schedule = Some(
            toml::from_str(
                r#"
                latitude = 50.1
                longitude = 8.7
                curve = [{ at = "12:00", percent = 70 }]
                scale-percent = { "Fake" = 50 }
                "#,
            )
            .unwrap(),
        );
        let extension = DisplayExtension::new(
            Arc::new(FakeMonitors::new(vec![answer])),
            Arc::new(RwLock::new(config)),
        );
        let service = extension.services().remove(0);
        service.start().unwrap();
        assert!(soon(|| *level.lock().unwrap() == 35));
        service.stop();
    }

    #[test]
    fn a_stopped_loop_is_not_revived_by_the_next_start() {
        let extension = extension();
        let first = extension.services().remove(0);
        first.start().unwrap();
        first.stop();
        let second = extension.services().remove(0);
        second.start().unwrap();
        assert!(
            soon(|| holders(&extension) == 3),
            "two services and only the second one's loop"
        );
        second.stop();
        assert!(soon(|| holders(&extension) == 2));
    }

    #[derive(Default)]
    struct Views(Mutex<Vec<crate::protocol::ViewTree>>);

    impl Sink for Views {
        fn push_view(&self, tree: crate::protocol::ViewTree) {
            self.0.lock().unwrap().push(tree);
        }
        fn finish(&self, _outcome: Outcome) {}
    }

    impl Views {
        fn lists(&self) -> Vec<crate::protocol::ListView> {
            self.0
                .lock()
                .unwrap()
                .iter()
                .map(|tree| match &tree.view {
                    crate::protocol::View::List(list) => list.clone(),
                    _ => panic!("not a list"),
                })
                .collect()
        }
    }

    fn one_level_config() -> Arc<RwLock<Config>> {
        let mut config = Config::default();
        config.display.schedule = Some(
            toml::from_str(
                r#"
                latitude = 50.1
                longitude = 8.7
                curve = [{ at = "12:00", percent = 70 }]
                "#,
            )
            .unwrap(),
        );
        Arc::new(RwLock::new(config))
    }

    fn open_status(extension: &DisplayExtension) -> (Arc<Views>, std::thread::JoinHandle<()>) {
        let command = extension.command(COMMAND_STATUS).unwrap();
        let views = Arc::new(Views::default());
        let sink = views.clone();
        let handle = std::thread::spawn(move || {
            command.invoke(&InvocationContext::for_test("display.status", sink));
        });
        (views, handle)
    }

    fn schedule_subtitle(list: &crate::protocol::ListView) -> String {
        list.items
            .iter()
            .find(|item| item.title == "Schedule")
            .and_then(|item| item.subtitle.clone())
            .unwrap()
    }

    #[test]
    fn the_status_shows_the_schedule_first_and_the_monitors_after() {
        let (first, _) = at(62);
        let (second, _) = at(70);
        let extension = DisplayExtension::new(
            Arc::new(FakeMonitors::new(vec![first, second])),
            Arc::default(),
        );
        let (views, handle) = open_status(&extension);
        handle.join().unwrap();
        let lists = views.lists();
        assert_eq!(lists.len(), 2);
        assert!(lists[0].loading);
        assert_eq!(lists[0].items.len(), 1);
        assert!(!lists[1].loading);
        assert_eq!(lists[1].items.len(), 3);
    }

    #[test]
    fn the_status_reads_the_monitors_after_a_running_change() {
        let (answer, level) = at(50);
        let extension =
            DisplayExtension::new(Arc::new(FakeMonitors::new(vec![answer])), Arc::default());
        let bus = lock(&extension.presses.bus);
        let (views, handle) = open_status(&extension);
        assert!(soon(|| views.lists().len() == 1));
        std::thread::sleep(Duration::from_millis(50));
        assert_eq!(views.lists().len(), 1, "waits for the change");
        *level.lock().unwrap() = 80;
        drop(bus);
        handle.join().unwrap();
        let monitor = &views.lists()[1].items[0];
        assert!(matches!(
            monitor.accessories.first(),
            Some(crate::protocol::Accessory::Text { text }) if text == "80%"
        ));
    }

    #[test]
    fn the_status_reads_the_pause_under_the_bus_lock() {
        let extension =
            DisplayExtension::new(Arc::new(FakeMonitors::new(vec![])), one_level_config());
        *lock(&extension.presses.manual) = Some(OffsetDateTime::now_utc());
        let bus = lock(&extension.presses.bus);
        let (views, handle) = open_status(&extension);
        assert!(soon(|| views.lists().len() == 1));
        assert_eq!(schedule_subtitle(&views.lists()[0]), "Paused");
        *lock(&extension.presses.manual) = None;
        drop(bus);
        handle.join().unwrap();
        assert_eq!(schedule_subtitle(&views.lists()[1]), "Following the curve");
    }

    #[test]
    fn the_status_command_is_a_view_that_does_not_repeat() {
        let manifest = manifest();
        let status = manifest
            .commands
            .iter()
            .find(|command| command.id == COMMAND_STATUS)
            .unwrap();
        assert_eq!(status.mode, InvocationMode::View);
        assert!(!status.repeats);
        assert!(manifest
            .commands
            .iter()
            .filter(|command| command.id != COMMAND_STATUS)
            .all(|command| command.repeats));
    }

    #[test]
    fn copy_monitor_name_copies_the_name() {
        let extension = extension();
        let act =
            |item: &str, action: &str| extension.perform_action(item, action, &FormValues::new());
        assert_eq!(
            act("monitor/1/DELL U2717D", status::ACTION_COPY_NAME),
            ActionOutcome::CopyToClipboard("DELL U2717D".into())
        );
        assert_eq!(
            act("monitor/0/LG 27/4K", status::ACTION_COPY_NAME),
            ActionOutcome::CopyToClipboard("LG 27/4K".into())
        );
        assert_eq!(
            act("monitor/0/A", "nope"),
            ActionOutcome::Failed(UNAVAILABLE.into())
        );
        assert_eq!(
            act("schedule", status::ACTION_COPY_NAME),
            ActionOutcome::Failed(UNAVAILABLE.into())
        );
    }

    fn follow_fixture(
        specs: Vec<Spec>,
        points: &[(&str, u8)],
    ) -> (DisplayExtension, Arc<FakeMonitors>) {
        let monitors = Arc::new(FakeMonitors::of(specs));
        let mut config = Config::default();
        config.display.schedule = Some(curve::tests::schedule(points));
        let extension = DisplayExtension::new(monitors.clone(), Arc::new(RwLock::new(config)));
        (extension, monitors)
    }

    fn fixed(now: OffsetDateTime) -> Clock<'static> {
        Clock {
            now,
            offset_on: &curve::tests::utc,
        }
    }

    fn follow_list(outcome: ActionOutcome) -> crate::protocol::ListView {
        match outcome {
            ActionOutcome::Replaced(tree) => match tree.view {
                crate::protocol::View::List(list) => list,
                _ => panic!("not a list"),
            },
            other => panic!("not replaced: {other:?}"),
        }
    }

    fn tags(list: &crate::protocol::ListView) -> Vec<String> {
        list.items
            .iter()
            .flat_map(|item| &item.accessories)
            .filter_map(|accessory| match accessory {
                crate::protocol::Accessory::Tag { text, .. } => Some(text.clone()),
                _ => None,
            })
            .collect()
    }

    const NOON: OffsetDateTime = time::macros::datetime!(2026-12-02 12:00 UTC);

    #[test]
    fn follow_schedule_now_ends_a_pause_early() {
        let (answer, level) = at(70);
        let (extension, _) = follow_fixture(
            vec![answer.into()],
            &[("10:00", 80), ("16:00", 80), ("18:00", 30)],
        );
        *lock(&extension.presses.manual) = Some(NOON);
        let list = follow_list(
            extension.follow_now(&fixed(time::macros::datetime!(2026-12-02 12:05 UTC))),
        );
        assert_eq!(*level.lock().unwrap(), 80);
        assert_eq!(*lock(&extension.presses.manual), None);
        assert_eq!(tags(&list), ["On schedule"]);
        assert_eq!(schedule_subtitle(&list), "Following the curve");
    }

    #[test]
    fn follow_schedule_now_fixes_a_monitor_changed_with_its_buttons() {
        let (answer, level) = at(30);
        let (extension, _) = follow_fixture(vec![answer.into()], &[("noon", 62)]);
        let list = follow_list(extension.follow_now(&fixed(NOON)));
        assert_eq!(*level.lock().unwrap(), 62);
        assert_eq!(tags(&list), ["On schedule"]);
    }

    #[test]
    fn follow_schedule_now_with_no_monitor_answering_still_ends_the_pause() {
        let (extension, _) = follow_fixture(vec![Answer::Silent.into()], &[("noon", 62)]);
        *lock(&extension.presses.manual) = Some(NOON);
        assert_eq!(
            extension.follow_now(&fixed(NOON)),
            ActionOutcome::Failed(NO_MONITOR.into())
        );
        assert_eq!(*lock(&extension.presses.manual), None);
    }

    #[test]
    fn follow_schedule_now_with_every_monitor_refusing() {
        let (extension, _) = follow_fixture(vec![Answer::Refuses(30).into()], &[("noon", 62)]);
        assert_eq!(
            extension.follow_now(&fixed(NOON)),
            ActionOutcome::Failed(REFUSED.into())
        );
    }

    #[test]
    fn follow_schedule_now_without_a_schedule_is_unavailable() {
        let (answer, level) = at(30);
        let extension =
            DisplayExtension::new(Arc::new(FakeMonitors::new(vec![answer])), Arc::default());
        assert_eq!(
            extension.perform_action("schedule", status::ACTION_FOLLOW, &FormValues::new()),
            ActionOutcome::Failed(UNAVAILABLE.into())
        );
        assert_eq!(*level.lock().unwrap(), 30);
    }

    #[test]
    fn a_failed_follow_schedule_now_writes_again_once_the_monitor_answers() {
        let level = Arc::new(Mutex::new(70));
        let monitors = Arc::new(FakeMonitors::of(vec![Answer::Level(level.clone()).into()]));
        let mut config = Config::default();
        config.display.schedule = Some(curve::tests::schedule(&[
            ("10:00", 80),
            ("16:00", 80),
            ("18:00", 30),
        ]));
        let extension = DisplayExtension::new(monitors.clone(), Arc::new(RwLock::new(config)));
        let schedule = schedule_of(&extension.config);
        let mut state = schedule::State::default();
        let mut tick = |now| {
            schedule::tick(
                &mut state,
                &extension.presses,
                schedule.as_ref(),
                &fixed(now),
                monitors.as_ref(),
                &mut |_| {},
            )
        };
        tick(time::macros::datetime!(2026-12-02 10:00 UTC));
        assert_eq!(*level.lock().unwrap(), 80);

        *level.lock().unwrap() = 70;
        *lock(&extension.presses.manual) = Some(NOON);
        monitors.specs.lock().unwrap()[0].answer = Answer::Silent;
        assert_eq!(
            extension.follow_now(&fixed(time::macros::datetime!(2026-12-02 12:05 UTC))),
            ActionOutcome::Failed(NO_MONITOR.into())
        );

        monitors.specs.lock().unwrap()[0].answer = Answer::Level(level.clone());
        tick(time::macros::datetime!(2026-12-02 12:06 UTC));
        assert_eq!(*level.lock().unwrap(), 80);
    }

    #[test]
    fn the_curve_moves_on_after_follow_schedule_now() {
        let (answer, level) = at(30);
        let (extension, monitors) =
            follow_fixture(vec![answer.into()], &[("08:00", 40), ("10:00", 80)]);
        follow_list(extension.follow_now(&fixed(time::macros::datetime!(2026-12-02 09:00 UTC))));
        assert_eq!(*level.lock().unwrap(), 60);
        let schedule = schedule_of(&extension.config);
        schedule::tick(
            &mut schedule::State::default(),
            &extension.presses,
            schedule.as_ref(),
            &fixed(time::macros::datetime!(2026-12-02 09:30 UTC)),
            monitors.as_ref(),
            &mut |_| {},
        );
        assert_eq!(*level.lock().unwrap(), 70);
    }

    #[test]
    fn the_extension_declares_its_service() {
        assert!(manifest().services);
        assert_eq!(extension().services().len(), 1);
    }

    #[test]
    fn two_monitors_report_both_levels() {
        let (low, _) = at(30);
        let (high, _) = at(60);
        let (outcome, _) = run(vec![low, high], Direction::Up);
        assert_eq!(
            outcome,
            Outcome::Success(Some("Brightness set to 40% and 70%".into()))
        );
    }

    #[test]
    fn no_monitor_answering_says_to_turn_on_ddc_ci() {
        let (outcome, lines) = run(vec![Answer::Silent], Direction::Up);
        assert_eq!(outcome, Outcome::Failure(NO_MONITOR.into()));
        assert_eq!(lines, ["brightness: Fake did not answer: timeout"]);
        let (outcome, _) = run(vec![], Direction::Up);
        assert_eq!(outcome, Outcome::Failure(NO_MONITOR.into()));
    }

    #[test]
    fn every_monitor_refusing_fails_and_logs_each() {
        let (outcome, lines) = run(
            vec![Answer::Refuses(50), Answer::Refuses(20)],
            Direction::Down,
        );
        assert_eq!(outcome, Outcome::Failure(REFUSED.into()));
        assert_eq!(lines.len(), 2);
    }

    #[test]
    fn one_of_two_refusing_reports_the_one_that_changed() {
        let (answer, level) = at(60);
        let (outcome, lines) = run(vec![answer, Answer::Refuses(10)], Direction::Up);
        assert_eq!(
            outcome,
            Outcome::Success(Some("Brightness set to 70%".into()))
        );
        assert_eq!(*level.lock().unwrap(), 70);
        assert_eq!(lines, ["brightness: Fake refused: rejected"]);
    }

    fn level(value: u16) -> Level {
        Level {
            value,
            maximum: 100,
        }
    }

    #[test]
    fn two_monitors_each_step_from_their_own_level() {
        assert_eq!(stepped(level(30), 1), Some(40));
        assert_eq!(stepped(level(60), 1), Some(70));
    }

    #[test]
    fn a_step_stops_at_the_top() {
        let once = stepped(level(95), 1).unwrap();
        assert_eq!(once, 100);
        assert_eq!(stepped(level(once), 1), Some(100));
    }

    #[test]
    fn a_step_stops_at_the_bottom() {
        assert_eq!(stepped(level(0), -1), Some(0));
        assert_eq!(stepped(level(4), -1), Some(0));
    }

    #[test]
    fn a_step_is_a_tenth_of_the_monitors_own_range() {
        let small = Level {
            value: 25,
            maximum: 50,
        };
        assert_eq!(stepped(small, 1), Some(30));
        assert_eq!(percent(30, 50), 60);
        let tiny = Level {
            value: 2,
            maximum: 5,
        };
        assert_eq!(stepped(tiny, -1), Some(1));
    }

    #[test]
    fn several_tenths_apply_at_once_and_clamp() {
        assert_eq!(stepped(level(50), 3), Some(80));
        assert_eq!(stepped(level(50), 7), Some(100));
        assert_eq!(stepped(level(50), -9), Some(0));
    }

    #[test]
    fn a_monitor_without_a_range_does_not_answer() {
        let none = Level {
            value: 0,
            maximum: 0,
        };
        assert_eq!(stepped(none, 1), None);
    }

    #[test]
    fn one_level_is_named_once() {
        assert_eq!(message(&[60, 60]), "Brightness set to 60%");
    }

    #[test]
    fn different_levels_are_listed_lowest_first() {
        assert_eq!(message(&[70, 40]), "Brightness set to 40% and 70%");
        assert_eq!(
            message(&[70, 30, 50]),
            "Brightness set to 30%, 50%, and 70%"
        );
    }
}
