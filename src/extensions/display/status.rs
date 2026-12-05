//! The `Display Status` view: each monitor beside what the schedule wants
//! for it, and the schedule's state. Pure: the caller brings the readings.

use time::{Date, OffsetDateTime, UtcOffset};

use super::curve::{level_at, resume_after, sun_times, today, window};
use super::percent;
use super::schedule::{scaled, Clock};
use crate::config::{Anchor, ScheduleTable};
use crate::extension::NAMED_ICON;
use crate::platform::Level;
use crate::protocol::{
    Accessory, Action, ItemDetail, ListItem, ListView, Metadata, Section, TagRole, View, ViewTree,
};

const MONITORS: &str = "monitors";
const SCHEDULE: &str = "schedule";
const SCHEDULE_ITEM: &str = "schedule";
const MONITOR_ITEM: &str = "monitor/";
const NO_MONITORS_ITEM: &str = "no-monitors";
pub const ACTION_COPY_NAME: &str = "copy-name";
pub const ACTION_FOLLOW: &str = "follow-schedule";

pub struct Reading {
    pub name: String,
    /// `None` for a monitor that did not answer or reports no range.
    pub level: Option<Level>,
}

impl Reading {
    pub fn new(name: String, level: Option<Level>) -> Self {
        Self {
            name,
            level: level.filter(|level| level.maximum > 0),
        }
    }
}

enum State {
    Off,
    NoLevel,
    Following(u8),
    Paused(u8, Option<OffsetDateTime>),
}

impl State {
    fn level(&self) -> Option<u8> {
        match self {
            Self::Following(level) | Self::Paused(level, _) => Some(*level),
            Self::Off | Self::NoLevel => None,
        }
    }
}

fn state(
    schedule: Option<&ScheduleTable>,
    manual: Option<OffsetDateTime>,
    clock: &Clock<'_>,
) -> State {
    let Some(schedule) = schedule else {
        return State::Off;
    };
    let points = window(schedule, clock.now, clock.offset_on);
    let Some(level) = level_at(&points, clock.now) else {
        return State::NoLevel;
    };
    match manual.map(|since| resume_after(&points, since)) {
        Some(resume) if resume.is_none_or(|resume| resume > clock.now) => {
            State::Paused(level, resume)
        }
        _ => State::Following(level),
    }
}

/// The curve's level now, which "Follow schedule now" applies.
pub fn level_now(schedule: Option<&ScheduleTable>, clock: &Clock<'_>) -> Option<u8> {
    state(schedule, None, clock).level()
}

fn follow(state: &State) -> Option<Action> {
    state
        .level()
        .map(|_| action(ACTION_FOLLOW, "Follow schedule now"))
}

/// `readings: None` is the list shown while the monitors are still read.
pub fn view(
    schedule: Option<&ScheduleTable>,
    manual: Option<OffsetDateTime>,
    clock: &Clock<'_>,
    readings: Option<&[Reading]>,
) -> ViewTree {
    let state = state(schedule, manual, clock);
    let mut items = Vec::new();
    match readings {
        Some([]) => items.push(ListItem {
            id: NO_MONITORS_ITEM.into(),
            title: "No external monitors found".into(),
            icon: Some(icon("monitor")),
            section: Some(MONITORS.into()),
            ..ListItem::default()
        }),
        Some(readings) => items.extend(
            readings
                .iter()
                .enumerate()
                .map(|(index, reading)| monitor_row(index, reading, schedule, &state)),
        ),
        None => {}
    }
    items.push(schedule_row(schedule, &state, clock));
    ViewTree::new(View::List(ListView {
        loading: readings.is_none(),
        sections: vec![section(MONITORS, "Monitors"), section(SCHEDULE, "Schedule")],
        detail_pane: true,
        items,
        ..ListView::default()
    }))
}

fn section(id: &str, title: &str) -> Section {
    Section {
        id: id.into(),
        title: title.into(),
        subtitle: None,
    }
}

fn icon(name: &str) -> String {
    format!("{NAMED_ICON}{name}")
}

fn text(text: String) -> Accessory {
    Accessory::Text { text }
}

fn tag(text: &str, role: TagRole) -> Accessory {
    Accessory::Tag {
        text: text.into(),
        role,
    }
}

fn pair(label: &str, value: String) -> Metadata {
    Metadata {
        label: label.into(),
        value,
    }
}

fn percent_text(value: u16, maximum: u16) -> String {
    format!("{}%", percent(value, maximum))
}

fn monitor_id(index: usize, name: &str) -> String {
    format!("{MONITOR_ITEM}{index}/{name}")
}

/// The name in an id from `monitor_id`.
pub fn monitor_name(item_id: &str) -> Option<&str> {
    let (_, name) = item_id.strip_prefix(MONITOR_ITEM)?.split_once('/')?;
    Some(name)
}

fn action(id: &str, title: &str) -> Action {
    Action {
        id: id.into(),
        title: title.into(),
        ..Action::default()
    }
}

fn monitor_row(
    index: usize,
    reading: &Reading,
    schedule: Option<&ScheduleTable>,
    state: &State,
) -> ListItem {
    let mut accessories = Vec::new();
    let mut metadata = Vec::new();
    match reading.level {
        None => accessories.push(tag("Not answering", TagRole::Danger)),
        Some(level) => {
            accessories.push(text(percent_text(level.value, level.maximum)));
            metadata.push(pair("Brightness", percent_text(level.value, level.maximum)));
            if let (Some(schedule), Some(curve)) = (schedule, state.level()) {
                let scale = schedule.scale(&reading.name);
                let wanted = scaled(level.maximum, curve, scale);
                let wanted_text = percent_text(wanted, level.maximum);
                accessories.push(if wanted == level.value {
                    tag("On schedule", TagRole::Accent)
                } else {
                    let role = match state {
                        State::Paused(..) => TagRole::Muted,
                        _ => TagRole::Danger,
                    };
                    tag(&format!("Scheduled {wanted_text}"), role)
                });
                metadata.push(pair("Scheduled", wanted_text));
                metadata.push(pair("Scale", format!("{scale}%")));
            }
        }
    }
    ListItem {
        id: monitor_id(index, &reading.name),
        title: reading.name.clone(),
        icon: Some(icon("monitor")),
        section: Some(MONITORS.into()),
        accessories,
        detail: Some(ItemDetail {
            metadata,
            ..ItemDetail::default()
        }),
        actions: std::iter::once(action(ACTION_COPY_NAME, "Copy monitor name"))
            .chain(follow(state))
            .collect(),
        ..ListItem::default()
    }
}

fn schedule_row(schedule: Option<&ScheduleTable>, state: &State, clock: &Clock<'_>) -> ListItem {
    let subtitle = match state {
        State::Off => "Off".to_string(),
        State::NoLevel => "No points near today".to_string(),
        State::Following(_) => "Following the curve".to_string(),
        State::Paused(_, None) => "Paused".to_string(),
        State::Paused(_, Some(resume)) => format!("Paused until {}", when(*resume, clock)),
    };
    let accessories = state
        .level()
        .map(|level| text(format!("{level}% now")))
        .into_iter()
        .collect();
    let detail = match schedule {
        None => ItemDetail {
            markdown: "Set brightness through the day with a schedule in the config file.".into(),
            ..ItemDetail::default()
        },
        Some(schedule) => ItemDetail {
            metadata: schedule_metadata(schedule, state, clock),
            ..ItemDetail::default()
        },
    };
    ListItem {
        id: SCHEDULE_ITEM.into(),
        title: "Schedule".into(),
        subtitle: Some(subtitle),
        icon: Some(icon("calendar-clock")),
        actions: follow(state).into_iter().collect(),
        section: Some(SCHEDULE.into()),
        accessories,
        detail: Some(detail),
        ..ListItem::default()
    }
}

fn schedule_metadata(schedule: &ScheduleTable, state: &State, clock: &Clock<'_>) -> Vec<Metadata> {
    let mut metadata = Vec::new();
    if let Some(level) = state.level() {
        metadata.push(pair("Now", format!("{level}%")));
    }
    metadata.push(pair(
        "Location",
        format!("{}, {}", schedule.latitude, schedule.longitude),
    ));
    let day = local(clock.now, clock.offset_on).date();
    let sun = sun_times(schedule, day, (clock.offset_on)(day));
    let none = || "None today".to_string();
    metadata.push(pair(
        "Sunrise",
        sun.map_or_else(none, |(sunrise, _)| clock_time(sunrise, clock.offset_on)),
    ));
    metadata.push(pair(
        "Sunset",
        sun.map_or_else(none, |(_, sunset)| clock_time(sunset, clock.offset_on)),
    ));
    for (at, point) in today(schedule, clock.now, clock.offset_on) {
        let value = match point.at {
            Anchor::Clock(_) => format!("{}%", point.percent),
            Anchor::Sun { .. } => format!("{}% ({})", point.percent, point.at),
        };
        metadata.push(pair(&clock_time(at, clock.offset_on), value));
    }
    metadata
}

fn local(at: OffsetDateTime, offset_on: &dyn Fn(Date) -> UtcOffset) -> OffsetDateTime {
    at.to_offset(offset_on(at.date()))
}

fn clock_time(at: OffsetDateTime, offset_on: &dyn Fn(Date) -> UtcOffset) -> String {
    let at = local(at, offset_on);
    format!("{:02}:{:02}", at.hour(), at.minute())
}

/// "16:00" today, "tomorrow 06:00", otherwise the weekday.
fn when(at: OffsetDateTime, clock: &Clock<'_>) -> String {
    let day = local(at, clock.offset_on).date();
    let today = local(clock.now, clock.offset_on).date();
    let time = clock_time(at, clock.offset_on);
    if day == today {
        time
    } else if today.next_day() == Some(day) {
        format!("tomorrow {time}")
    } else {
        format!("{} {time}", day.weekday())
    }
}

#[cfg(test)]
mod tests {
    use super::super::curve::tests::{schedule, schedule_at, utc};
    use super::*;
    use time::macros::datetime;

    fn clock(now: OffsetDateTime) -> Clock<'static> {
        Clock {
            now,
            offset_on: &utc,
        }
    }

    fn reading(name: &str, value: u16) -> Reading {
        Reading::new(
            name.into(),
            Some(Level {
                value,
                maximum: 100,
            }),
        )
    }

    fn list(tree: ViewTree) -> ListView {
        match tree.view {
            View::List(list) => list,
            _ => panic!("not a list"),
        }
    }

    fn row<'a>(list: &'a ListView, title: &str) -> &'a ListItem {
        list.items
            .iter()
            .find(|item| item.title == title)
            .unwrap_or_else(|| panic!("no row {title}"))
    }

    fn texts(item: &ListItem) -> Vec<String> {
        item.accessories
            .iter()
            .map(|accessory| match accessory {
                Accessory::Text { text } => text.clone(),
                Accessory::Tag { text, role } => format!("{text} [{role:?}]"),
                _ => String::new(),
            })
            .collect()
    }

    fn metadata(item: &ListItem) -> Vec<(String, String)> {
        item.detail
            .as_ref()
            .unwrap()
            .metadata
            .iter()
            .map(|pair| (pair.label.clone(), pair.value.clone()))
            .collect()
    }

    fn subtitle(list: &ListView) -> String {
        row(list, "Schedule").subtitle.clone().unwrap()
    }

    const NOON: OffsetDateTime = datetime!(2026-12-02 12:00 UTC);

    #[test]
    fn two_monitors_show_their_levels() {
        let readings = [reading("DELL U4025QW", 62), reading("DELL U2717D", 70)];
        let list = list(view(None, None, &clock(NOON), Some(&readings)));
        assert_eq!(texts(row(&list, "DELL U4025QW")), ["62%"]);
        assert_eq!(texts(row(&list, "DELL U2717D")), ["70%"]);
        assert_eq!(row(&list, "DELL U2717D").section.as_deref(), Some(MONITORS));
        assert!(!list.loading);
        assert!(list.detail_pane);
    }

    #[test]
    fn a_monitor_that_does_not_answer_says_so() {
        let readings = [
            Reading::new("Silent".into(), None),
            Reading::new(
                "No range".into(),
                Some(Level {
                    value: 0,
                    maximum: 0,
                }),
            ),
        ];
        let curve = schedule(&[("noon", 50)]);
        let list = list(view(Some(&curve), None, &clock(NOON), Some(&readings)));
        assert_eq!(texts(row(&list, "Silent")), ["Not answering [Danger]"]);
        assert_eq!(texts(row(&list, "No range")), ["Not answering [Danger]"]);
    }

    #[test]
    fn no_external_monitor_has_one_row() {
        let list = list(view(None, None, &clock(NOON), Some(&[])));
        let item = row(&list, "No external monitors found");
        assert_eq!(item.section.as_deref(), Some(MONITORS));
        assert_eq!(list.items.len(), 2);
    }

    #[test]
    fn a_monitor_on_the_schedule() {
        let curve = schedule(&[("noon", 62)]);
        let list = list(view(
            Some(&curve),
            None,
            &clock(NOON),
            Some(&[reading("A", 62)]),
        ));
        assert_eq!(texts(row(&list, "A")), ["62%", "On schedule [Accent]"]);
    }

    #[test]
    fn a_scaled_monitor_on_the_schedule_and_its_detail() {
        let mut curve = schedule(&[("noon", 50)]);
        curve.scale_percent.insert("DELL U2717D".into(), 80);
        let list = list(view(
            Some(&curve),
            None,
            &clock(NOON),
            Some(&[reading("DELL U2717D", 40)]),
        ));
        let item = row(&list, "DELL U2717D");
        assert_eq!(texts(item), ["40%", "On schedule [Accent]"]);
        assert_eq!(
            metadata(item),
            [
                ("Brightness".into(), "40%".into()),
                ("Scheduled".into(), "40%".into()),
                ("Scale".into(), "80%".into()),
            ]
        );
    }

    #[test]
    fn a_monitor_changed_with_its_own_buttons() {
        let curve = schedule(&[("noon", 62)]);
        let list = list(view(
            Some(&curve),
            None,
            &clock(NOON),
            Some(&[reading("A", 30)]),
        ));
        assert_eq!(texts(row(&list, "A")), ["30%", "Scheduled 62% [Danger]"]);
    }

    #[test]
    fn a_monitor_off_the_curve_during_a_pause() {
        let curve = schedule(&[("10:00", 50), ("16:00", 50), ("18:00", 30)]);
        let list = list(view(
            Some(&curve),
            Some(datetime!(2026-12-02 11:00 UTC)),
            &clock(NOON),
            Some(&[reading("A", 60)]),
        ));
        assert_eq!(texts(row(&list, "A")), ["60%", "Scheduled 50% [Muted]"]);
    }

    #[test]
    fn no_schedule() {
        let list = list(view(None, None, &clock(NOON), Some(&[reading("A", 60)])));
        assert_eq!(texts(row(&list, "A")), ["60%"]);
        assert_eq!(
            metadata(row(&list, "A")),
            [("Brightness".into(), "60%".into())]
        );
        let schedule_row = row(&list, "Schedule");
        assert_eq!(subtitle(&list), "Off");
        assert!(schedule_row.accessories.is_empty());
        assert_eq!(
            schedule_row.detail.as_ref().unwrap().markdown,
            "Set brightness through the day with a schedule in the config file."
        );
    }

    #[test]
    fn following_the_curve() {
        let curve = schedule(&[("noon", 62)]);
        let list = list(view(Some(&curve), None, &clock(NOON), Some(&[])));
        assert_eq!(subtitle(&list), "Following the curve");
        assert_eq!(texts(row(&list, "Schedule")), ["62% now"]);
    }

    #[test]
    fn paused_until_later_today() {
        let curve = schedule(&[("10:00", 80), ("16:00", 80), ("18:00", 30)]);
        let list = list(view(
            Some(&curve),
            Some(datetime!(2026-12-02 12:00 UTC)),
            &clock(datetime!(2026-12-02 12:05 UTC)),
            Some(&[]),
        ));
        assert_eq!(subtitle(&list), "Paused until 16:00");
        assert_eq!(texts(row(&list, "Schedule")), ["80% now"]);
    }

    #[test]
    fn paused_until_tomorrow() {
        let curve = schedule(&[("16:00", 80), ("18:00", 30), ("06:00", 30), ("08:00", 80)]);
        let list = list(view(
            Some(&curve),
            Some(datetime!(2026-12-02 17:00 UTC)),
            &clock(datetime!(2026-12-02 17:05 UTC)),
            Some(&[]),
        ));
        assert_eq!(subtitle(&list), "Paused until tomorrow 06:00");
    }

    #[test]
    fn a_resume_two_days_ahead_reads_its_weekday() {
        let resume = datetime!(2026-12-06 06:00 UTC);
        assert_eq!(
            when(resume, &clock(datetime!(2026-12-04 17:00 UTC))),
            "Sunday 06:00"
        );
        assert_eq!(
            when(resume, &clock(datetime!(2026-12-05 17:00 UTC))),
            "tomorrow 06:00"
        );
        assert_eq!(
            when(resume, &clock(datetime!(2026-12-06 01:00 UTC))),
            "06:00"
        );
    }

    #[test]
    fn a_pause_whose_end_has_passed_shows_as_following() {
        let curve = schedule(&[("10:00", 80), ("16:00", 80), ("18:00", 30)]);
        let list = list(view(
            Some(&curve),
            Some(datetime!(2026-12-02 12:00 UTC)),
            &clock(datetime!(2026-12-02 16:00:02 UTC)),
            Some(&[]),
        ));
        assert_eq!(subtitle(&list), "Following the curve");
    }

    #[test]
    fn paused_on_a_curve_with_one_level() {
        let curve = schedule(&[("08:00", 70), ("20:00", 70)]);
        let list = list(view(Some(&curve), Some(NOON), &clock(NOON), Some(&[])));
        assert_eq!(subtitle(&list), "Paused");
    }

    #[test]
    fn polar_night_with_only_sun_points() {
        let curve = schedule_at((69.65, 18.96), &[("sunrise", 80), ("sunset", 30)]);
        let now = datetime!(2026-12-15 10:00 UTC);
        let list = list(view(
            Some(&curve),
            None,
            &clock(now),
            Some(&[reading("A", 50)]),
        ));
        assert_eq!(subtitle(&list), "No points near today");
        assert_eq!(texts(row(&list, "A")), ["50%"]);
        assert!(texts(row(&list, "Schedule")).is_empty());
    }

    #[test]
    fn todays_points_in_the_schedule_detail() {
        let curve = schedule(&[("23:00", 20), ("sunset-30m", 55)]);
        let list = list(view(Some(&curve), None, &clock(NOON), Some(&[])));
        let pairs = metadata(row(&list, "Schedule"));
        let sunset = pairs.iter().find(|(label, _)| label == "Sunset").unwrap();
        let points: Vec<_> = pairs.iter().skip(4).cloned().collect();
        assert_eq!(points.len(), 2, "{pairs:?}");
        assert_eq!(points[0].1, "55% (sunset-30m)");
        assert_eq!(points[1], ("23:00".into(), "20%".into()));
        let (hour, minute) = sunset.1.split_once(':').unwrap();
        let sunset_minutes: i32 =
            hour.parse::<i32>().unwrap() * 60 + minute.parse::<i32>().unwrap();
        let (hour, minute) = points[0].0.split_once(':').unwrap();
        let point_minutes: i32 = hour.parse::<i32>().unwrap() * 60 + minute.parse::<i32>().unwrap();
        assert_eq!(sunset_minutes - point_minutes, 30);
        assert_eq!(pairs[1], ("Location".into(), "50.11, 8.68".into()));
    }

    #[test]
    fn a_day_without_sunrise_in_the_schedule_detail() {
        let curve = schedule_at((69.65, 18.96), &[("sunrise", 80), ("23:00", 20)]);
        let now = datetime!(2026-12-15 10:00 UTC);
        let list = list(view(Some(&curve), None, &clock(now), Some(&[])));
        let pairs = metadata(row(&list, "Schedule"));
        assert!(pairs.contains(&("Sunrise".into(), "None today".into())));
        assert!(pairs.contains(&("Sunset".into(), "None today".into())));
        assert_eq!(pairs.last(), Some(&("23:00".into(), "20%".into())));
        assert_eq!(
            pairs
                .iter()
                .filter(|(_, value)| value.ends_with('%'))
                .count(),
            2
        );
    }

    #[test]
    fn the_loading_list_holds_only_the_schedule_row() {
        let curve = schedule(&[("noon", 62)]);
        let list = list(view(Some(&curve), None, &clock(NOON), None));
        assert!(list.loading);
        assert_eq!(list.items.len(), 1);
        assert_eq!(list.items[0].id, SCHEDULE_ITEM);
    }

    #[test]
    fn two_monitors_of_one_model_get_different_ids() {
        let readings = [reading("DELL U2717D", 40), reading("DELL U2717D", 40)];
        let list = list(view(None, None, &clock(NOON), Some(&readings)));
        assert_ne!(list.items[0].id, list.items[1].id);
        assert_eq!(monitor_name(&list.items[1].id), Some("DELL U2717D"));
    }

    #[test]
    fn a_monitor_row_copies_its_name_first() {
        let readings = [reading("A", 50), Reading::new("Silent".into(), None)];
        let list = list(view(None, None, &clock(NOON), Some(&readings)));
        for title in ["A", "Silent"] {
            let actions = &row(&list, title).actions;
            assert_eq!(actions[0].id, ACTION_COPY_NAME);
            assert_eq!(actions[0].title, "Copy monitor name");
            assert_eq!(monitor_name(&row(&list, title).id), Some(title));
        }
    }

    #[test]
    fn follow_schedule_now_is_offered_while_the_curve_has_a_level() {
        let curve = schedule(&[("noon", 62)]);
        let list = list(view(
            Some(&curve),
            Some(NOON),
            &clock(NOON),
            Some(&[reading("A", 50)]),
        ));
        let ids = |title| -> Vec<String> {
            row(&list, title)
                .actions
                .iter()
                .map(|action| action.id.clone())
                .collect()
        };
        assert_eq!(ids("Schedule"), [ACTION_FOLLOW]);
        assert_eq!(ids("A"), [ACTION_COPY_NAME, ACTION_FOLLOW]);
        assert_eq!(
            row(&list, "Schedule").actions[0].title,
            "Follow schedule now"
        );
    }

    #[test]
    fn follow_schedule_now_is_not_offered_without_a_level() {
        let polar = schedule_at((69.65, 18.96), &[("sunrise", 80), ("sunset", 30)]);
        let dark = datetime!(2026-12-15 10:00 UTC);
        for (schedule, now) in [(None, NOON), (Some(&polar), dark)] {
            let list = list(view(schedule, None, &clock(now), Some(&[reading("A", 50)])));
            assert!(row(&list, "Schedule").actions.is_empty());
            assert_eq!(row(&list, "A").actions.len(), 1);
            assert_eq!(level_now(schedule, &clock(now)), None);
        }
    }

    #[test]
    fn a_name_with_a_slash_survives_the_id() {
        assert_eq!(monitor_name(&monitor_id(3, "LG 27/4K")), Some("LG 27/4K"));
        assert_eq!(monitor_name(SCHEDULE_ITEM), None);
    }
}
