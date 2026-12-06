//! Turns readable key steps like `ctrl+k`, `down`, or `down:shift` into key
//! events, then into what each sender takes: the characters Slint's
//! `dispatch_key_event` expects, or `enigo` keys for the operating system.
//! Slint encodes special keys as control and private-use characters, which an
//! agent can't send through a tool call.

use std::time::Duration;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Key {
    Char(char),
    Shift,
    Ctrl,
    Alt,
    AltGr,
    Meta,
    Backspace,
    Tab,
    Enter,
    Escape,
    Backtab,
    Delete,
    Space,
    Up,
    Down,
    Left,
    Right,
    Insert,
    Home,
    End,
    PageUp,
    PageDown,
    Menu,
    PrintScreen,
    F(u8),
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum KeyEvent {
    Press(Key),
    Release(Key),
    Tap(Key),
    Wait(Duration),
}

/// One step: a key, a chord, `text:<characters>`, `wait:<ms>`, or
/// `down:<key>` / `up:<key>` to hold a key across steps and calls.
pub fn parse(step: &str) -> Result<Vec<KeyEvent>, String> {
    if let Some(text) = step.strip_prefix("text:") {
        return Ok(text.chars().map(|c| KeyEvent::Tap(Key::Char(c))).collect());
    }
    if let Some(ms) = step.strip_prefix("wait:") {
        let ms = ms
            .parse()
            .map_err(|_| format!("`{step}` needs milliseconds, such as `wait:300`"))?;
        return Ok(vec![KeyEvent::Wait(Duration::from_millis(ms))]);
    }
    for (prefix, event) in [
        ("down:", KeyEvent::Press as fn(Key) -> KeyEvent),
        ("up:", KeyEvent::Release),
    ] {
        if let Some(name) = step.strip_prefix(prefix) {
            let key = modifier(name)
                .or_else(|| key(name))
                .ok_or_else(|| format!("Unknown key `{name}` in `{step}`"))?;
            return Ok(vec![event(key)]);
        }
    }
    if step.chars().count() == 1 {
        return Ok(vec![KeyEvent::Tap(key(step).ok_or("Empty step")?)]);
    }
    let parts: Vec<&str> = step.split('+').collect();
    let (key, held) = parts.split_last().ok_or("Empty step")?;
    let modifiers = held
        .iter()
        .map(|name| modifier(name).ok_or_else(|| format!("Unknown modifier `{name}` in `{step}`")))
        .collect::<Result<Vec<_>, _>>()?;
    let key = self::key(key).ok_or_else(|| format!("Unknown key `{key}` in `{step}`"))?;

    let mut events: Vec<KeyEvent> = modifiers.iter().map(|&m| KeyEvent::Press(m)).collect();
    events.push(KeyEvent::Tap(key));
    events.extend(modifiers.iter().rev().map(|&m| KeyEvent::Release(m)));
    Ok(events)
}

fn modifier(name: &str) -> Option<Key> {
    Some(match name.to_ascii_lowercase().as_str() {
        "shift" => Key::Shift,
        "ctrl" | "control" => Key::Ctrl,
        "alt" | "option" => Key::Alt,
        "altgr" => Key::AltGr,
        "meta" | "cmd" | "win" | "super" => Key::Meta,
        _ => return None,
    })
}

fn key(name: &str) -> Option<Key> {
    let mut chars = name.chars();
    if let (Some(c), None) = (chars.next(), chars.next()) {
        return Some(Key::Char(c.to_lowercase().next().unwrap_or(c)));
    }
    let lower = name.to_ascii_lowercase();
    if let Some(n) = lower.strip_prefix('f').and_then(|n| n.parse::<u8>().ok()) {
        return (1..=24).contains(&n).then_some(Key::F(n));
    }
    Some(match lower.as_str() {
        "backspace" => Key::Backspace,
        "tab" => Key::Tab,
        "enter" | "return" => Key::Enter,
        "escape" | "esc" => Key::Escape,
        "backtab" => Key::Backtab,
        "delete" | "del" => Key::Delete,
        "space" => Key::Space,
        "up" => Key::Up,
        "down" => Key::Down,
        "left" => Key::Left,
        "right" => Key::Right,
        "insert" => Key::Insert,
        "home" => Key::Home,
        "end" => Key::End,
        "pageup" => Key::PageUp,
        "pagedown" => Key::PageDown,
        "menu" => Key::Menu,
        "printscreen" => Key::PrintScreen,
        _ => return None,
    })
}

/// The character Slint's `dispatch_key_event` takes for `key`.
pub fn slint_text(key: Key) -> Option<String> {
    let c = match key {
        Key::Char(c) => c,
        Key::F(n) => return char::from_u32(0xF703 + u32::from(n)).map(String::from),
        Key::Shift => '\u{0010}',
        Key::Ctrl => '\u{0011}',
        Key::Alt => '\u{0012}',
        Key::AltGr => '\u{0013}',
        Key::Meta => '\u{0017}',
        Key::Backspace => '\u{0008}',
        Key::Tab => '\u{0009}',
        Key::Enter => '\u{000a}',
        Key::Escape => '\u{001b}',
        Key::Backtab => '\u{0019}',
        Key::Delete => '\u{007f}',
        Key::Space => ' ',
        Key::Up => '\u{F700}',
        Key::Down => '\u{F701}',
        Key::Left => '\u{F702}',
        Key::Right => '\u{F703}',
        Key::Insert => '\u{F727}',
        Key::Home => '\u{F729}',
        Key::End => '\u{F72B}',
        Key::PageUp => '\u{F72C}',
        Key::PageDown => '\u{F72D}',
        Key::Menu => '\u{F735}',
        Key::PrintScreen => return None,
    };
    Some(c.into())
}

/// The key `enigo` presses for `key` through the operating system.
pub fn os_key(key: Key) -> Option<enigo::Key> {
    use enigo::Key as K;
    Some(match key {
        Key::Char(c) => K::Unicode(c),
        Key::Shift => K::Shift,
        Key::Ctrl => K::Control,
        Key::Alt => K::Alt,
        Key::Meta => K::Meta,
        Key::Backspace => K::Backspace,
        Key::Tab => K::Tab,
        Key::Enter => K::Return,
        Key::Escape => K::Escape,
        Key::Delete => K::Delete,
        Key::Space => K::Space,
        Key::Up => K::UpArrow,
        Key::Down => K::DownArrow,
        Key::Left => K::LeftArrow,
        Key::Right => K::RightArrow,
        Key::Home => K::Home,
        Key::End => K::End,
        Key::PageUp => K::PageUp,
        Key::PageDown => K::PageDown,
        Key::F(n) => function_key(n)?,
        #[cfg(target_os = "windows")]
        Key::Insert => K::Insert,
        #[cfg(target_os = "windows")]
        Key::PrintScreen => K::PrintScr,
        _ => return None,
    })
}

fn function_key(n: u8) -> Option<enigo::Key> {
    use enigo::Key as K;
    Some(match n {
        1 => K::F1,
        2 => K::F2,
        3 => K::F3,
        4 => K::F4,
        5 => K::F5,
        6 => K::F6,
        7 => K::F7,
        8 => K::F8,
        9 => K::F9,
        10 => K::F10,
        11 => K::F11,
        12 => K::F12,
        13 => K::F13,
        14 => K::F14,
        15 => K::F15,
        16 => K::F16,
        17 => K::F17,
        18 => K::F18,
        19 => K::F19,
        20 => K::F20,
        #[cfg(target_os = "windows")]
        21 => K::F21,
        #[cfg(target_os = "windows")]
        22 => K::F22,
        #[cfg(target_os = "windows")]
        23 => K::F23,
        #[cfg(target_os = "windows")]
        24 => K::F24,
        _ => return None,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use KeyEvent::*;

    #[test]
    fn a_named_key_becomes_slints_code() {
        assert_eq!(parse("down").unwrap(), [Tap(Key::Down)]);
        assert_eq!(slint_text(Key::Down).as_deref(), Some("\u{F701}"));
        assert_eq!(slint_text(Key::F(1)).as_deref(), Some("\u{F704}"));
    }

    #[test]
    fn a_chord_holds_its_modifiers_around_the_key() {
        assert_eq!(
            parse("ctrl+shift+K").unwrap(),
            [
                Press(Key::Ctrl),
                Press(Key::Shift),
                Tap(Key::Char('k')),
                Release(Key::Shift),
                Release(Key::Ctrl),
            ]
        );
    }

    #[test]
    fn text_types_each_character() {
        assert_eq!(
            parse("text:a+b").unwrap(),
            [
                Tap(Key::Char('a')),
                Tap(Key::Char('+')),
                Tap(Key::Char('b'))
            ]
        );
    }

    #[test]
    fn a_single_character_is_that_key() {
        assert_eq!(parse("+").unwrap(), [Tap(Key::Char('+'))]);
    }

    #[test]
    fn unknown_names_are_refused() {
        assert!(parse("hyper+k").is_err());
        assert!(parse("ctrl+nope").is_err());
        assert!(parse("down:nope").is_err());
        assert!(parse("wait:soon").is_err());
    }

    #[test]
    fn hold_release_and_wait_steps() {
        assert_eq!(parse("down:shift").unwrap(), [Press(Key::Shift)]);
        assert_eq!(parse("up:f13").unwrap(), [Release(Key::F(13))]);
        assert_eq!(
            parse("wait:300").unwrap(),
            [Wait(Duration::from_millis(300))]
        );
    }

    #[test]
    fn os_keys_map_to_enigo() {
        assert_eq!(os_key(Key::Char('k')), Some(enigo::Key::Unicode('k')));
        assert_eq!(os_key(Key::Space), Some(enigo::Key::Space));
        assert_eq!(os_key(Key::Alt), Some(enigo::Key::Alt));
        assert_eq!(os_key(Key::F(13)), Some(enigo::Key::F13));
        assert_eq!(os_key(Key::Backtab), None);
    }
}
