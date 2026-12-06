//! Hands out only what each log gained since the agent last read it.

use std::collections::HashMap;
use std::io::{self, Read, Seek, SeekFrom};
use std::path::{Path, PathBuf};

#[derive(Default)]
pub struct Tail {
    offsets: HashMap<PathBuf, u64>,
}

impl Tail {
    /// The text added to `path` since the previous call. A file that shrank
    /// was replaced or rotated, so it is read from the start.
    pub fn read_new(&mut self, path: &Path) -> io::Result<String> {
        let mut file = match std::fs::File::open(path) {
            Ok(file) => file,
            Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(String::new()),
            Err(error) => return Err(error),
        };
        let len = file.metadata()?.len();
        let offset = self.offsets.entry(path.to_path_buf()).or_default();
        if len < *offset {
            *offset = 0;
        }
        file.seek(SeekFrom::Start(*offset))?;
        let mut bytes = Vec::new();
        file.read_to_end(&mut bytes)?;
        *offset += bytes.len() as u64;
        Ok(String::from_utf8_lossy(&bytes).into_owned())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn scratch(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("dango-ui-logs-{name}-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        dir.join("dango.log")
    }

    #[test]
    fn only_new_lines_come_back() {
        let path = scratch("new");
        std::fs::write(&path, "one\n").unwrap();
        let mut tail = Tail::default();
        assert_eq!(tail.read_new(&path).unwrap(), "one\n");
        assert_eq!(tail.read_new(&path).unwrap(), "");
        std::fs::write(&path, "one\ntwo\n").unwrap();
        assert_eq!(tail.read_new(&path).unwrap(), "two\n");
        std::fs::remove_dir_all(path.parent().unwrap()).unwrap();
    }

    #[test]
    fn a_replaced_file_is_read_from_the_start() {
        let path = scratch("rotated");
        std::fs::write(&path, "a long first line\n").unwrap();
        let mut tail = Tail::default();
        tail.read_new(&path).unwrap();
        std::fs::write(&path, "fresh\n").unwrap();
        assert_eq!(tail.read_new(&path).unwrap(), "fresh\n");
        std::fs::remove_dir_all(path.parent().unwrap()).unwrap();
    }

    #[test]
    fn a_missing_file_is_empty() {
        let mut tail = Tail::default();
        assert_eq!(tail.read_new(Path::new("does/not/exist.log")).unwrap(), "");
    }
}
