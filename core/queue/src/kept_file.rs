//! The small JSON files that must never be lost.

use odd_tools::safe_file;
use serde::de::value::MapAccessDeserializer;
use serde::de::{DeserializeOwned, MapAccess, Visitor};
use serde::{Deserialize, Deserializer};
use std::fs;
use std::io;
use std::marker::PhantomData;
use std::path::{Path, PathBuf};
use std::time::Duration;

/// A file that is read and replaced as a whole.
pub(crate) struct KeptFile {
    path: PathBuf,
    /// What is there could not be read, and not be kept aside either. It must not be written over.
    in_danger: bool,
}

impl KeptFile {
    pub fn new(path: PathBuf) -> Self {
        Self { path, in_danger: false }
    }

    pub fn exists(&self) -> bool {
        self.path.is_file()
    }

    /// What is in it, or None when there is no file. One that can't be read is kept aside, so that nothing is lost for
    /// good.
    pub fn load<T: DeserializeOwned>(&mut self) -> Option<T> {
        self.in_danger = false;
        let read = self.read();
        let read = match read {
            Ok(None) => return None,
            Ok(Some(bytes)) => bytes,
            Err(_) => {
                self.keep_aside();
                return None;
            }
        };
        let text = String::from_utf8_lossy(read.strip_prefix(b"\xEF\xBB\xBF").unwrap_or(&read));
        match serde_json::from_str(&text) {
            Ok(value) => Some(value),
            Err(_) => {
                self.keep_aside();
                None
            }
        }
    }

    fn read(&self) -> io::Result<Option<Vec<u8>>> {
        for turn in 1.. {
            if !self.exists() {
                return Ok(None);
            }
            match fs::read(&self.path) {
                Ok(bytes) => return Ok(Some(bytes)),
                Err(e) if e.kind() == io::ErrorKind::NotFound => return Ok(None),
                // The window, the command line or a virus scanner may have it right now.
                Err(_) if turn < 10 => std::thread::sleep(Duration::from_millis(10 * turn)),
                Err(e) => return Err(e),
            }
        }
        Ok(None)
    }

    fn keep_aside(&mut self) {
        self.in_danger = fs::copy(&self.path, beside(&self.path, ".broken")).is_err() && self.exists();
    }

    pub fn save(&mut self, text: &str) -> io::Result<()> {
        if self.in_danger {
            self.keep_aside();
            if self.in_danger {
                return Err(io::Error::other("The file that is there can't be read."));
            }
        }
        safe_file::write_text(&self.path, text)
    }
}

fn beside(path: &Path, end: &str) -> PathBuf {
    let mut name = path.as_os_str().to_owned();
    name.push(end);
    name.into()
}

/// For a field that C# lets be null: then it is the default.
pub(crate) fn or_default<'de, D: Deserializer<'de>, T: Deserialize<'de> + Default>(from: D) -> Result<T, D::Error> {
    Ok(Option::deserialize(from)?.unwrap_or_default())
}

/// Reads only an object. Serde would also take a list of the values.
pub(crate) fn object<'de, D: Deserializer<'de>, T: Deserialize<'de>>(from: D) -> Result<T, D::Error> {
    struct Object<T>(PhantomData<T>);
    impl<'de, T: Deserialize<'de>> Visitor<'de> for Object<T> {
        type Value = T;
        fn expecting(&self, to: &mut std::fmt::Formatter) -> std::fmt::Result {
            to.write_str("an object")
        }
        fn visit_map<A: MapAccess<'de>>(self, all: A) -> Result<T, A::Error> {
            T::deserialize(MapAccessDeserializer::new(all))
        }
    }
    from.deserialize_map(Object(PhantomData))
}
