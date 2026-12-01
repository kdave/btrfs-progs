use std::fmt::Display;
use std::io::{self, Write};

pub fn error(msg: impl Display) {
    eprintln!("ERROR: {msg}");
}

/// Flush the buffered output first, so that it shows up before the message.
pub fn error_flushing(out: &mut impl Write, msg: impl Display) {
    let _ = out.flush();
    error(msg);
}

/// The text of an I/O error without the "(os error N)" suffix, like `%m`.
pub fn strerror(e: &io::Error) -> String {
    let text = e.to_string();
    match text.find(" (os error") {
        Some(end) => text[..end].to_string(),
        None => text,
    }
}
