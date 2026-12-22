//! What the program tells the user. The form is the same for errors and notes (docs/ARCHITECTURE.md, "Messages"):
//!
//! ```text
//! enfilade: error: PLACE: PROBLEM
//! enfilade: help: WHAT TO DO
//! ```

use enfilade_level::LevelError;
use std::fmt::Display;
use std::io;

pub struct Message {
    /// A file, an option, or a place in one of them; empty if there is none.
    place: String,
    problem: String,
    help: Option<String>,
}

impl Message {
    pub fn new(problem: impl Display) -> Message {
        Message { place: String::new(), problem: problem.to_string(), help: None }
    }

    /// Puts a place before the one that the message has.
    pub fn at(mut self, place: impl Display) -> Message {
        self.place = if self.place.is_empty() { place.to_string() } else { format!("{place}: {}", self.place) };
        self
    }

    pub fn help(mut self, help: impl Display) -> Message {
        self.help = Some(help.to_string());
        self
    }

    pub fn print_note(&self) {
        self.print("note");
    }

    fn print(&self, kind: &str) {
        let place = if self.place.is_empty() { String::new() } else { format!("{}: ", self.place) };
        eprintln!("enfilade: {kind}: {place}{}", self.problem);
        if let Some(help) = &self.help {
            eprintln!("enfilade: help: {help}");
        }
    }
}

impl From<LevelError> for Message {
    fn from(error: LevelError) -> Message {
        Message { place: error.place, problem: error.problem, help: error.help }
    }
}

/// Why the program stops.
pub struct Failure {
    pub status: u8,
    message: Message,
}

impl Failure {
    pub fn print(&self) {
        self.message.print("error");
    }

    /// A file that cannot be read or written, as the operating system says.
    pub fn of_file(path: &str, what: &str, error: &io::Error) -> Failure {
        Failure { status: 1, message: Message::new(format!("{what}: {error}")).at(path) }
    }

    /// Input that is right, but too much for a number type of the program.
    pub fn too_large(message: Message) -> Failure {
        Failure { status: 1, message }
    }
}

/// What the user gave is wrong.
impl From<Message> for Failure {
    fn from(message: Message) -> Failure {
        Failure { status: 2, message }
    }
}
