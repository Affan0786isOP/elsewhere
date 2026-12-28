//! What a profile starts with the first time Elsewhere opens.

use std::path::Path;

use shell_core::sonari::SonariPreferences;
use shell_core::sonari::settings::SonariSettings;

use super::{read_or_keep, write_atomically};

/// The preferences kept at `path`. Where there are none, and no library either, the profile is
/// new: it gets what a first run starts with, written down at once so that a first window that
/// writes nothing (a private one, or one that crashed) leaves the welcome screen to the next.
pub(super) fn kept_or_new(path: &Path, library: &Path) -> SonariPreferences {
    if path.exists() || library.exists() {
        return read_or_keep(path, SonariPreferences::from_json).unwrap_or_default();
    }
    let new = SonariPreferences { settings: SonariSettings::first_run(), ..SonariPreferences::default() };
    if let Some(json) = new.to_json_pretty() {
        write_atomically(path, &json);
    }
    new
}

#[cfg(test)]
mod tests {
    use super::*;

    fn folder(name: &str) -> std::path::PathBuf {
        let dir = std::env::temp_dir().join(format!("elsewhere-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).expect("a folder for the test");
        dir
    }

    #[test]
    fn only_an_empty_profile_is_welcomed() {
        let dir = folder("welcome");
        let (prefs, library) = (dir.join("sonari.json"), dir.join("sonari-library.json"));

        let new = kept_or_new(&prefs, &library);
        assert!(!new.settings.welcomed);
        // Written down: the next window reads the same, without being the first any more.
        assert!(prefs.exists());
        assert!(!kept_or_new(&prefs, &library).settings.welcomed);

        // One from before there was a welcome screen.
        std::fs::write(&prefs, r#"{"settings":{"favorites_bar":false}}"#).expect("a file");
        let old = kept_or_new(&prefs, &library);
        assert!(old.settings.welcomed && !old.settings.favorites_bar);

        // One that cannot be read is still somebody's.
        std::fs::write(&prefs, "{").expect("a file");
        assert!(kept_or_new(&prefs, &library).settings.welcomed);
        std::fs::remove_file(&prefs).expect("the file is there");
        std::fs::write(&library, "{}").expect("a file");
        assert!(kept_or_new(&prefs, &library).settings.welcomed);
        assert!(!prefs.exists());
        std::fs::remove_file(&library).expect("the file is there");
        let _ = std::fs::remove_dir_all(&dir);
    }
}
