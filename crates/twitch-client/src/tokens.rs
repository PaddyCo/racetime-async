use std::{
    fs, io,
    io::Write,
    path::{Path, PathBuf},
};

use serde::{Deserialize, Serialize};

use crate::{Error, Result};

/// The parts of Twitch's answer we keep. No `Debug`, so they cannot be logged.
#[derive(Clone, Serialize, Deserialize)]
pub struct Tokens {
    pub access_token: String,
    pub refresh_token: String,
}

/// Where the sign-in is kept: apart from the database, so it does not end up
/// in backups, and readable only by the user.
pub struct TokenFile(pub PathBuf);

impl TokenFile {
    /// An unreadable file counts as not being signed in.
    pub fn load(&self) -> Option<Tokens> {
        serde_json::from_str(&fs::read_to_string(&self.0).ok()?).ok()
    }

    pub fn save(&self, tokens: &Tokens) -> Result<()> {
        let body = serde_json::to_vec(tokens).expect("strings can be serialized");
        self.write(&body).map_err(failed)
    }

    /// Replaces the file in one step: a refresh token works only once, so
    /// losing the new one would sign the user out.
    fn write(&self, body: &[u8]) -> io::Result<()> {
        let partial = self.0.with_extension("partial");
        delete(&partial)?;
        let mut options = fs::OpenOptions::new();
        options.write(true).create_new(true);
        #[cfg(unix)]
        std::os::unix::fs::OpenOptionsExt::mode(&mut options, 0o600);
        options.open(&partial)?.write_all(body)?;
        fs::rename(partial, &self.0)
    }

    pub fn delete(&self) -> Result<()> {
        delete(&self.0).map_err(failed)
    }
}

fn failed(error: io::Error) -> Error {
    Error::File(error.to_string())
}

fn delete(path: &Path) -> io::Result<()> {
    match fs::remove_file(path) {
        Err(error) if error.kind() != io::ErrorKind::NotFound => Err(error),
        _ => Ok(()),
    }
}
