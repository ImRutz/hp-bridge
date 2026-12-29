//! Parser for Android's `dumpsys notification --noredact` output and a small
//! catalog that maps package names to friendly app names, initials and colors.

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ParsedNotification {
    pub key: String,
    pub pkg: String,
    pub title: String,
    pub body: String,
    pub when_ms: i64,
    pub ongoing: bool,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AppMeta {
    pub name: String,
    pub short: String,
    pub color: [u8; 3],
}

const PALETTE: [[u8; 3]; 8] = [
    [99, 102, 241],
    [14, 165, 233],
    [20, 184, 166],
    [245, 158, 11],
    [236, 72, 153],
    [139, 92, 246],
    [239, 68, 68],
    [34, 197, 94],
];

/// Friendly metadata for well known Android packages.
pub fn app_meta(pkg: &str) -> AppMeta {
    let known: Option<(&str, &str, [u8; 3])> = if pkg == "com.whatsapp" || pkg.starts_with("com.whatsapp.") {
        Some(("WhatsApp", "WA", [37, 211, 102]))
    } else if pkg == "com.whatsapp.w4b" {
        Some(("WhatsApp Business", "WB", [18, 140, 126]))
    } else if pkg == "com.instagram.android" {
        Some(("Instagram", "IG", [219, 39, 119]))
    } else if pkg == "com.google.android.gm" {
        Some(("Gmail", "GM", [234, 67, 53]))
    } else if pkg == "com.spotify.music" {
        Some(("Spotify", "SP", [30, 185, 84]))
    } else if pkg == "com.gojek.app" || pkg == "com.gojek.driver.bike" {
        Some(("Gojek", "GO", [16, 170, 60]))
    } else if pkg == "org.telegram.messenger" || pkg == "org.telegram.plus" {
        Some(("Telegram", "TG", [37, 150, 190]))
    } else if pkg == "com.android.chrome" {
        Some(("Chrome", "CH", [66, 133, 244]))
    } else if pkg == "com.google.android.youtube" {
        Some(("YouTube", "YT", [229, 45, 45]))
    } else if pkg == "com.zhiliaoapp.musically" || pkg == "com.ss.android.ugc.trill" {
        Some(("TikTok", "TT", [254, 44, 85]))
    } else if pkg == "com.shopee.id" || pkg == "com.shopee" {
        Some(("Shopee", "SH", [238, 77, 45]))
    } else if pkg == "com.tokopedia.tkpd" {
        Some(("Tokopedia", "TK", [42, 191, 113]))
    } else if pkg == "com.facebook.orca" {
        Some(("Messenger", "ME", [0, 132, 255]))
    } else if pkg == "com.facebook.katana" {
        Some(("Facebook", "FB", [24, 119, 242]))
    } else if pkg == "com.discord" {
        Some(("Discord", "DI", [88, 101, 242]))
    } else if pkg == "com.google.android.apps.maps" {
        Some(("Maps", "MP", [52, 168, 83]))
    } else if pkg == "com.android.deskclock" || pkg == "com.google.android.deskclock" {
        Some(("Jam", "JM", [99, 102, 241]))
    } else if pkg == "com.google.android.googlequicksearchbox" {
        Some(("Google", "GG", [66, 133, 244]))
    } else if pkg == "com.google.android.apps.photos" {
        Some(("Photos", "PH", [244, 81, 30]))
    } else if pkg == "com.google.android.calendar" {
        Some(("Kalender", "KL", [66, 133, 244]))
    } else if pkg == "com.google.android.apps.messaging" || pkg == "com.android.mms" || pkg == "com.samsung.android.messaging" {
        Some(("Pesan", "PS", [37, 211, 102]))
    } else if pkg == "com.google.android.dialer" || pkg == "com.samsung.android.dialer" {
        Some(("Telepon", "TL", [52, 211, 153]))
    } else if pkg == "com.netflix.mediaclient" {
        Some(("Netflix", "NF", [229, 9, 20]))
    } else if pkg == "com.grab.passenger" || pkg == "com.grab.driver" {
        Some(("Grab", "GR", [0, 177, 79]))
    } else if pkg == "id.dana" {
        Some(("DANA", "DN", [17, 130, 232]))
    } else if pkg == "com.twitter.android" || pkg == "com.x.android" {
        Some(("X", "X", [30, 30, 36]))
    } else if pkg == "com.reddit.frontpage" {
        Some(("Reddit", "RD", [255, 69, 0]))
    } else if pkg == "com.linkedin.android" {
        Some(("LinkedIn", "LI", [10, 102, 194]))
    } else if pkg == "com.android.vending" {
        Some(("Play Store", "PL", [1, 135, 95]))
    } else if pkg == "com.android.settings" {
        Some(("Pengaturan", "ST", [100, 116, 139]))
    } else if pkg == "com.bca" || pkg == "com.bca.mobile" {
        Some(("BCA mobile", "BC", [0, 98, 177]))
    } else if pkg == "com.gojek.merchant" || pkg == "com.gojek.resto" {
        Some(("GoBiz", "GB", [0, 170, 108]))
    } else if pkg == "com.gojek.gopay" || pkg == "com.gojek.gopay.merchant" {
        Some(("GoPay", "GP", [0, 138, 255]))
    } else if pkg == "com.interactive.qrisid" {
        Some(("QRISid", "QR", [0, 120, 215]))
    } else if pkg == "com.google.android.gms" {
        Some(("Google Play services", "GS", [66, 133, 244]))
    } else if pkg == "com.google.android.apps.docs" || pkg == "com.google.android.apps.docs.drive" {
        Some(("Drive", "DR", [26, 115, 232]))
    } else if pkg == "com.zhiliaoapp.musically.go" {
        Some(("TikTok Lite", "TL", [254, 44, 85]))
    } else if pkg == "com.android.systemui" {
        Some(("Sistem", "SY", [100, 116, 139]))
    } else {
        None
    };

    if let Some((name, short, color)) = known {
        return AppMeta { name: name.into(), short: short.into(), color };
    }

    // Fallback: humanize the last package segment, derive a stable color.
    let last = pkg.rsplit('.').next().unwrap_or(pkg);
    let mut display = String::new();
    for (i, ch) in last.chars().enumerate() {
        if i == 0 {
            display.extend(ch.to_uppercase());
        } else if ch == '_' {
            display.push(' ');
        } else {
            display.push(ch);
        }
    }
    if display.is_empty() {
        display = pkg.to_string();
    }
    let words: Vec<&str> = last.split('_').filter(|w| !w.is_empty()).collect();
    let short: String = if words.len() >= 2 {
        // "aplikasi_keren" -> "AK"
        let mut s = String::new();
        for w in words.iter().take(2) {
            if let Some(c) = w.chars().find(|c| c.is_ascii_alphanumeric()) {
                s.extend(c.to_uppercase());
            }
        }
        if s.is_empty() { "AP".into() } else { s }
    } else {
        let letters: String = last.chars().filter(|c| c.is_ascii_alphanumeric()).collect();
        if letters.len() >= 2 {
            letters.chars().take(2).collect::<String>().to_uppercase()
        } else {
            "AP".into()
        }
    };
    let hash = pkg.bytes().fold(0u32, |acc, b| acc.wrapping_mul(31).wrapping_add(b as u32));
    let color = PALETTE[(hash as usize) % PALETTE.len()];
    AppMeta { name: display, short, color }
}

fn field_until_space<'a>(s: &'a str, key: &str) -> Option<&'a str> {
    let idx = s.find(key)? + key.len();
    let rest = &s[idx..];
    let end = rest.find(|c: char| c.is_whitespace() || c == ')' || c == ',' || c == ':').unwrap_or(rest.len());
    if end == 0 {
        None
    } else {
        Some(&rest[..end])
    }
}

fn decode_escapes(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    let mut chars = s.chars();
    while let Some(c) = chars.next() {
        if c == '\\' {
            match chars.next() {
                Some('n') => out.push('\n'),
                Some('t') => out.push('\t'),
                Some('r') => {}
                Some('"') => out.push('"'),
                Some('\'') => out.push('\''),
                Some('\\') => out.push('\\'),
                Some(other) => {
                    out.push('\\');
                    out.push(other);
                }
                None => out.push('\\'),
            }
        } else {
            out.push(c);
        }
    }
    out
}

/// `dumpsys notification` prints a CharSequence extra as `TypeName (text)`
/// (e.g. `String (Dina)`, `SpannableString (Halo)`). Text that contains raw
/// newlines is printed verbatim, so its continuation lines start at column 0
/// and the wrapper's closing `)` sits at the end of the LAST text line — which
/// may itself end in `)` belonging to the text (e.g. "promo (50%)").
fn unwrap_charseq(rest: &str) -> Option<&str> {
    let rest = rest.trim();
    if rest.is_empty() || rest == "null" || rest.starts_with("Bundle") || rest.starts_with('{') {
        return None;
    }
    if let Some(open) = rest.find('(') {
        let head = rest[..open].trim();
        let typeish =
            !head.is_empty() && head.chars().all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '.');
        if typeish || open == 0 {
            return Some(&rest[open + 1..]);
        }
    }
    Some(rest)
}

fn is_continuation_line(l: &str) -> bool {
    !l.trim().is_empty() && !l.trim_start().is_empty() && l.starts_with(|c: char| !c.is_whitespace()) && l.trim() != "}"
}

/// Read an extras text value starting at `lines[idx]` (whose text after `=` is
/// `rest`). Returns the cleaned value and the last consumed line index.
fn read_extra(rest: &str, lines: &[&str], idx: usize) -> (Option<String>, usize) {
    let rest = rest.trim();
    let Some(tail) = unwrap_charseq(rest) else { return (None, idx); };
    // Plain (unwrapped) values are always single-line.
    let wrapped = rest.trim_start() != tail && (rest.contains('(') || rest.starts_with('('));
    if !wrapped {
        let cleaned = decode_escapes(tail).trim().to_string();
        return (if cleaned.is_empty() { None } else { Some(cleaned) }, idx);
    }

    // Collect raw continuation lines (column 0) until the next indented
    // extras key / closing brace. Empty lines inside the text are kept.
    let mut cont: Vec<&str> = Vec::new();
    let mut j = idx + 1;
    while j < lines.len() && cont.len() < 200 {
        let l = lines[j];
        if l.is_empty() {
            cont.push("");
            j += 1;
            continue;
        }
        if !is_continuation_line(l) {
            break;
        }
        cont.push(l);
        j += 1;
    }
    // Trailing empty entries are not part of the text.
    while cont.last().map(|s| s.is_empty()).unwrap_or(false) {
        cont.pop();
    }

    let mut value = String::new();
    let mut used = idx;
    if cont.is_empty() {
        // Single-line value: the wrapper's `)` is the last character.
        value.push_str(tail.strip_suffix(')').unwrap_or(tail));
    } else {
        // Multiline: everything up to the last continuation line is text;
        // the last one carries the wrapper's closing `)`.
        value.push_str(tail);
        let last = cont.len() - 1;
        for (k, l) in cont.iter().enumerate() {
            value.push('\n');
            if k == last {
                value.push_str(l.strip_suffix(')').unwrap_or(l));
                used = idx + 1 + k;
            } else {
                value.push_str(l);
            }
        }
    }
    let cleaned = decode_escapes(&value).trim().to_string();
    let out = if cleaned.is_empty() { None } else { Some(cleaned) };
    (out, used)
}

/// Keep stored notifications readable: cap absurdly long payloads.
fn clamp_chars(s: &str, max: usize) -> String {
    if s.chars().count() <= max {
        s.to_string()
    } else {
        let mut out: String = s.chars().take(max.saturating_sub(1)).collect();
        out.push('…');
        out
    }
}

fn parse_hex(s: &str) -> Option<u64> {
    let t = s.trim().trim_start_matches("0x").trim_start_matches("0X");
    u64::from_str_radix(t, 16).ok()
}

/// Parse the active notification list out of `dumpsys notification --noredact`.
/// Archive / usage sections are ignored, and records without title/body are
/// skipped (they are not user-visible notifications).
pub fn parse_dumpsys(output: &str) -> Vec<ParsedNotification> {
    #[derive(Default)]
    struct Raw {
        header: String,
        title: Option<String>,
        text: Option<String>,
        big_text: Option<String>,
        flags: u64,
        when: i64,
        has_when: bool,
    }

    fn flush(raw: &mut Raw, out: &mut Vec<ParsedNotification>) {
        if raw.header.is_empty() {
            return;
        }
        let header = raw.header.clone();
        let pkg = field_until_space(&header, "pkg=").unwrap_or("").to_string();
        let key = field_until_space(&header, "key=").unwrap_or("").to_string();
        let title = raw.title.clone().or_else(|| raw.big_text.clone()).unwrap_or_default();
        // Prefer the expanded bigText when the app supplied one.
        let body = raw
            .big_text
            .clone()
            .filter(|t| *t != title)
            .or_else(|| raw.text.clone().filter(|t| *t != title))
            .unwrap_or_default();
        let when_ms = if raw.has_when { raw.when } else { 0 };
        let ongoing = raw.flags & (0x2 | 0x40) != 0; // FLAG_ONGOING_EVENT | FLAG_FOREGROUND_SERVICE
        if !pkg.is_empty() && !key.is_empty() && !(title.is_empty() && body.is_empty()) {
            out.push(ParsedNotification {
                key,
                pkg,
                title: clamp_chars(&title, 240),
                body: clamp_chars(&body, 1200),
                when_ms,
                ongoing,
            });
        }
        *raw = Raw::default();
    }

    let mut out: Vec<ParsedNotification> = Vec::new();
    let mut raw = Raw::default();
    let mut in_list = false;
    let mut seen_any_list_header = false;

    let lines: Vec<&str> = output.lines().collect();
    let mut i = 0usize;
    while i < lines.len() {
        let line = lines[i];
        let trimmed = line.trim();
        if trimmed.is_empty() {
            i += 1;
            continue;
        }
        // Section headings (not indented in the original dump).
        let unindented = !line.starts_with(' ') && !line.starts_with('\t');
        if unindented || trimmed.starts_with("Notification List:") || trimmed.starts_with("Archive") {
            let is_list_head = trimmed.starts_with("Notification List");
            let is_end = trimmed.starts_with("Archive")
                || trimmed.starts_with("AppSettings")
                || trimmed.starts_with("Usage Stats")
                || trimmed.starts_with("Zen")
                || trimmed.starts_with("Groups")
                || trimmed.starts_with("Channels")
                || trimmed.starts_with("Snoozed")
                || trimmed.starts_with("mArchive")
                || trimmed.starts_with("NotificationAssistant")
                || trimmed.starts_with("Ranking");
            if is_list_head {
                seen_any_list_header = true;
                in_list = true;
                i += 1;
                continue;
            }
            if is_end {
                flush(&mut raw, &mut out);
                in_list = false;
                i += 1;
                continue;
            }
        }
        if seen_any_list_header && !in_list {
            i += 1;
            continue;
        }
        if let Some(pos) = trimmed.find("NotificationRecord(") {
            flush(&mut raw, &mut out);
            raw.header = trimmed[pos..].to_string();
            i += 1;
            continue;
        }
        if raw.header.is_empty() {
            i += 1;
            continue;
        }
        if let Some(rest) = trimmed.strip_prefix("android.title=") {
            let (v, used) = read_extra(rest, &lines, i);
            if v.is_some() {
                raw.title = v;
            }
            i = used + 1;
            continue;
        }
        if let Some(rest) = trimmed.strip_prefix("android.text=") {
            let (v, used) = read_extra(rest, &lines, i);
            if v.is_some() {
                raw.text = v;
            }
            i = used + 1;
            continue;
        }
        if let Some(rest) = trimmed.strip_prefix("android.bigText=") {
            let (v, used) = read_extra(rest, &lines, i);
            if v.is_some() {
                raw.big_text = v;
            }
            i = used + 1;
            continue;
        }
        if let Some(rest) = trimmed.strip_prefix("flags=") {
            if let Some(v) = parse_hex(rest.split_whitespace().next().unwrap_or("")) {
                raw.flags = v;
            }
        } else if let Some(rest) = trimmed.strip_prefix("when=") {
            if let Ok(v) = rest.trim().parse::<i64>() {
                raw.when = v;
                raw.has_when = true;
            }
        }
        i += 1;
    }
    flush(&mut raw, &mut out);

    // De-duplicate by key (keep the first / newest occurrence).
    let mut seen = std::collections::HashSet::new();
    out.retain(|n| seen.insert(n.key.clone()));
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    pub const SAMPLE: &str = r#"Current Notification Manager state:

  Notification List:
    NotificationRecord(0a1b2c3d: pkg=com.whatsapp user=UserHandle{0} id=12 tag=null importance=4 key=0|com.whatsapp|12|null|10234: Notification(channel=messages_channel pri=1 contentView=null vibrate=null sound=null defaults=0x0 flags=0x10 color=0xff25d366 category=msg groupKey=null vis=PUBLIC))
      uid=10234 userId=0
      opPkg=com.whatsapp
      when=1766890000000
      flags=0x00000010
      extras={
        android.title=String (Dina)
        android.text=String (Nanti malam jadi main? Aku di kafe depan stasiun)
      }
    NotificationRecord(0a1b2c3e: pkg=com.spotify.music user=UserHandle{0} id=7 tag=null importance=2 key=0|com.spotify.music|7|null|10123: Notification(channel=playback pri=0 contentView=null vibrate=null sound=null defaults=0x0 flags=0x42 color=0xff1db954 category=transport groupKey=null vis=PUBLIC))
      uid=10123 userId=0
      opPkg=com.spotify.music
      flags=0x00000042
      extras={
        android.title=String (Lagu Malam)
        android.text=String (Sedang diputar \u00b7 Midnight City)
      }
    NotificationRecord(0a1b2c3f: pkg=com.android.systemui user=UserHandle{0} id=3 tag=null importance=1 key=0|com.android.systemui|3|null|1000: Notification(channel=mirror pri=-2 flags=0x0))
      uid=1000
      flags=0x00000000
      extras={
        android.title=null
      }
  Archive (old) notifications:
    NotificationRecord(0xdead: pkg=com.old.app user=UserHandle{0} id=1 tag=null importance=3 key=0|com.old.app|1|null|9999: Notification(channel=old flags=0x0))
      android.title=String (Old one)
      android.text=String (Should be ignored)
  AppSettings:
    mArchive=null
"#;

    #[test]
    fn parses_active_records_and_skips_archive() {
        let list = parse_dumpsys(SAMPLE);
        assert_eq!(list.len(), 2, "got {:?}", list);
        assert_eq!(list[0].pkg, "com.whatsapp");
        assert_eq!(list[0].key, "0|com.whatsapp|12|null|10234");
        assert_eq!(list[0].title, "Dina");
        assert_eq!(list[0].body, "Nanti malam jadi main? Aku di kafe depan stasiun");
        assert!(!list[0].ongoing);
        assert_eq!(list[0].when_ms, 1766890000000);

        assert_eq!(list[1].pkg, "com.spotify.music");
        assert_eq!(list[1].title, "Lagu Malam");
        assert!(list[1].body.contains("Midnight City"));
        assert!(list[1].ongoing, "FLAG_ONGOING_EVENT | FLAG_FOREGROUND_SERVICE should mark ongoing");
    }

    #[test]
    fn handles_plain_and_truncated_extras() {
        let out = "\
  Notification List:
    NotificationRecord(1: pkg=com.google.android.gm user=U id=1 tag=null importance=3 key=0|com.google.android.gm|1|null|1: Notification(flags=0x10))
      flags=0x10
      android.title=String (Budi \\(kantor\\))
      android.text=(Pesan dengan (kurung) di dalamnya)
      android.bigText=String (Pesan dengan (kurung) di dalamnya. Ini versi panjang.)
";
        let list = parse_dumpsys(out);
        assert_eq!(list.len(), 1);
        assert_eq!(list[0].title, "Budi \\(kantor\\)");
        assert_eq!(list[0].body, "Pesan dengan (kurung) di dalamnya. Ini versi panjang.");
    }

    #[test]
    fn decodes_escapes_and_unwraps_forms() {
        assert_eq!(decode_escapes("baris1\\nbaris2 \\\"kutip\\\""), "baris1\nbaris2 \"kutip\"");
        assert_eq!(unwrap_charseq("null"), None);
        assert_eq!(unwrap_charseq("String ()"), Some(")"));
        assert_eq!(unwrap_charseq("String (Halo)"), Some("Halo)"));
        assert_eq!(unwrap_charseq("SpannableString (a) b)"), Some("a) b)"));
        assert_eq!(unwrap_charseq("(Hello)"), Some("Hello)"));
        // single-line wrapped value
        let lines = ["        android.text=String (Halo)", "        android.other=Boolean (true)"];
        let (v, used) = read_extra("String (Halo)", &lines, 0);
        assert_eq!(v.as_deref(), Some("Halo"));
        assert_eq!(used, 0);
        // plain (unwrapped) value
        let (v, used) = read_extra("Halo", &lines, 0);
        assert_eq!(v.as_deref(), Some("Halo"));
        assert_eq!(used, 0);
    }

    /// Exact layout captured from a real Infinix HOT 20S (Android 12): the
    /// continuation lines sit at column 0 and the first text line already ends
    /// with `)` because the text itself contains "promo (50%)".
    #[test]
    fn real_infinix_multiline_format() {
        let out = r#"  Notification List:
    NotificationRecord(0x0a9fbe43: pkg=com.android.shell user=UserHandle{0} id=2020 tag=hpbml importance=3 key=0|com.android.shell|2020|hpbml|2000: Notification(channel=shell_cmd flags=0x0))
      flags=0x0
      notification=
            extras={
                android.title=String (Uji Multiline)
                android.reduced.images=Boolean (true)
                android.text=String (Baris satu: promo (50%)
Baris kedua: halo dunia
Baris ketiga: selesai)
                android.appInfo=ApplicationInfo (ApplicationInfo{6c281a2 com.android.shell})
            }
      publicNotification=
            None
  Snoozed notifications:
    nothing
"#;
        let list = parse_dumpsys(out);
        assert_eq!(list.len(), 1, "got {:?}", list);
        assert_eq!(list[0].title, "Uji Multiline");
        assert_eq!(list[0].body, "Baris satu: promo (50%)\nBaris kedua: halo dunia\nBaris ketiga: selesai");
        assert_eq!(list[0].key, "0|com.android.shell|2020|hpbml|2000");
        assert_eq!(list[0].pkg, "com.android.shell");

        // Text ending with a newline: the wrapper's ')' sits alone on the last line.
        let out2 = "  Notification List:
    NotificationRecord(1: pkg=com.contoh.app user=U id=1 tag=null importance=3 key=K1: Notification(flags=0x0))
      extras={
        android.title=String (Judul)
        android.text=String (baris satu

baris tiga)
      }
";
        let list = parse_dumpsys(out2);
        assert_eq!(list.len(), 1);
        assert_eq!(list[0].body, "baris satu\n\nbaris tiga");
    }

    #[test]
    fn parses_multiline_text_and_capped_payloads() {
        let out = "\
  Notification List:
    NotificationRecord(1: pkg=com.google.android.gm user=U id=1 tag=null importance=3 key=K1: Notification(flags=0x10))
      flags=0x10
      extras={
        android.title=String (1 pesan baru)
        android.text=SpannableString (You shared some Google Account data with Blibli.com Belanja Online
dan dapatkan diskon (50%)
lainnya)
        android.bigText=String (You shared some Google Account data with Blibli.com Belanja Online\\ndan dapatkan diskon (50%)\\nlainnya)
        android.other=Boolean (true)
      }
    NotificationRecord(2: pkg=org.telegram.messenger user=U id=2 tag=null importance=3 key=K2: Notification(flags=0x0))
      extras={
        android.title=String (SkillForge)
        android.text=SpannableString (promo radar line one
line two)
      }
    NotificationRecord(3: pkg=com.contoh.panjang user=U id=3 tag=null importance=3 key=K3: Notification(flags=0x0))
      extras={
        android.title=String (Judul)
        android.text=String (";
        let out = format!("{}{})", out, "x".repeat(3000));
        let out = format!("{}\n      }}\n  Snoozed notifications:\n    nothing\n", out);
        let list = parse_dumpsys(&out);
        assert_eq!(list.len(), 3);
        assert_eq!(list[0].title, "1 pesan baru");
        assert!(list[0].body.starts_with("You shared some Google Account data"), "body={:?}", list[0].body);
        assert!(list[0].body.contains("(50%)"));
        assert!(list[0].body.ends_with("lainnya"));
        assert!(list[0].body.contains('\n'));
        assert_eq!(list[1].title, "SkillForge");
        assert_eq!(list[1].body, "promo radar line one\nline two");
        // huge payloads are capped (1200 chars incl. the ellipsis)
        assert_eq!(list[2].body.chars().count(), 1200);
        assert!(list[2].body.ends_with('…'));
        // closing `}` of extras never leaks into the text
        assert!(!list[0].body.contains("Boolean"));
    }

    #[test]
    fn app_catalog() {
        let wa = app_meta("com.whatsapp");
        assert_eq!(wa.name, "WhatsApp");
        assert_eq!(wa.short, "WA");
        assert_eq!(wa.color, [37, 211, 102]);
        let other = app_meta("com.contoh.aplikasi_keren");
        assert_eq!(other.name, "Aplikasi keren");
        assert_eq!(other.short, "AK");
        // stable fallback color
        assert_eq!(other.color, app_meta("com.contoh.aplikasi_keren").color);
    }
}
