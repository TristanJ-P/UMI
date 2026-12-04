//! The three packs.
//!
//! A pack is Markdown text the user can paste or save.
//! Pasting cannot be revoked. The first lines of the pack say so, in English
//! and in Japanese. The Japanese comes from the catalog. A native speaker
//! has not checked it yet.
//!
//! The header carries the pack name, the local date and time zone name, the
//! UMI version, and a size. The size is the UTF-8 byte length of the text
//! below the header, not of the header itself. Counting the whole file would
//! change the count, because the digits are part of the file.
//!
//! About Me uses items tagged me. About my work uses items tagged work.
//! Both uses the Me section, then the Work section. An item is not copied
//! into both sections.

use std::collections::BTreeMap;
use std::fs;
use std::path::Path;

use crate::catalog;
use crate::error::{Error, ErrorKind};
use crate::store::{Item, Tag};

/// Which pack to build.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PackKind {
    /// Items tagged me.
    Me,
    /// Items tagged work.
    Work,
    /// Me, then work.
    Both,
}

/// The local date used in the header.
///
/// `hour` and `minute` are the user's local time. `timezone_name` is the
/// name of that zone, such as a region and a city.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LocalStamp {
    /// The year, from 1 to 9999.
    pub year: i32,
    /// The month, from 1 to 12.
    pub month: u8,
    /// The day, from 1 to 31.
    pub day: u8,
    /// The hour, from 0 to 23.
    pub hour: u8,
    /// The minute, from 0 to 59.
    pub minute: u8,
    /// The time zone name. It must not contain a line break.
    pub timezone_name: String,
}

/// The sentences the pack prints.
///
/// English header words come from the English catalog. The warning is taken
/// from both catalogs. The caller passes the catalog files.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Phrases {
    warning_en: String,
    warning_ja: String,
    pack_name_me: String,
    pack_name_work: String,
    pack_name_both: String,
    header_pack: String,
    header_date: String,
    header_version: String,
    header_size: String,
    local_time: String,
    size_note: String,
    section_me: String,
    section_work: String,
    empty_pack: String,
}

impl Phrases {
    /// Load phrases from the two catalog texts.
    pub fn from_catalogs(en_json: &str, ja_json: &str) -> Result<Self, Error> {
        let en = catalog::parse_texts(en_json)?;
        let ja = catalog::parse_texts(ja_json)?;
        let phrases = Self {
            warning_en: required(&en, "warning")?,
            warning_ja: required(&ja, "warning")?,
            pack_name_me: required(&en, "pack_name_me")?,
            pack_name_work: required(&en, "pack_name_work")?,
            pack_name_both: required(&en, "pack_name_both")?,
            header_pack: required(&en, "header_pack")?,
            header_date: required(&en, "header_date")?,
            header_version: required(&en, "header_version")?,
            header_size: required(&en, "header_size")?,
            local_time: required(&en, "local_time")?,
            size_note: required(&en, "size_note")?,
            section_me: required(&en, "section_me")?,
            section_work: required(&en, "section_work")?,
            empty_pack: required(&en, "empty_pack")?,
        };
        phrases.check_single_line()?;
        Ok(phrases)
    }

    /// Load phrases from the two catalog files.
    pub fn from_files(en_path: &Path, ja_path: &Path) -> Result<Self, Error> {
        let en = fs::read_to_string(en_path)
            .map_err(|err| Error::new(ErrorKind::Io, err.to_string()))?;
        let ja = fs::read_to_string(ja_path)
            .map_err(|err| Error::new(ErrorKind::Io, err.to_string()))?;
        Self::from_catalogs(&en, &ja)
    }

    /// The English paste warning.
    pub fn warning_english(&self) -> &str {
        &self.warning_en
    }

    /// The Japanese paste warning, from the catalog.
    pub fn warning_japanese(&self) -> &str {
        &self.warning_ja
    }

    fn check_single_line(&self) -> Result<(), Error> {
        for text in [
            self.warning_en.as_str(),
            self.warning_ja.as_str(),
            self.pack_name_me.as_str(),
            self.pack_name_work.as_str(),
            self.pack_name_both.as_str(),
            self.header_pack.as_str(),
            self.header_date.as_str(),
            self.header_version.as_str(),
            self.header_size.as_str(),
            self.local_time.as_str(),
            self.size_note.as_str(),
            self.section_me.as_str(),
            self.section_work.as_str(),
            self.empty_pack.as_str(),
        ] {
            if text.chars().any(is_line_break) {
                return Err(Error::bare(ErrorKind::BadPhrase));
            }
        }
        Ok(())
    }
}

/// Build one pack.
///
/// `version` is the program version. The caller takes it from the build.
/// It is not typed by hand inside this function.
///
/// The returned text is UTF-8. Line endings are `\n` only. The text ends with
/// one newline. The size line counts the bytes after that line.
pub fn render_pack(
    kind: PackKind,
    items: &[Item],
    stamp: &LocalStamp,
    version: &str,
    phrases: &Phrases,
) -> Result<String, Error> {
    validate_stamp(stamp)?;
    validate_version(version)?;
    let counted = counted_body(kind, items, phrases);
    let size = counted.len();
    let mut size_value = size.to_string();
    size_value.push(' ');
    size_value.push_str(&phrases.size_note);

    let mut pack = String::new();
    pack.push_str(&phrases.warning_en);
    pack.push('\n');
    pack.push_str(&phrases.warning_ja);
    pack.push('\n');
    pack.push('\n');
    push_field(&mut pack, &phrases.header_pack, pack_name(kind, phrases));
    push_field(
        &mut pack,
        &phrases.header_date,
        &format_stamp(stamp, phrases),
    );
    push_field(&mut pack, &phrases.header_version, version);
    push_field(&mut pack, &phrases.header_size, &size_value);
    pack.push_str(&counted);
    debug_assert!(!pack.contains('\r'));
    debug_assert!(pack.ends_with('\n'));
    debug_assert!(!pack.ends_with("\n\n"));
    Ok(pack)
}

/// Build the body of one pack: the section headings and their notes.
///
/// The Copy buttons put this on the clipboard. The warning and the header
/// stay on the saved file and on a pack read through MCP.
pub fn render_pack_body(kind: PackKind, items: &[Item], phrases: &Phrases) -> String {
    let counted = counted_body(kind, items, phrases);
    counted.strip_prefix('\n').unwrap_or(&counted).to_string()
}

/// The computer's current local time and time zone name.
pub fn local_stamp_now() -> LocalStamp {
    crate::clock::local_stamp_now()
}

fn required(map: &BTreeMap<String, String>, key: &str) -> Result<String, Error> {
    map.get(key)
        .cloned()
        .ok_or_else(|| Error::new(ErrorKind::MissingPhrase, key))
}

fn pack_name(kind: PackKind, phrases: &Phrases) -> &str {
    match kind {
        PackKind::Me => &phrases.pack_name_me,
        PackKind::Work => &phrases.pack_name_work,
        PackKind::Both => &phrases.pack_name_both,
    }
}

fn push_field(out: &mut String, label: &str, value: &str) {
    out.push_str(label);
    out.push_str(": ");
    out.push_str(value);
    out.push('\n');
}

fn format_stamp(stamp: &LocalStamp, phrases: &Phrases) -> String {
    let mut out = String::new();
    out.push_str(&stamp.year.to_string());
    out.push('-');
    out.push_str(&two_digits(stamp.month));
    out.push('-');
    out.push_str(&two_digits(stamp.day));
    out.push(' ');
    out.push_str(&two_digits(stamp.hour));
    out.push(':');
    out.push_str(&two_digits(stamp.minute));
    out.push(' ');
    out.push('(');
    out.push_str(&phrases.local_time);
    out.push_str(", ");
    out.push_str(&stamp.timezone_name);
    out.push(')');
    out
}

fn two_digits(value: u8) -> String {
    let mut text = value.to_string();
    if text.len() == 1 {
        text.insert(0, '0');
    }
    text
}

fn validate_stamp(stamp: &LocalStamp) -> Result<(), Error> {
    if !(1..=9999).contains(&stamp.year)
        || !(1..=12).contains(&stamp.month)
        || !(1..=31).contains(&stamp.day)
        || stamp.hour > 23
        || stamp.minute > 59
        || stamp.timezone_name.is_empty()
        || stamp.timezone_name.chars().any(is_line_break)
    {
        return Err(Error::bare(ErrorKind::BadStamp));
    }
    Ok(())
}

fn validate_version(version: &str) -> Result<(), Error> {
    if version.is_empty() || version.chars().any(is_line_break) {
        return Err(Error::bare(ErrorKind::BadVersion));
    }
    Ok(())
}

fn is_line_break(ch: char) -> bool {
    ch == '\n' || ch == '\r'
}

fn counted_body(kind: PackKind, items: &[Item], phrases: &Phrases) -> String {
    let me = sorted_tagged(items, Tag::Me);
    let work = sorted_tagged(items, Tag::Work);
    let sections = match kind {
        PackKind::Me => section(
            &phrases.section_me,
            &me,
            me.is_empty().then_some(phrases.empty_pack.as_str()),
        ),
        PackKind::Work => section(
            &phrases.section_work,
            &work,
            work.is_empty().then_some(phrases.empty_pack.as_str()),
        ),
        PackKind::Both => {
            let sentence =
                (me.is_empty() && work.is_empty()).then_some(phrases.empty_pack.as_str());
            join_sections(&[
                section(&phrases.section_me, &me, sentence),
                section(&phrases.section_work, &work, sentence),
            ])
        }
    };
    let mut counted = String::from("\n");
    counted.push_str(&sections);
    counted
}

fn sorted_tagged(items: &[Item], tag: Tag) -> Vec<Item> {
    let mut out: Vec<Item> = items
        .iter()
        .filter(|item| item.tag == tag)
        .cloned()
        .collect();
    out.sort_by(|left, right| {
        left.updated_unix_ms
            .cmp(&right.updated_unix_ms)
            .then(left.id.cmp(&right.id))
    });
    out
}

fn section(title: &str, items: &[Item], empty_sentence: Option<&str>) -> String {
    let mut out = String::new();
    out.push_str("## ");
    out.push_str(title);
    out.push('\n');
    if items.is_empty() {
        if let Some(sentence) = empty_sentence {
            out.push('\n');
            out.push_str(sentence);
            out.push('\n');
        }
        return out;
    }
    out.push('\n');
    for (index, item) in items.iter().enumerate() {
        if index > 0 {
            out.push('\n');
        }
        let text = normalize_newlines(&item.body);
        out.push_str(&text);
        if !out.ends_with('\n') {
            out.push('\n');
        }
    }
    out
}

fn join_sections(parts: &[String]) -> String {
    let mut out = String::new();
    for (index, part) in parts.iter().enumerate() {
        if index > 0 && !out.ends_with("\n\n") {
            out.push('\n');
        }
        out.push_str(part);
    }
    out
}

fn normalize_newlines(body: &str) -> String {
    let mut out = String::with_capacity(body.len());
    let mut chars = body.chars().peekable();
    while let Some(ch) = chars.next() {
        if ch == '\r' {
            if chars.peek() == Some(&'\n') {
                chars.next();
            }
            out.push('\n');
        } else {
            out.push(ch);
        }
    }
    while out.ends_with("\n\n") {
        out.pop();
    }
    out
}
