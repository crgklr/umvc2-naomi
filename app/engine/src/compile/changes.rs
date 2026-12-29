//! board/changes/: what becomes of a few places of Capcom's and UMVC2's files. Each change is between these lines, and what is there has to be
//! there as often as the first one says, or once:
//!
//! ```text
//! <<<<<<< 2
//! what is there
//! =======
//! what it becomes
//! >>>>>>>
//! ```
//!
//! If what it becomes is there already, that is fine too.

use super::{Trouble, text::read, unusable};
use std::path::Path;

/// The file's text with its changes, of which there may be none.
pub fn apply(folder: &Path, file: &str, text: String) -> Result<String, Trouble> {
    let changes = folder.join(format!("{file}.txt"));
    if changes.exists() { change(&read(&changes)?, file, text) } else { Ok(text) }
}

fn change(changes: &str, file: &str, mut text: String) -> Result<String, Trouble> {
    for change in changes.split("<<<<<<<").skip(1) {
        let parts = change.split_once('\n').and_then(|(times, rest)| {
            let (was, rest) = rest.split_once("\n=======\n")?;
            let (now, _) = rest.split_once(">>>>>>>")?;
            Some((times.trim().parse().unwrap_or(1), was, now.strip_suffix('\n').unwrap_or(now)))
        });
        let (times, was, now) = parts.ok_or_else(|| Trouble::here(format!("the changes to {file}")))?;
        let there = text.matches(was).count();
        // UMVC2 has made the same change itself, as with a fix that was passed on to it
        if there == 0 && text.matches(now).count() == times {
            continue;
        }
        if there != times {
            return Err(unusable(format!("{file}: {there} times {was:?}")));
        }
        text = text.replace(was, now);
    }
    Ok(text)
}

#[cfg(test)]
mod tests {
    use super::*;

    const CHANGES: &str = "Why.\n\n<<<<<<< 2\na = 1 ;\n=======\na = 2 ;\n>>>>>>>\n\n<<<<<<<\nb() ;\n=======\n>>>>>>>\n";

    #[test]
    fn a_change_needs_its_place() {
        let change = |text: &str| change(CHANGES, "x.c", text.to_owned());
        assert_eq!(change("a = 1 ;\na = 1 ;\nb() ;\n").unwrap(), "a = 2 ;\na = 2 ;\n\n");
        // it has become so by itself
        assert_eq!(change("a = 2 ;\na = 2 ;\nb() ;\n").unwrap(), "a = 2 ;\na = 2 ;\n\n");
        for other in ["a = 1 ;\nb() ;\n", "a = 3 ;\na = 3 ;\nb() ;\n", "a = 1 ;\na = 1 ;\n"] {
            assert!(matches!(change(other), Err(Trouble::Version(_))), "{other}");
        }
    }
}
