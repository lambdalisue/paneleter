use crate::control::snapshot_name;
use paneleter_core::Snapshot;
use std::fs::{self, OpenOptions};
use std::io::Write;
use std::path::PathBuf;
use std::sync::atomic::{AtomicU64, Ordering};

#[derive(Debug, Clone)]
pub struct SnapshotStore {
    directory: PathBuf,
}
impl SnapshotStore {
    pub fn new(directory: PathBuf) -> Self {
        Self { directory }
    }
    fn path(&self, name: &str) -> Result<PathBuf, String> {
        snapshot_name(name)?;
        Ok(self.directory.join(format!("{name}.json")))
    }
    pub fn load(&self, name: &str) -> Result<Option<Snapshot>, String> {
        let path = self.path(name)?;
        match fs::read_to_string(&path) {
            Ok(text) => text
                .parse()
                .map(Some)
                .map_err(|error| format!("{}: {error}", path.display())),
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(None),
            Err(error) => Err(format!("{}: {error}", path.display())),
        }
    }
    pub fn save(&self, name: &str, snapshot: &Snapshot) -> Result<(), String> {
        static NEXT: AtomicU64 = AtomicU64::new(0);
        let path = self.path(name)?;
        let text = snapshot.to_json()?;
        let temporary = self.directory.join(format!(
            ".snapshot-{}-{}",
            std::process::id(),
            NEXT.fetch_add(1, Ordering::Relaxed)
        ));
        let write = || -> std::io::Result<()> {
            fs::create_dir_all(&self.directory)?;
            let mut options = OpenOptions::new();
            options.write(true).create_new(true);
            #[cfg(unix)]
            {
                use std::os::unix::fs::OpenOptionsExt;
                options.mode(0o600);
            }
            let mut file = options.open(&temporary)?;
            file.write_all(text.as_bytes())?;
            file.sync_all()?;
            fs::rename(&temporary, &path)?;
            // Persist the rename as well as the file contents.
            #[cfg(unix)]
            fs::File::open(&self.directory)?.sync_all()?;
            Ok(())
        };
        let result = write().map_err(|error| format!("cannot save {}: {error}", path.display()));
        if result.is_err() {
            let _ = fs::remove_file(&temporary);
        }
        result
    }
}

#[cfg(test)]
mod tests;
