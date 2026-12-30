// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Dennis Walter Godowsky
//! Words on a line, and a safe way to show what another device said.

pub fn now() -> u64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_secs())
}

/// `Dec 28, 5:12 PM`; the year only when it's another one.
pub fn when(t: u64) -> String {
    const M: [&str; 12] = ["Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec"];
    let local = |t: u64| unsafe {
        let (mut tm, t) = (std::mem::zeroed::<libc::tm>(), t as libc::time_t);
        libc::localtime_r(&t, &mut tm);
        tm
    };
    let d = local(t);
    let year = if d.tm_year == local(now()).tm_year { String::new() } else { format!(", {}", d.tm_year + 1900) };
    let h = match d.tm_hour % 12 {
        0 => 12,
        h => h,
    };
    format!("{} {}{year}, {h}:{:02} {}", M[d.tm_mon.clamp(0, 11) as usize], d.tm_mday, d.tm_min, if d.tm_hour < 12 { "AM" } else { "PM" })
}

pub fn size(n: u64) -> String {
    if n < 1000 {
        return format!("{n} B");
    }
    let (mut v, mut i) = (n as f64 / 1000.0, 0);
    while v >= 999.5 && i < 3 {
        v /= 1000.0;
        i += 1;
    }
    let u = ["KB", "MB", "GB", "TB"][i];
    if v < 9.95 {
        format!("{v:.1} {u}")
    } else {
        format!("{v:.0} {u}")
    }
}

pub fn files(n: usize) -> String {
    if n == 1 {
        "1 file".into()
    } else {
        format!("{n} files")
    }
}

/// Characters that move the cursor, hide, or turn the reading direction around, so that
/// `gpj.exe` can look like `exe.jpg`.
pub fn sly(c: char) -> bool {
    c.is_control()
        || matches!(c, '\u{200b}'..='\u{200f}' | '\u{2028}'..='\u{202e}' | '\u{2060}'..='\u{2069}' | '\u{feff}' | '\u{fff9}'..='\u{fffb}' | '\u{e0000}'..='\u{e007f}' | '\u{061c}')
}

/// One line, nothing sly.
pub fn tame(s: &str) -> String {
    s.chars()
        .map(|c| {
            if c == '\t' {
                ' '
            } else if sly(c) {
                '\u{fffd}'
            } else {
                c
            }
        })
        .collect()
}

/// The same for a message, which may have lines.
pub fn tame_lines(s: &str) -> String {
    s.replace("\r\n", "\n").split('\n').map(tame).collect::<Vec<_>>().join("\n")
}

/// A device's name as it may be shown: short, one line, never empty.
pub fn device_name(s: &str) -> String {
    let t: String = tame(s).trim().chars().take(40).collect();
    if t.is_empty() {
        "A device without a name".into()
    } else {
        t
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn shown_safely() {
        assert_eq!(tame("a\x1b[2Jb\u{202e}"), "a\u{fffd}[2Jb\u{fffd}");
        assert_eq!(tame_lines("one\r\ntwo\x07"), "one\ntwo\u{fffd}");
        assert_eq!(device_name(" \n "), "\u{fffd}");
        assert_eq!(device_name(""), "A device without a name");
        assert_eq!(device_name(&"x".repeat(900)).len(), 40);
    }

    #[test]
    fn sizes() {
        assert_eq!([0, 999, 1000, 9_960_000, 999_600, 5_000_000_000].map(size), ["0 B", "999 B", "1.0 KB", "10 MB", "1.0 MB", "5.0 GB"]);
    }
}
