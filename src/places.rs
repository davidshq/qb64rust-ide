//! Go Back and Go Forward: the places the user jumped from and to, as one list with a position in it.

use std::path::PathBuf;

use crate::files::{moved, same_path};

/// The most places that are remembered.
const LIMIT: usize = 100;

/// A line and a column of a file, both counted from 0.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Place {
    /// The file. A program never saved has one of its own too.
    pub path: PathBuf,
    /// The line.
    pub line: u32,
    /// The column.
    pub column: u32,
}

impl Place {
    /// Whether the other place is on the same line, which is where going there would change nothing to see.
    fn same_line(&self, other: &Place) -> bool {
        self.line == other.line && same_path(&self.path, &other.path)
    }
}

/// The places, and which of them the user is at.
#[derive(Debug, Default)]
pub struct Places {
    list: Vec<Place>,
    at: usize,
}

impl Places {
    /// Records a jump. The places the user had gone back from are forgotten.
    pub fn jump(&mut self, from: Place, to: Place) {
        if from.same_line(&to) {
            return;
        }
        self.list.truncate(self.at + 1);
        if self.list.last().is_none_or(|last| !last.same_line(&from)) {
            self.list.push(from);
        }
        self.list.push(to);
        let over = self.list.len().saturating_sub(LIMIT);
        self.list.drain(..over);
        self.at = self.list.len() - 1;
    }

    /// The place before, for a cursor that is at `here` now. Go Forward then comes back to `here`.
    pub fn back(&mut self, here: Place) -> Option<Place> {
        let at = self.at.checked_sub(1)?;
        self.go(here, at)
    }

    /// The place after, for a cursor that is at `here` now.
    pub fn forward(&mut self, here: Place) -> Option<Place> {
        self.go(here, self.at + 1)
    }

    /// Goes to the place with the index `to`, and remembers `here` as the one left.
    fn go(&mut self, here: Place, to: usize) -> Option<Place> {
        let place = self.list.get(to)?.clone();
        self.list[self.at] = here;
        self.at = to;
        Some(place)
    }

    /// Forgets the places in `path`: a program never saved is gone with its tab.
    pub fn gone(&mut self, path: &std::path::Path) {
        let stays = |place: &Place| !same_path(&place.path, path);
        let until_here = self.list.iter().take(self.at + 1).filter(|place| stays(place)).count();
        self.list.retain(stays);
        self.at = until_here.saturating_sub(1);
    }

    /// The file `old` is now `new`, as after a Save As of a new program, or the folder `old` is.
    pub fn renamed(&mut self, old: &std::path::Path, new: &std::path::Path) {
        for place in &mut self.list {
            if let Some(path) = moved(&place.path, old, new) {
                place.path = path;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A place in a file at a line.
    fn place(path: &str, line: u32) -> Place {
        Place {
            path: path.into(),
            line,
            column: 0,
        }
    }

    #[test]
    fn back_and_forward_from_a_definition() {
        let mut places = Places::default();
        places.jump(place("game.bas", 80), place("turn.bm", 12));
        assert_eq!(places.back(place("turn.bm", 12)), Some(place("game.bas", 80)));
        assert_eq!(places.back(place("game.bas", 80)), None);
        assert_eq!(places.forward(place("game.bas", 80)), Some(place("turn.bm", 12)));
        assert_eq!(places.forward(place("turn.bm", 12)), None);
    }

    #[test]
    fn a_program_that_is_gone_is_passed_over() {
        let mut places = Places::default();
        places.jump(place("a.bas", 1), place("untitled1.bas", 0));
        places.jump(place("untitled1.bas", 0), place("b.bas", 2));
        places.gone("untitled1.bas".as_ref());
        assert_eq!(places.back(place("b.bas", 2)), Some(place("a.bas", 1)));
        assert_eq!(places.forward(place("a.bas", 1)), Some(place("b.bas", 2)));
        places.gone("a.bas".as_ref());
        places.gone("b.bas".as_ref());
        assert_eq!(places.back(place("c.bas", 1)), None);
        assert_eq!(places.forward(place("c.bas", 1)), None);
    }

    #[test]
    fn with_no_jump_there_is_nowhere_to_go() {
        let mut places = Places::default();
        assert_eq!(places.back(place("a.bas", 1)), None);
        assert_eq!(places.forward(place("a.bas", 1)), None);
    }

    /// Going forward comes back to where the cursor was when the user went back.
    #[test]
    fn the_place_left_is_remembered() {
        let mut places = Places::default();
        places.jump(place("a.bas", 1), place("b.bm", 10));
        assert_eq!(places.back(place("b.bm", 50)), Some(place("a.bas", 1)));
        assert_eq!(places.forward(place("a.bas", 1)), Some(place("b.bm", 50)));
    }

    /// A jump from the middle of the list forgets what was after it, and a jump to the same line is none.
    #[test]
    fn a_new_jump_replaces_what_was_ahead() {
        let mut places = Places::default();
        places.jump(place("a.bas", 1), place("a.bas", 20));
        places.jump(place("a.bas", 20), place("a.bas", 30));
        places.jump(place("a.bas", 30), place("a.bas", 30));
        places.back(place("a.bas", 30));
        places.jump(place("a.bas", 20), place("c.bas", 5));
        assert_eq!(places.forward(place("c.bas", 5)), None);
        assert_eq!(places.back(place("c.bas", 5)), Some(place("a.bas", 20)));
        assert_eq!(places.back(place("a.bas", 20)), Some(place("a.bas", 1)));
    }

    #[test]
    fn the_list_has_a_limit() {
        let mut places = Places::default();
        for line in 0..300 {
            places.jump(place("a.bas", line), place("a.bas", line + 1));
        }
        assert_eq!(places.list.len(), LIMIT);
        assert_eq!(places.back(place("a.bas", 300)), Some(place("a.bas", 299)));
    }
}
