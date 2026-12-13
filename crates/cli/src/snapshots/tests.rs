use super::*;
struct Scratch(PathBuf);
impl Scratch {
    fn new() -> Self {
        static NEXT: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
        let path = std::env::temp_dir().join(format!(
            "paneleter-snapshots-{}-{}",
            std::process::id(),
            NEXT.fetch_add(1, std::sync::atomic::Ordering::Relaxed)
        ));
        Scratch(path)
    }
}
impl Drop for Scratch {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}
fn snapshot() -> Snapshot {
    Snapshot {
        version: 1,
        displays: vec![],
        windows: vec![],
    }
}

#[test]
fn latest_and_named_snapshots_are_independent_and_roundtrip() {
    let scratch = Scratch::new();
    let store = SnapshotStore::new(scratch.0.clone());
    assert_eq!(store.load("latest").unwrap(), None);
    store.save("work", &snapshot()).unwrap();
    store.save("latest", &snapshot()).unwrap();
    assert_eq!(store.load("work").unwrap(), Some(snapshot()));
    assert_eq!(store.load("latest").unwrap(), Some(snapshot()));
    assert_eq!(fs::read_dir(&scratch.0).unwrap().count(), 2);
}

#[test]
fn corrupt_snapshots_and_escaping_names_are_errors() {
    let scratch = Scratch::new();
    let store = SnapshotStore::new(scratch.0.clone());
    fs::create_dir_all(&scratch.0).unwrap();
    fs::write(scratch.0.join("latest.json"), "version=999").unwrap();
    assert!(store.load("latest").is_err());
    assert_eq!(
        fs::read_to_string(scratch.0.join("latest.json")).unwrap(),
        "version=999"
    );
    assert!(store.save("../escape", &snapshot()).is_err());
}

#[cfg(unix)]
#[test]
fn saved_window_titles_are_not_world_readable() {
    use std::os::unix::fs::PermissionsExt;
    let scratch = Scratch::new();
    let store = SnapshotStore::new(scratch.0.clone());
    store.save("latest", &snapshot()).unwrap();
    assert_eq!(
        fs::metadata(scratch.0.join("latest.json"))
            .unwrap()
            .permissions()
            .mode()
            & 0o777,
        0o600
    );
}
