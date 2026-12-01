//! One module per command, named like the C files in `cmds/`.

use std::io;

use crate::messages::{error, strerror};

pub mod inspect_dump_super;
pub mod inspect_dump_tree;
pub mod inspect_internal;

/// The command has failed and already reported why. The exit status is 1.
#[derive(Debug)]
pub struct Failed;

pub type Result = std::result::Result<(), Failed>;

impl From<io::Error> for Failed {
    /// Failure to write the output. A closed pipe is not worth a message.
    fn from(e: io::Error) -> Failed {
        if e.kind() != io::ErrorKind::BrokenPipe {
            error(format!("failed to write output: {}", strerror(&e)));
        }
        Failed
    }
}
