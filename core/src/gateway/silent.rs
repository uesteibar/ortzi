//! The gateway's rule for a reply that means "nothing to say" (`gateway/response_filters.py` of
//! Hermes 1.0.5 and 1.1.2). Such a reply is stored as it is, so this core has to know it.

/// The words that say it, in the gateway's canonical form.
const MARKERS: [&str; 10] = [
    "[SILENT]", "SILENT", "NO_REPLY", "NO REPLY", "[静默]", "静默", "[沉默]", "沉默", "[审核]",
    "审核",
];
/// Longer text is a message.
const LENGTH_CAP: usize = 64;

/// Whether a reply is nothing but the marker: the whole of it, or its first or last line.
pub(crate) fn is_silent(text: &str) -> bool {
    let mut lines = text.lines().filter(|l| !l.trim().is_empty());
    let first = lines.next();
    let last = lines.next_back();
    is_marker(text) || first.into_iter().chain(last).any(is_marker)
}

/// The part of a reply that still streams which can be shown: nothing of a line that may yet be
/// the marker, and nothing at all after a first line that is it.
pub(crate) fn held(text: &str) -> &str {
    let shown = text.trim_end();
    let last = shown.rfind('\n').map_or(0, |at| at + 1);
    let first = shown.lines().find(|l| !l.trim().is_empty());
    if last > 0 && first.is_some_and(is_marker) {
        ""
    } else if may_be_marker(&shown[last..]) {
        shown[..last].trim_end()
    } else {
        text
    }
}

fn is_marker(text: &str) -> bool {
    forms(text).is_some_and(|forms| forms.iter().any(|f| MARKERS.contains(&f.as_str())))
}

fn may_be_marker(line: &str) -> bool {
    forms(line).is_some_and(|forms| {
        // Punctuation alone says nothing yet.
        forms[1].is_empty()
            || forms
                .iter()
                .any(|f| !f.is_empty() && MARKERS.iter().any(|m| m.starts_with(f.as_str())))
    })
}

/// A short text as the markers are written, as it is and without the punctuation around it.
fn forms(text: &str) -> Option<[String; 2]> {
    let text: String = text.chars().filter(|c| !is_format(*c)).collect();
    let text = text.trim();
    if text.is_empty() || text.chars().count() > LENGTH_CAP {
        return None;
    }
    let bare = text.trim_matches(|c: char| {
        !c.is_alphanumeric() && !c.is_whitespace() && !matches!(c, '[' | ']')
    });
    Some([canonical(text), canonical(bare)])
}

fn canonical(text: &str) -> String {
    let words: Vec<&str> = text.split_whitespace().collect();
    let line = words.join(" ").to_uppercase();
    line.replace("[ ", "[").replace(" ]", "]")
}

/// The characters that do not show, such as a zero width space.
fn is_format(c: char) -> bool {
    matches!(
        c,
        '\u{00AD}' | '\u{200B}'..='\u{200F}' | '\u{202A}'..='\u{202E}' | '\u{2060}'..='\u{2064}' | '\u{FEFF}'
    )
}
