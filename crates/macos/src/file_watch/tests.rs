use std::path::Path;

use super::*;

#[test]
fn the_directory_of_a_path_is_its_parent() {
    assert_eq!(
        directory_of(Path::new("/c/paneleter/hotkeys.toml")),
        Path::new("/c/paneleter")
    );
}

#[test]
fn a_bare_file_name_lies_in_the_current_directory() {
    assert_eq!(directory_of(Path::new("hotkeys.toml")), Path::new("."));
}
