use std::fmt;
use std::io;
use std::path::PathBuf;

#[derive(Debug)]
pub enum Error {
    /// A device could not be opened or read.
    Io { path: PathBuf, source: io::Error },
    /// The device with this id is not one of the opened devices.
    DeviceMissing(u64),
    /// What was read is not what a valid btrfs has.
    Corrupt(String),
    /// Valid, but not supported by this implementation.
    Incompatible(String),
}

pub type Result<T> = std::result::Result<T, Error>;

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Error::Io { path, source } => write!(f, "{}: {source}", path.display()),
            Error::DeviceMissing(devid) => write!(f, "device {devid} is missing"),
            Error::Corrupt(msg) => f.write_str(msg),
            Error::Incompatible(msg) => write!(f, "unsupported: {msg}"),
        }
    }
}

impl std::error::Error for Error {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Error::Io { source, .. } => Some(source),
            Error::DeviceMissing(_) | Error::Corrupt(_) | Error::Incompatible(_) => None,
        }
    }
}
