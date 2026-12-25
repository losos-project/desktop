//! Keys by name, as Linux's codes on a US keyboard.

use app_windows_protocol::modifiers;

/// Modifier bits and the left-hand key for each.
pub(super) const MODIFIER_KEYS: [(u32, u32); 4] = [
    (modifiers::CONTROL, 29),
    (modifiers::ALT, 56),
    (modifiers::SHIFT, 42),
    (modifiers::SUPER, 125),
];

/// `cmd+shift+s` and the like.
pub(super) fn combo(text: &str) -> Result<(u32, u32), String> {
    let mut mods = 0;
    let mut code = None;
    for part in text.to_lowercase().split('+') {
        match part {
            "cmd" | "command" | "super" | "meta" => mods |= modifiers::SUPER,
            "ctrl" | "control" => mods |= modifiers::CONTROL,
            "alt" | "option" => mods |= modifiers::ALT,
            "shift" => mods |= modifiers::SHIFT,
            key => code = Some(named_key(key).ok_or_else(|| format!("no key called {key}"))?),
        }
    }
    Ok((mods, code.ok_or("which key?")?))
}

fn named_key(name: &str) -> Option<u32> {
    Some(match name {
        "escape" | "esc" => 1,
        "backspace" => 14,
        "tab" => 15,
        "return" | "enter" => 28,
        "space" => 57,
        "home" => 102,
        "up" => 103,
        "pageup" => 104,
        "left" => 105,
        "right" => 106,
        "end" => 107,
        "down" => 108,
        "pagedown" => 109,
        "delete" => 111,
        f if f.starts_with('f') && f[1..].parse::<u32>().is_ok_and(|n| (1..=10).contains(&n)) => {
            58 + f[1..].parse::<u32>().unwrap()
        }
        single if single.chars().count() == 1 => us_key(single.chars().next()?)?.0,
        _ => return None,
    })
}

/// The key a US keyboard types a character with, and whether with Shift.
pub(super) fn us_key(c: char) -> Option<(u32, bool)> {
    const ROWS: [(&str, &str, u32); 4] = [
        ("`1234567890-=", "~!@#$%^&*()_+", 0),
        ("qwertyuiop[]\\", "QWERTYUIOP{}|", 1),
        ("asdfghjkl;'", "ASDFGHJKL:\"", 2),
        ("zxcvbnm,./", "ZXCVBNM<>?", 3),
    ];
    // Where each row starts among Linux's key codes; the backquote sits
    // apart from the rest of its row.
    const STARTS: [u32; 4] = [1, 16, 30, 44];
    if c == ' ' {
        return Some((57, false));
    }
    if c == '\n' {
        return Some((28, false));
    }
    for (plain, shifted, row) in ROWS {
        for (shift, keys) in [(false, plain), (true, shifted)] {
            if let Some(i) = keys.chars().position(|k| k == c) {
                let code = match (row, i) {
                    (0, 0) => 41,
                    (0, i) => i as u32 + STARTS[0],
                    (1, 12) => 43,
                    (r, i) => i as u32 + STARTS[r as usize],
                };
                return Some((code, shift));
            }
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn us_keys_are_linux_codes() {
        assert_eq!(us_key('a'), Some((30, false)));
        assert_eq!(us_key('Q'), Some((16, true)));
        assert_eq!(us_key('1'), Some((2, false)));
        assert_eq!(us_key('0'), Some((11, false)));
        assert_eq!(us_key('!'), Some((2, true)));
        assert_eq!(us_key('`'), Some((41, false)));
        assert_eq!(us_key('\\'), Some((43, false)));
        assert_eq!(us_key(','), Some((51, false)));
        assert_eq!(us_key('?'), Some((53, true)));
        assert_eq!(us_key('"'), Some((40, true)));
        assert_eq!(us_key('é'), None);
        assert_eq!(
            combo("cmd+shift+s"),
            Ok((modifiers::SUPER | modifiers::SHIFT, 31))
        );
        assert_eq!(combo("return"), Ok((0, 28)));
        assert_eq!(combo("f5"), Ok((0, 63)));
    }
}
