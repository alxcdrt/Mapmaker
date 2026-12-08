//! Which file is open, and protecting unsaved work.

use std::path::{Path, PathBuf};

/// Something that replaces the current map.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Leave {
    New,
    Open,
    Close,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Answer {
    Save,
    Discard,
    Cancel,
}

/// What to do after the user answers.
#[derive(Debug, PartialEq, Eq)]
pub enum Next {
    Stay,
    Go(Leave),
}

#[derive(Default)]
pub struct Files {
    pub path: Option<PathBuf>,
    asking: Option<Leave>,
}

impl Files {
    /// What the user must be asked about.
    pub fn asking(&self) -> Option<Leave> {
        self.asking
    }

    /// Starts leaving the current map. Returns false if the user has to be
    /// asked first.
    pub fn leave(&mut self, leave: Leave, unsaved: bool) -> bool {
        if self.asking.is_none() && unsaved {
            self.asking = Some(leave);
        }
        self.asking.is_none()
    }

    /// Handles the user's answer. `save` returns whether saving succeeded.
    pub fn answer(&mut self, answer: Answer, save: impl FnOnce(&mut Self) -> bool) -> Next {
        let Some(leave) = self.asking.take() else {
            return Next::Stay;
        };
        let go = match answer {
            Answer::Save => save(self),
            Answer::Discard => true,
            Answer::Cancel => false,
        };
        if go { Next::Go(leave) } else { Next::Stay }
    }

    pub fn title(&self, unsaved: bool) -> String {
        let name = self.path.as_deref().and_then(Path::file_stem);
        let name = name.map_or("Untitled".into(), |n| n.to_string_lossy());
        let mark = if unsaved { "*" } else { "" };
        format!("{mark}{name} - Mapmaker")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn nothing_is_asked_without_unsaved_changes() {
        let mut files = Files::default();
        for leave in [Leave::New, Leave::Open, Leave::Close] {
            assert!(files.leave(leave, false));
            assert_eq!(files.asking(), None);
        }
    }

    #[test]
    fn unsaved_changes_are_protected() {
        for leave in [Leave::New, Leave::Open, Leave::Close] {
            for (answer, saved, next) in [
                (Answer::Save, true, Next::Go(leave)),
                (Answer::Save, false, Next::Stay),
                (Answer::Discard, false, Next::Go(leave)),
                (Answer::Cancel, true, Next::Stay),
            ] {
                let mut files = Files::default();
                assert!(!files.leave(leave, true));
                assert_eq!(files.asking(), Some(leave));
                let mut tried = false;
                let result = files.answer(answer, |_| {
                    tried = true;
                    saved
                });
                assert_eq!(result, next);
                assert_eq!(tried, answer == Answer::Save);
                assert_eq!(files.asking(), None);
            }
        }
    }

    #[test]
    fn the_first_question_stands() {
        let mut files = Files::default();
        files.leave(Leave::New, true);
        assert!(!files.leave(Leave::Close, true));
        assert_eq!(files.asking(), Some(Leave::New));
    }

    #[test]
    fn the_title_shows_the_file_and_unsaved_changes() {
        let mut files = Files::default();
        assert_eq!(files.title(false), "Untitled - Mapmaker");
        files.path = Some("worlds/Eldermere.mapmaker".into());
        assert_eq!(files.title(true), "*Eldermere - Mapmaker");
    }
}
