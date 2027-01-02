//! Formulas in what a bot says: `$…$` in a line and `$$…$$` on lines of their own. Money, paths,
//! variables of a shell and code stay text.
//!
//! The Markdown that a shell draws holds a formula in a form that its Markdown reader keeps whole:
//! a formula in a line is code that begins with [`IN_LINE`], and a formula on lines of its own is
//! a block of code of the language `math`. The text that is copied, read aloud and found keeps the
//! formula as the bot wrote it.

use std::ops::Range;

use crate::parts::{code_in, fence_of, run_of, without_bullet};

/// What a formula in a line begins with, inside its code. No bot writes it.
pub(crate) const IN_LINE: char = '\u{E000}';
/// A formula in a line is not longer: a `$` before more is not one. It bounds what a reply that
/// streams holds back.
const LONGEST: usize = 240;
const SIGN: char = '$';
const BLOCK: &str = "$$";

/// The Markdown with its formulas as code. `open`: more of the last line may come. Then a
/// formula that is not decided yet is left out, and what follows it.
pub(crate) fn with_math(text: &str, open: bool) -> String {
    if !text.contains(SIGN) {
        return text.to_string();
    }
    let mut out = String::with_capacity(text.len());
    let lines: Vec<&str> = text.split_inclusive('\n').collect();
    let mut fence: Option<(char, usize)> = None;
    let mut listed = false;
    let mut blank_before = true;
    let mut at = 0;
    while at < lines.len() {
        let line = lines[at];
        let bare = line.trim();
        if let Some((sign, length)) = fence {
            if run_of(bare, sign) >= length && bare.chars().all(|c| c == sign) {
                fence = None;
            }
            out.push_str(line);
            at += 1;
            continue;
        }
        if let Some(opened) = fence_of(bare) {
            fence = Some(opened);
            out.push_str(line);
            at += 1;
            blank_before = false;
            continue;
        }
        // While it streams, a last line of spaces may still get words.
        let blank = |line: &str| line.trim().is_empty() && (line.ends_with('\n') || !open);
        if blank(line) {
            out.push_str(line);
            at += 1;
            blank_before = true;
            continue;
        }
        let indented = line.starts_with("    ") || line.starts_with('\t');
        if blank_before && indented && !listed {
            out.push_str(line);
            at += 1;
            continue;
        }
        // A paragraph: the lines up to a blank one or a fence.
        let end = (at..lines.len())
            .find(|&next| {
                let line = lines[next];
                next > at && (blank(line) || fence_of(line.trim()).is_some())
            })
            .unwrap_or(lines.len());
        let last = end == lines.len();
        for line in &lines[at..end] {
            listed = without_bullet(line).is_some() || listed && line.starts_with([' ', '\t']);
        }
        let paragraph = lines[at..end].concat();
        let held = Paragraph::new(&paragraph, open && last).write(&mut out);
        if held {
            return out;
        }
        at = end;
        blank_before = false;
    }
    out
}

struct Paragraph<'a> {
    text: &'a str,
    code: Vec<Range<usize>>,
    /// A sign of code that nothing closes yet. What follows it may still turn into code.
    loose: Option<usize>,
    /// More of it may come.
    more: bool,
    /// More of its last line may come.
    open: bool,
}

/// What a place in a paragraph is.
enum Found {
    /// A formula over these bytes.
    Formula(Range<usize>, String),
    /// It may still become one: nothing from here on can be shown yet.
    Open,
    /// Nothing, for this many bytes.
    Past(usize),
}

impl<'a> Paragraph<'a> {
    fn new(text: &'a str, more: bool) -> Self {
        let (code, loose) = code_in(text);
        Self {
            text,
            code,
            loose: loose.filter(|_| more),
            more,
            open: more && !text.ends_with('\n'),
        }
    }

    /// Writes the paragraph. `true`: it held back its end.
    fn write(&self, out: &mut String) -> bool {
        let mut from = 0;
        let mut lines = self.text.split_inclusive('\n').peekable();
        let mut start = 0;
        while let Some(line) = lines.next() {
            let here = start..start + line.len();
            start = here.end;
            if let Some(end) = self.block(here.clone()) {
                out.push_str(&self.text[from..here.start]);
                match end {
                    Some((end, tex)) => {
                        let indent = &line[..line.len() - line.trim_start().len()];
                        out.push_str(&block_of(indent, &tex, self.text[..end].ends_with('\n')));
                        from = end;
                        while lines.peek().is_some() && start < end {
                            start += lines.next().map_or(0, str::len);
                        }
                    }
                    None => return true,
                }
                continue;
            }
            let mut at = here.start;
            let bare_end = here.start + line.trim_end_matches(['\n', '\r']).len();
            while at < bare_end {
                if let Some(code) = self.code.iter().find(|code| code.contains(&at)) {
                    at = code.end;
                    continue;
                }
                match self.formula(at, bare_end) {
                    Found::Formula(range, tex) => {
                        out.push_str(&self.text[from..range.start]);
                        out.push_str(&in_line(&tex));
                        from = range.end;
                        at = range.end;
                    }
                    Found::Open => {
                        out.push_str(&self.text[from..at]);
                        return true;
                    }
                    Found::Past(length) => at += length,
                }
            }
        }
        out.push_str(&self.text[from..]);
        false
    }

    /// A formula on lines of its own that begins with this line: where it ends and what it says.
    /// `Some(None)`: it is not over yet. `None`: no formula begins here.
    fn block(&self, line: Range<usize>) -> Option<Option<(usize, String)>> {
        let text = &self.text[line.clone()];
        let inset = text.len() - text.trim_start().len();
        if inset > 3 || !text.trim_start().starts_with(BLOCK) {
            return None;
        }
        let inside_from = line.start + inset + BLOCK.len();
        let rest = &self.text[inside_from..];
        let Some(close) = self.block_end(rest) else {
            // Half a `$$` at the end stays a formula in a line.
            let first = rest.split('\n').next().unwrap_or_default();
            let said_more = rest.contains('\n') || !first.trim().is_empty();
            let may = self.more && (said_more || text.trim() == BLOCK || !self.open);
            return may.then_some(None);
        };
        let end = inside_from + close + BLOCK.len();
        let after = &self.text[end..];
        let line_end = after.find('\n').map_or(self.text.len(), |at| end + at + 1);
        // Only a formula stands on its lines.
        if !self.text[end..line_end].trim().is_empty() {
            return None;
        }
        if self.open && line_end == self.text.len() {
            // More of its last line may come, and then it is a formula in a line.
            return Some(None);
        }
        let tex = rest[..close].trim().to_string();
        if tex.is_empty() {
            return None;
        }
        Some(Some((line_end, tex)))
    }

    /// Where the `$$` that ends a block is, in the text after its opening `$$`.
    fn block_end(&self, rest: &str) -> Option<usize> {
        rest.find(BLOCK)
    }

    /// What begins at `at`, in a line that ends at `end`.
    fn formula(&self, at: usize, end: usize) -> Found {
        let rest = &self.text[at..end];
        let Some(sign) = rest.chars().next() else {
            return Found::Past(1);
        };
        if sign == '\\' {
            let next = rest[1..].chars().next();
            return Found::Past(
                1 + next
                    .filter(char::is_ascii_punctuation)
                    .map_or(0, char::len_utf8),
            );
        }
        if sign != SIGN {
            return Found::Past(sign.len_utf8());
        }
        let undecided = if self.open && end == self.text.len() {
            Found::Open
        } else {
            Found::Past(1)
        };
        let before = self.text[..at].chars().next_back();
        if let Some(inside) = rest.strip_prefix(BLOCK) {
            return match inside.find(BLOCK) {
                Some(close) if !inside[..close].trim().is_empty() => {
                    let range = at..at + BLOCK.len() + close + BLOCK.len();
                    self.decided(range, inside[..close].trim())
                }
                Some(_) => Found::Past(BLOCK.len() * 2),
                None if inside.len() <= LONGEST => undecided,
                None => Found::Past(BLOCK.len()),
            };
        }
        let opens = before.is_none_or(|c| !c.is_alphanumeric() && !matches!(c, '/' | '\\' | '$'));
        let Some(first) = rest[1..].chars().next() else {
            return if opens { undecided } else { Found::Past(1) };
        };
        if !opens || first.is_whitespace() {
            return Found::Past(1);
        }
        let inside = &rest[1..];
        let Some(close) = unescaped_sign(inside) else {
            return if inside.len() <= LONGEST {
                undecided
            } else {
                Found::Past(1)
            };
        };
        let tex = &inside[..close];
        let after = inside[close + 1..].chars().next();
        let closes = !tex.ends_with(char::is_whitespace)
            && after.is_none_or(|c| !c.is_alphanumeric() && c != SIGN)
            && tex.len() <= LONGEST;
        if !closes {
            return Found::Past(1);
        }
        if after.is_none() && self.open && end == self.text.len() {
            // A letter or a digit may still follow it.
            return Found::Open;
        }
        self.decided(at..at + 1 + close + 1, tex)
    }

    /// A formula, unless code that is not closed yet may still hold it.
    fn decided(&self, range: Range<usize>, tex: &str) -> Found {
        if self.loose.is_some_and(|loose| loose < range.start) {
            return Found::Open;
        }
        Found::Formula(range, tex.to_string())
    }
}

/// Where the first `$` is that no `\` escapes.
fn unescaped_sign(text: &str) -> Option<usize> {
    let mut escaped = false;
    for (at, c) in text.char_indices() {
        match c {
            SIGN if !escaped => return Some(at),
            '\\' => escaped = !escaped,
            _ => escaped = false,
        }
    }
    None
}

/// Code that no backtick of the formula ends.
fn in_line(tex: &str) -> String {
    let ticks = "`".repeat(longest_run(tex) + 1);
    let space = if tex.ends_with('`') { " " } else { "" };
    format!("{ticks}{IN_LINE}{tex}{space}{ticks}")
}

fn block_of(indent: &str, tex: &str, line_ends: bool) -> String {
    let fence = "`".repeat((longest_run(tex) + 1).max(3));
    let mut block = format!("{indent}{fence}math\n");
    for line in tex.lines() {
        block.push_str(indent);
        block.push_str(line.trim_end());
        block.push('\n');
    }
    block.push_str(indent);
    block.push_str(&fence);
    if line_ends {
        block.push('\n');
    }
    block
}

fn longest_run(text: &str) -> usize {
    let mut longest = 0;
    let mut run = 0;
    for c in text.chars() {
        run = if c == '`' { run + 1 } else { 0 };
        longest = longest.max(run);
    }
    longest
}

#[cfg(test)]
mod tests {
    use super::*;

    fn shown(text: &str) -> String {
        with_math(text, false).replace(IN_LINE, "§")
    }

    /// What a bot writes, and the Markdown that a shell draws, with `§` for [`IN_LINE`].
    const CASES: &[(&str, &str)] = &[
        ("No formula.", "No formula."),
        ("The area is $\\pi r^2$.", "The area is `§\\pi r^2`."),
        ("$a$ and $b$", "`§a` and `§b`"),
        ("(rate $r$)", "(rate `§r`)"),
        ("$$x^2$$ in a line", "`§x^2` in a line"),
        (
            "$$\nrate = \\frac{24}{102}\n$$",
            "```math\nrate = \\frac{24}{102}\n```",
        ),
        ("$$ e = mc^2 $$", "```math\ne = mc^2\n```"),
        (
            "Before:\n$$\na\nb\n$$\nAfter $c$.",
            "Before:\n```math\na\nb\n```\nAfter `§c`.",
        ),
        ("- item\n  $$\n  x\n  $$", "- item\n  ```math\n  x\n  ```"),
        ("> [!NOTE]\n> Then $y$.", "> [!NOTE]\n> Then `§y`."),
        // Money, paths and variables of a shell.
        ("$5 and $10", "$5 and $10"),
        ("It costs $5, or $10.", "It costs $5, or $10."),
        ("From $5-$10 a day", "From $5-$10 a day"),
        ("US$5 and US$10", "US$5 and US$10"),
        ("Cost: $ 5 or 6 $", "Cost: $ 5 or 6 $"),
        ("/usr/$lib/$arch", "/usr/$lib/$arch"),
        ("$HOME/$USER", "$HOME/$USER"),
        ("echo $PATH:$HOME", "echo $PATH:$HOME"),
        ("echo $A $B", "echo $A $B"),
        ("Escaped \\$x\\$ stays.", "Escaped \\$x\\$ stays."),
        ("$$ $$", "$$ $$"),
        // Code.
        ("`$x$` is code", "`$x$` is code"),
        ("```\n$x$\n$$\ny\n$$\n```", "```\n$x$\n$$\ny\n$$\n```"),
        ("    $x$ indented", "    $x$ indented"),
        ("A `b` then $c$", "A `b` then `§c`"),
        ("Tick in it: $a`b$", "Tick in it: ``§a`b``"),
    ];

    #[test]
    fn formulas_are_found_and_money_paths_and_code_stay_text() {
        for (text, drawn) in CASES {
            assert_eq!(shown(text), *drawn, "{text}");
        }
    }

    /// Every case as it arrives, a letter at a time: what shows is the start of what will show,
    /// so that no half formula shows as text and then turns into one.
    #[test]
    fn a_formula_that_streams_shows_only_when_it_is_decided() {
        for (text, _) in CASES {
            let whole = with_math(text, false);
            for (at, _) in text.char_indices().skip(1).chain([(text.len(), ' ')]) {
                let now = with_math(&text[..at], true);
                assert!(
                    whole.starts_with(now.trim_end()),
                    "{:?} shows {now:?}, later {whole:?}",
                    &text[..at]
                );
            }
        }
    }

    #[test]
    fn what_is_not_a_formula_shows_before_it_ends() {
        assert_eq!(with_math("It costs $5 and", true), "It costs ");
        assert_eq!(
            with_math("It costs $5 and\nmore", true),
            "It costs $5 and\nmore"
        );
        assert_eq!(with_math("Then $x$ is", true), "Then `\u{E000}x` is");
        let long = format!("Pay ${} more", "9".repeat(LONGEST + 1));
        assert_eq!(with_math(&long, true), long);
    }
}
