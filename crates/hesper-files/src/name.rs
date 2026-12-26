/// Longest name kept, in UTF-16 units. Windows allows 255, and a copy needs room for " (12)".
const LONGEST: usize = 180;

const ACTS_WHEN_SEEN: &[&str] = &[
    "lnk",
    "url",
    "scf",
    "pif",
    "website",
    "library-ms",
    "search-ms",
    "searchconnector-ms",
    "appref-ms",
];

/// A file name that is safe on Windows, from whatever a device sent. `None`
/// when nothing useful is left.
pub fn clean(name: &str) -> Option<String> {
    // Some browsers send a path. Only its last part is a name.
    let last = name.rsplit(['/', '\\']).next().unwrap_or("");
    let safe: String = last
        .chars()
        .filter(|c| !c.is_control() && !hides_the_ending(*c))
        // ":" would write into a hidden part of another file.
        .map(|c| if r#"<>:"|?*"#.contains(c) { '_' } else { c })
        .collect();
    // Windows drops these at the end, so "a.exe. " would become "a.exe".
    let safe = safe.trim_start().trim_end_matches(['.', ' ']);
    let safe = safe.trim_start_matches('.');
    // Windows looks into these as soon as the folder is shown, and may then
    // send the person's sign-in to another computer.
    let ending = safe.rsplit('.').next().unwrap_or("").to_ascii_lowercase();
    let safe = &*if ACTS_WHEN_SEEN.contains(&&*ending) || safe.eq_ignore_ascii_case("desktop.ini") {
        format!("{safe}_")
    } else {
        safe.to_owned()
    };
    if safe.is_empty() {
        return None;
    }
    let (stem, ending) = match safe.rfind('.') {
        Some(at) if at > 0 && safe.len() - at <= 16 => safe.split_at(at),
        _ => (safe, ""),
    };
    let mut short = String::new();
    let mut left = LONGEST - ending.encode_utf16().count();
    for c in stem.chars() {
        if c.len_utf16() > left {
            break;
        }
        left -= c.len_utf16();
        short.push(c);
    }
    // "CON.txt" is the console on Windows, not a file.
    let first = short.split('.').next().unwrap_or("").trim_end().to_ascii_uppercase();
    if is_a_device(&first) {
        short.insert(0, '_');
    }
    Some(short + ending)
}

/// Characters that turn the reading direction around can make "gpj.exe" look like "exe.jpg".
fn hides_the_ending(c: char) -> bool {
    matches!(c, '\u{202A}'..='\u{202E}' | '\u{2066}'..='\u{2069}' | '\u{FEFF}' | '\u{200B}')
}

fn is_a_device(name: &str) -> bool {
    if matches!(name, "CON" | "PRN" | "AUX" | "NUL" | "CONIN$" | "CONOUT$" | "CLOCK$") {
        return true;
    }
    let number = name.strip_prefix("COM").or_else(|| name.strip_prefix("LPT"));
    number.is_some_and(|n| {
        let mut chars = n.chars();
        matches!((chars.next(), chars.next()), (Some('0'..='9' | '¹' | '²' | '³'), None))
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ordinary_names_stay_as_they_are() {
        for name in [
            "photo.jpg",
            "Résumé final (2).pdf",
            "صورة العائلة.png",
            "🎉.gif",
            "archive.tar.gz",
            "no ending",
            "COM10.txt",
            "console.log",
        ] {
            assert_eq!(clean(name).as_deref(), Some(name));
        }
    }

    #[test]
    fn dangerous_names_become_harmless() {
        for (from, to) in [
            ("../../Startup/run.bat", "run.bat"),
            (r"C:\Windows\System32\evil.dll", "evil.dll"),
            ("note.txt:hidden.exe", "note.txt_hidden.exe"),
            ("a.exe. . ", "a.exe"),
            ("photo\u{202E}gpj.exe", "photogpj.exe"),
            ("CON", "_CON"),
            ("nul.txt", "_nul.txt"),
            ("com1.log", "_com1.log"),
            (".hesper-1.part", "hesper-1.part"),
            ("line\r\nbreak\0.txt", "linebreak.txt"),
            ("what?.txt", "what_.txt"),
            ("Invoice.LNK", "Invoice.LNK_"),
            ("a.url.", "a.url_"),
            ("x.library-ms", "x.library-ms_"),
            ("Desktop.ini", "Desktop.ini_"),
        ] {
            assert_eq!(clean(from).as_deref(), Some(to), "{from:?}");
        }
        for nothing in ["", ".", "..", "/", "a/", "...", " ", "\u{202E}"] {
            assert_eq!(clean(nothing), None, "{nothing:?}");
        }
    }

    #[test]
    fn long_names_are_cut_but_keep_their_ending() {
        let long = clean(&format!("{}.jpeg", "é".repeat(400))).unwrap();
        assert!(long.ends_with("é.jpeg"));
        assert_eq!(long.encode_utf16().count(), LONGEST);
        assert_eq!(clean(&"🎉".repeat(400)).unwrap().encode_utf16().count(), LONGEST);
    }
}
