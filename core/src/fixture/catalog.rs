//! The made-up skills and commands of every bot of the fixture.

use crate::slash::{Catalog, Skill};

/// `(name, what it does, how often used, whether it came with Hermes)`. More rows than the list
/// shows at once. The last one came with Hermes and was never used: only a search finds it.
const SKILLS: [(&str, &str, u64, bool); 14] = [
    (
        "weekly-review",
        "Sum up the week and plan the next one",
        42,
        false,
    ),
    (
        "meeting-notes",
        "Turn rough notes into decisions and tasks",
        31,
        false,
    ),
    (
        "morning-brief",
        "What changed overnight and what is due today",
        27,
        false,
    ),
    (
        "proofread",
        "Fix the spelling and keep the voice",
        19,
        false,
    ),
    (
        "release-notes",
        "Write the notes of a release from its changes",
        14,
        false,
    ),
    (
        "travel-plan",
        "A day by day plan with trains and places",
        11,
        false,
    ),
    ("budget-check", "Compare the month with the budget", 8, true),
    (
        "recipe-box",
        "Find a recipe for what is in the fridge",
        6,
        false,
    ),
    (
        "read-later",
        "Keep a link with three lines about it",
        5,
        false,
    ),
    (
        "bug-report",
        "Steps, what happened and what should have",
        4,
        false,
    ),
    (
        "garden-log",
        "Note what was planted and when to water",
        2,
        false,
    ),
    (
        "quiz-me",
        "Ask questions about a page until it sticks",
        1,
        false,
    ),
    (
        "sketch-idea",
        "A first drawing of a screen in plain boxes",
        0,
        false,
    ),
    (
        "unit-convert",
        "Convert between units and currencies",
        0,
        true,
    ),
];

const COMMANDS: [&str; 3] = ["context", "usage", "plan"];

/// The one command that the fixture answers by itself, and its answer.
pub(super) const ANSWERED: &str = "/context";
pub(super) const ANSWER: &str = "**Context** 12 000 of 200 000 tokens used (6%)\n\n\
    - System and tools: 8 200\n\
    - Skills: 1 400\n\
    - This conversation: 2 400\n\n\
    The conversation is shortened by itself when it reaches 160 000 tokens.";

/// What the fixture answers once it has compressed a chat.
pub(super) const COMPRESSED: &str = "🗜️ Compressed: 128 → 22 messages\n\
    Approx request size: ~96,000 → ~21,000 tokens";

pub(super) fn catalog() -> Catalog {
    let skills = SKILLS.map(|(name, about, usage, bundled)| Skill {
        name: name.to_string(),
        about: about.to_string(),
        usage,
        bundled,
    });
    Catalog::new(skills.into(), COMMANDS.map(str::to_string))
}
