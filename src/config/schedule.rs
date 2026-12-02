//! The `display.schedule` table: a brightness curve through the day.

use std::collections::BTreeMap;
use std::fmt;
use std::str::FromStr;

use schemars::{json_schema, JsonSchema, Schema, SchemaGenerator};
use serde::de::Error as _;
use serde::{Deserialize, Deserializer, Serialize, Serializer};

const AT_PATTERN: &str = r"^(([01]\d|2[0-3]):[0-5]\d|(sunrise|noon|sunset)([+-](([01]?\d|2[0-3])h([0-5]?\dm)?|\d{1,3}m))?)$";

const AT_PROBLEM: &str = r#"at must be a time like "23:00", or sunrise, noon, or sunset with an offset like "sunset-30m""#;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "kebab-case")]
pub struct ScheduleTable {
    /// Where you are, in degrees north of the equator. South is negative.
    #[serde(deserialize_with = "latitude")]
    #[schemars(range(min = -90, max = 90))]
    pub latitude: f64,
    /// Where you are, in degrees east of Greenwich. West is negative.
    #[serde(deserialize_with = "longitude")]
    #[schemars(range(min = -180, max = 180))]
    pub longitude: f64,
    /// The points of the curve, in any order. Brightness moves in a straight
    /// line from each point to the next, also over midnight.
    #[serde(deserialize_with = "curve")]
    #[schemars(length(min = 1))]
    pub curve: Vec<CurvePoint>,
    /// How much of the curve's level each monitor gets, from 1 to 100, keyed
    /// by the monitor's name as your display settings show it. A monitor not
    /// named gets 100.
    #[serde(
        default,
        deserialize_with = "scales",
        skip_serializing_if = "BTreeMap::is_empty"
    )]
    #[schemars(schema_with = "scales_schema")]
    pub scale_percent: BTreeMap<String, u8>,
}

impl ScheduleTable {
    pub fn scale(&self, monitor: &str) -> u8 {
        let wanted = monitor.to_lowercase();
        self.scale_percent
            .iter()
            .find(|(name, _)| name.to_lowercase() == wanted)
            .map_or(100, |(_, scale)| *scale)
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct CurvePoint {
    /// When the point falls: a time like "23:00", or sunrise, noon, or sunset
    /// with an optional offset like "sunset-30m" or "sunrise+1h".
    #[schemars(schema_with = "at_schema")]
    pub at: Anchor,
    /// Brightness at this point, from 0 to 100.
    #[serde(deserialize_with = "percent")]
    #[schemars(range(min = 0, max = 100))]
    pub percent: u8,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SunEvent {
    Sunrise,
    Noon,
    Sunset,
}

impl SunEvent {
    const ALL: [(SunEvent, &'static str); 3] = [
        (SunEvent::Sunrise, "sunrise"),
        (SunEvent::Noon, "noon"),
        (SunEvent::Sunset, "sunset"),
    ];
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Anchor {
    Clock(time::Time),
    Sun {
        event: SunEvent,
        offset_minutes: i32,
    },
}

#[derive(Debug, PartialEq, Eq, thiserror::Error)]
#[error("{AT_PROBLEM}")]
pub struct AnchorError;

impl FromStr for Anchor {
    type Err = AnchorError;

    fn from_str(text: &str) -> Result<Self, Self::Err> {
        for (event, name) in SunEvent::ALL {
            if let Some(rest) = text.strip_prefix(name) {
                return Ok(Anchor::Sun {
                    event,
                    offset_minutes: offset(rest).ok_or(AnchorError)?,
                });
            }
        }
        clock(text).map(Anchor::Clock).ok_or(AnchorError)
    }
}

fn clock(text: &str) -> Option<time::Time> {
    let (hour, minute) = text.split_once(':')?;
    if hour.len() != 2 || minute.len() != 2 {
        return None;
    }
    time::Time::from_hms(
        number(hour, 2, 23)?.try_into().ok()?,
        number(minute, 2, 59)?.try_into().ok()?,
        0,
    )
    .ok()
}

/// `""`, or a sign and `<n>h`, `<n>m`, or `<n>h<n>m`, as signed minutes.
/// Stays under a day, which the curve's window of days relies on.
fn offset(text: &str) -> Option<i32> {
    if text.is_empty() {
        return Some(0);
    }
    let (sign, rest) = match text.split_at_checked(1)? {
        ("+", rest) => (1, rest),
        ("-", rest) => (-1, rest),
        _ => return None,
    };
    let minutes = match rest.split_once('h') {
        Some((hours, "")) => number(hours, 2, 23)? * 60,
        Some((hours, minutes)) => {
            number(hours, 2, 23)? * 60 + number(minutes.strip_suffix('m')?, 2, 59)?
        }
        None => number(rest.strip_suffix('m')?, 3, 999)?,
    };
    Some(sign * minutes)
}

fn number(digits: &str, longest: usize, highest: i32) -> Option<i32> {
    if digits.is_empty()
        || digits.len() > longest
        || !digits.bytes().all(|byte| byte.is_ascii_digit())
    {
        return None;
    }
    digits.parse().ok().filter(|value| *value <= highest)
}

impl fmt::Display for Anchor {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match *self {
            Anchor::Clock(time) => write!(f, "{:02}:{:02}", time.hour(), time.minute()),
            Anchor::Sun {
                event,
                offset_minutes,
            } => {
                let name = SunEvent::ALL
                    .iter()
                    .find(|(candidate, _)| *candidate == event)
                    .map_or("", |(_, name)| name);
                f.write_str(name)?;
                if offset_minutes == 0 {
                    return Ok(());
                }
                f.write_str(if offset_minutes < 0 { "-" } else { "+" })?;
                let (hours, minutes) = (offset_minutes.abs() / 60, offset_minutes.abs() % 60);
                if hours > 0 {
                    write!(f, "{hours}h")?;
                }
                if minutes > 0 {
                    write!(f, "{minutes}m")?;
                }
                Ok(())
            }
        }
    }
}

impl Serialize for Anchor {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        serializer.collect_str(self)
    }
}

impl<'de> Deserialize<'de> for Anchor {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        String::deserialize(deserializer)?
            .parse()
            .map_err(D::Error::custom)
    }
}

fn at_schema(_: &mut SchemaGenerator) -> Schema {
    json_schema!({ "type": "string", "pattern": AT_PATTERN })
}

fn scales_schema(_: &mut SchemaGenerator) -> Schema {
    json_schema!({
        "type": "object",
        "additionalProperties": { "type": "integer", "minimum": 1, "maximum": 100 }
    })
}

fn latitude<'de, D: Deserializer<'de>>(deserializer: D) -> Result<f64, D::Error> {
    degrees(deserializer, 90.0, "latitude must be from -90 to 90")
}

fn longitude<'de, D: Deserializer<'de>>(deserializer: D) -> Result<f64, D::Error> {
    degrees(deserializer, 180.0, "longitude must be from -180 to 180")
}

fn degrees<'de, D: Deserializer<'de>>(
    deserializer: D,
    limit: f64,
    problem: &str,
) -> Result<f64, D::Error> {
    let value = f64::deserialize(deserializer)?;
    if (-limit..=limit).contains(&value) {
        Ok(value)
    } else {
        Err(D::Error::custom(problem))
    }
}

fn percent<'de, D: Deserializer<'de>>(deserializer: D) -> Result<u8, D::Error> {
    u8::try_from(i64::deserialize(deserializer)?)
        .ok()
        .filter(|value| *value <= 100)
        .ok_or_else(|| D::Error::custom("percent must be from 0 to 100"))
}

fn curve<'de, D: Deserializer<'de>>(deserializer: D) -> Result<Vec<CurvePoint>, D::Error> {
    let points = Vec::<CurvePoint>::deserialize(deserializer)?;
    if points.is_empty() {
        return Err(D::Error::custom("curve needs at least one point"));
    }
    for (index, point) in points.iter().enumerate() {
        if points[..index].iter().any(|earlier| earlier.at == point.at) {
            return Err(D::Error::custom(format!(
                "at is the same for two points: {}",
                point.at
            )));
        }
    }
    Ok(points)
}

fn scales<'de, D: Deserializer<'de>>(deserializer: D) -> Result<BTreeMap<String, u8>, D::Error> {
    BTreeMap::<String, i64>::deserialize(deserializer)?
        .into_iter()
        .map(|(name, value)| {
            u8::try_from(value)
                .ok()
                .filter(|scale| (1..=100).contains(scale))
                .map(|scale| (name, scale))
                .ok_or_else(|| D::Error::custom("scale-percent must be from 1 to 100"))
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sun(event: SunEvent, offset_minutes: i32) -> Anchor {
        Anchor::Sun {
            event,
            offset_minutes,
        }
    }

    #[test]
    fn a_clock_time_and_sun_events_are_read() {
        assert_eq!(
            "23:00".parse(),
            Ok(Anchor::Clock(time::Time::from_hms(23, 0, 0).unwrap()))
        );
        assert_eq!("sunrise".parse(), Ok(sun(SunEvent::Sunrise, 0)));
        assert_eq!("noon+1h30m".parse(), Ok(sun(SunEvent::Noon, 90)));
        assert_eq!("sunset-30m".parse(), Ok(sun(SunEvent::Sunset, -30)));
    }

    #[test]
    fn an_anchor_is_written_back_as_it_was_read() {
        for text in [
            "23:00",
            "06:05",
            "sunrise",
            "noon+1h30m",
            "sunset-30m",
            "sunrise+2h",
        ] {
            assert_eq!(text.parse::<Anchor>().unwrap().to_string(), text);
        }
    }

    #[test]
    fn the_same_offset_in_other_units_is_the_same_anchor() {
        assert_eq!(
            "sunrise+1h".parse::<Anchor>(),
            "sunrise+60m".parse::<Anchor>()
        );
    }

    #[test]
    fn anything_else_is_refused_with_the_at_problem() {
        for text in [
            "dusk",
            "25:00",
            "7:00",
            "12:60",
            "sunset-",
            "sunset+90s",
            "sunset+h",
            "sunset30m",
            "noon+1h30",
            "sunrise+24h",
            "",
        ] {
            let error = text.parse::<Anchor>().unwrap_err();
            assert!(error.to_string().starts_with("at must be"), "{text}");
        }
    }

    #[test]
    fn the_schema_pattern_agrees_with_the_reader() {
        let pattern = regex::Regex::new(AT_PATTERN).unwrap();
        for text in [
            "23:00",
            "00:00",
            "24:00",
            "7:00",
            "07:5",
            "12:60",
            "sunrise",
            "noon",
            "sunset",
            "dusk",
            "sunset-",
            "sunset+",
            "sunset+h",
            "sunset+m",
            "sunset+90s",
            "sunset30m",
            "sunset+30m",
            "sunset-999m",
            "sunset+1000m",
            "sunset+0030m",
            "noon+1h",
            "noon+01h",
            "noon+001h",
            "noon+23h",
            "noon+24h",
            "noon+99h",
            "noon+1h30m",
            "noon+1h5m",
            "noon+1h59m",
            "noon+1h60m",
            "noon+1h100m",
            "noon+1h30",
            "noon+23h59m",
            "noon+1h 30m",
            "Noon",
            " noon",
            "noon ",
            "sunrise+1h30m\n",
            "",
        ] {
            assert_eq!(
                pattern.is_match(text),
                text.parse::<Anchor>().is_ok(),
                "{text:?}"
            );
        }
        let schema = serde_json::to_value(schemars::schema_for!(CurvePoint)).unwrap();
        assert_eq!(schema["properties"]["at"]["pattern"], AT_PATTERN);
        assert_eq!(schema["properties"]["at"]["type"], "string");
        assert!(schema["properties"]["at"]["description"].is_string());
    }

    #[test]
    fn the_schema_knows_the_range_of_a_scale() {
        let schema = serde_json::to_value(schemars::schema_for!(ScheduleTable)).unwrap();
        let scales = &schema["properties"]["scale-percent"];
        assert_eq!(scales["additionalProperties"]["minimum"], 1);
        assert_eq!(scales["additionalProperties"]["maximum"], 100);
        assert!(scales["description"].is_string());
    }

    #[test]
    fn a_scale_is_found_ignoring_case_and_defaults_to_full() {
        let table: ScheduleTable = toml::from_str(
            r#"
            latitude = 50.1
            longitude = 8.7
            curve = [{ at = "noon", percent = 70 }]
            scale-percent = { "dell u2717d" = 80 }
            "#,
        )
        .unwrap();
        assert_eq!(table.scale("DELL U2717D"), 80);
        assert_eq!(table.scale("DELL U4025QW"), 100);
    }
}
