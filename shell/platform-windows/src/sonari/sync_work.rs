//! Sync with the other browsers on this PC: the door their extension comes in by, the folder it is
//! loaded from, and what was last had in common with each. What is to change is decided in
//! `shell_core::sonari::sync`; `docs/SYNC.md` tells the whole of it.

use std::cell::{Cell, RefCell};
use std::path::{Path, PathBuf};
use std::sync::mpsc::{Receiver, Sender, channel};
use std::sync::{Arc, Mutex, PoisonError};
use std::time::Duration;

use shell_core::SonariStrings;
use shell_core::i18n::fill;
use shell_core::sonari::sync::{COMPANION, Kept, PORT, entries, mark};
use shell_core::sonari::sync_door::{Door, Reply, Request};

use super::{Damage, SonariApp, history_page};
use crate::app_window::AppWakeHandle;

const FILES: [(&str, &str); 4] = [
    ("manifest.json", include_str!("companion/manifest.json")),
    ("sync.js", include_str!("companion/sync.js")),
    ("popup.html", include_str!("companion/popup.html")),
    ("popup.js", include_str!("companion/popup.js")),
];
/// How long a window has to answer.
const ANSWER_WAITS: Duration = Duration::from_secs(8);

type Asked = (Request, Sender<Reply>);

/// What every window has of it together.
#[derive(Default)]
pub(super) struct Sync {
    open: RefCell<Option<(Door, Receiver<Asked>)>>,
    kept: RefCell<Kept>,
    bells: Arc<Mutex<Vec<AppWakeHandle>>>,
    /// Somebody else has the port: not tried again until it is turned off and on.
    taken: Cell<bool>,
}

/// The folder the other browsers load the extension from.
pub(super) fn folder() -> PathBuf {
    super::web::data_folder().with_file_name("elsewhere-sync")
}

fn kept_file() -> PathBuf {
    super::data_dir().join("elsewhere-sync.json")
}

impl Sync {
    pub(super) fn rings(&self, bells: Vec<AppWakeHandle>) {
        *self.bells.lock().unwrap_or_else(PoisonError::into_inner) = bells;
    }

    /// Opens or shuts the door, as the settings have it.
    pub(super) fn turn(&self, on: bool) {
        if !on {
            self.taken.set(false);
            *self.open.borrow_mut() = None;
            return;
        }
        if self.open.borrow().is_some() || self.taken.get() {
            return;
        }
        let mut kept: Kept = std::fs::read_to_string(kept_file()).ok().and_then(|text| serde_json::from_str(&text).ok()).unwrap_or_default();
        if kept.token.len() < 32 {
            let Some(token) = new_token() else { return };
            kept.token = token;
        }
        let token = kept.token.clone();
        *self.kept.borrow_mut() = kept;
        self.save();
        write_extension(&folder(), &token);
        let (tell, asked) = channel::<Asked>();
        let bells = Arc::clone(&self.bells);
        let door = Door::open(PORT, token, move |request| {
            let (answer, answered) = channel();
            tell.send((request, answer)).map_err(|_| 503u16)?;
            bells.lock().unwrap_or_else(PoisonError::into_inner).iter().for_each(|bell| bell.wake());
            answered.recv_timeout(ANSWER_WAITS).unwrap_or(Err(503))
        });
        match door {
            Ok(door) => *self.open.borrow_mut() = Some((door, asked)),
            Err(_) => self.taken.set(true),
        }
    }

    /// The next one waiting for an answer.
    pub(super) fn next(&self) -> Option<Asked> {
        self.open.borrow().as_ref()?.1.try_recv().ok()
    }

    fn save(&self) {
        if let Ok(json) = serde_json::to_string(&*self.kept.borrow()) {
            super::write_atomically(&kept_file(), &json);
        }
    }

    /// How it goes, for the Settings: which browsers came, and when.
    pub(super) fn says(&self, t: &SonariStrings, offset: i64, hours_24: bool) -> String {
        if self.taken.get() {
            return t.sync_taken.to_string();
        }
        let kept = self.kept.borrow();
        let came: Vec<String> = kept.partners.values().filter(|p| p.last > 0).map(|p| format!("{} {}", p.name, history_page::time_of(p.last, offset, hours_24))).collect();
        if came.is_empty() { t.sync_how.to_string() } else { fill(t.sync_last, &[&came.join(", ")]) }
    }
}

fn new_token() -> Option<String> {
    use windows::Win32::Security::Cryptography::{BCRYPT_USE_SYSTEM_PREFERRED_RNG, BCryptGenRandom};
    let mut bytes = [0u8; 32];
    // SAFETY: Fills this buffer.
    unsafe { BCryptGenRandom(None, &mut bytes, BCRYPT_USE_SYSTEM_PREFERRED_RNG) }.is_ok().then(|| shell_core::sonari::update::to_hex(&bytes))
}

/// Writes the extension into `folder`, where it is not there as it is.
fn write_extension(folder: &Path, token: &str) {
    let config = format!("export const PORT = {PORT};\nexport const TOKEN = \"{token}\";\nexport const COMPANION = {COMPANION};\n");
    let _ = std::fs::create_dir_all(folder);
    for (name, text) in FILES.into_iter().chain([("config.js", config.as_str())]) {
        let file = folder.join(name);
        if std::fs::read_to_string(&file).ok().as_deref() != Some(text) {
            let _ = std::fs::write(file, text);
        }
    }
}

impl SonariApp {
    /// Answers the extension, being a window of the first profile. Whether the library changed.
    pub(super) fn answer_sync(&mut self, asked: &Request, sync: &Sync) -> (Reply, bool) {
        self.sync_library();
        if asked.to == "/mark" {
            return (Ok(format!(r#"{{"mark":"{}"}}"#, mark(&entries(&self.library.favorites)))), false);
        }
        let Ok(sent) = serde_json::from_str(&asked.body) else {
            return (Err(400), false);
        };
        let mut kept = sync.kept.borrow_mut();
        if kept.partners.is_empty() {
            // As it all was before the first sync ever, for whoever wants it back.
            let _ = std::fs::copy(&self.library_path, self.library_path.with_file_name("library-before-sync.json"));
        }
        let (answer, changed) = self.library.sync_with(&mut kept, sent, super::now_secs());
        drop(kept);
        if changed {
            self.touch_library();
            self.look_again_for_icons();
            self.relayout();
            self.damage.mark(Damage::Full);
        }
        // After the library: were this lost, the next sync adds what it knows already, and loses nothing.
        sync.save();
        (serde_json::to_string(&answer).map_err(|_| 500), changed)
    }

    /// The Settings say how it goes.
    pub(super) fn follow_sync(&mut self) {
        if !self.shows_settings() {
            return;
        }
        let says = self.shared.sync.says(self.strings(), self.library.utc_offset, self.lang.uses_24h());
        let (kept, t) = (super::github_token::is_kept(), self.strings());
        if self.about.token_status.is_empty() {
            self.about.token_status = if kept { t.update_token_kept } else { t.update_token_note }.to_string();
        }
        if self.about.sync_status != says {
            self.about.sync_status = says;
            self.damage.mark(Damage::Full);
        }
    }

    /// Takes the GitHub token from the clipboard, and looks for a new version with it.
    pub(super) fn paste_token(&mut self) {
        let text = crate::app_kit::clipboard::SystemClipboard.editor_text().unwrap_or_default();
        let t = self.strings();
        let kept = super::github_token::keep(&text);
        self.about.token_status = if kept { t.update_token_kept } else { t.update_token_none }.to_string();
        if kept {
            self.shared.updates.look_now(self.settings().auto_update);
        }
        self.damage.mark(Damage::Full);
    }
}
