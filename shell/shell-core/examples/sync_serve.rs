//! Elsewhere's side of sync without its window, for `tools/sync-test` to try the extension against.
//! `sync_serve <token> <library.json>`: the file is read before every request and written after.

use std::sync::Mutex;

use shell_core::sonari::library::Library;
use shell_core::sonari::sync::{Kept, PORT, entries, mark};
use shell_core::sonari::sync_door::Door;

fn main() {
    let mut args = std::env::args().skip(1);
    let (token, file) = (args.next().expect("a token"), args.next().expect("a file"));
    let kept = Mutex::new(Kept::default());
    let _door = Door::open(PORT, token, move |asked| {
        let mut library = std::fs::read_to_string(&file).ok().and_then(|text| Library::from_json(&text)).unwrap_or_default();
        if asked.to == "/mark" {
            return Ok(format!(r#"{{"mark":"{}"}}"#, mark(&entries(&library.favorites))));
        }
        let sent = serde_json::from_str(&asked.body).map_err(|_| 400u16)?;
        let (answer, _) = library.sync_with(&mut kept.lock().unwrap(), sent, 4_000_000_000);
        std::fs::write(&file, library.to_json().unwrap()).unwrap();
        Ok(serde_json::to_string(&answer).unwrap())
    })
    .expect("the port is free");
    println!("ready");
    loop {
        std::thread::park();
    }
}
