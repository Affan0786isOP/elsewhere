//! Keeping the favorites the same here and in other browsers on this PC (Comet, Chrome), and taking
//! in their history. An extension there (`platform-windows/src/sonari/companion`) sends what that
//! browser has and does what the answer says. `docs/SYNC.md` tells the whole of it.
//!
//! Two lists alone cannot tell "added here" from "removed there", so what both had the last time is
//! kept for each browser (its *base*). A page counts as had by both only once that browser has shown
//! it: one that stopped halfway through is asked again, and nothing is taken for removed.

use std::collections::{BTreeMap, HashMap, HashSet};

use serde::{Deserialize, Serialize};

use super::library::{Bookmark, Library, MOST_DEPTH, Visit, is_remembered};

/// Where the extension finds Elsewhere, on this PC only.
pub const PORT: u16 = 47_615;
/// The extension's version. Raised with every change of its files, so that the ones installed take
/// the new ones.
pub const COMPANION: u32 = 1;
/// So many favorites may go at once before it looks like a mistake.
const MANY: usize = 20;
/// How many visits one request may bring.
const MOST_VISITS: usize = 5000;

/// One page in the favorites: the folders it is in, from the outermost, and its address.
#[derive(Clone, Debug, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
pub struct Spot {
    pub path: Vec<String>,
    pub url: String,
}

/// A page in the favorites and its name.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Entry {
    #[serde(flatten)]
    pub spot: Spot,
    pub title: String,
}

/// What is to be done to a browser's favorites.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case", tag = "do")]
pub enum Change {
    Add(Entry),
    Remove(Spot),
    Rename(Entry),
}

/// What making two lists one takes.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Merged {
    pub here: Vec<Change>,
    pub there: Vec<Change>,
    /// The next time's base.
    pub base: Vec<Entry>,
}

/// A visit to a page in another browser.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Seen {
    pub url: String,
    pub title: String,
    /// In milliseconds since 1970, as its browser has it.
    pub last: f64,
    pub count: u32,
    pub typed: u32,
}

/// What the extension sends.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Sent {
    /// The browser's own number, made when the extension was installed.
    pub id: String,
    /// What it is called.
    pub name: String,
    pub favorites: Vec<Entry>,
    pub history: Vec<Seen>,
}

/// What it is answered.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Answer {
    pub changes: Vec<Change>,
    /// Another one means the favorites here changed since.
    pub mark: String,
    pub companion: u32,
}

/// What is remembered of one browser.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Partner {
    pub name: String,
    /// When it last came, in seconds since 1970.
    pub last: i64,
    pub base: Vec<Entry>,
}

/// What sync keeps on disk.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Kept {
    /// What the extension proves itself with.
    pub token: String,
    pub partners: BTreeMap<String, Partner>,
}

/// Whether a page is one every browser can keep.
fn travels(url: &str) -> bool {
    let start = url.get(..8).unwrap_or(url).to_ascii_lowercase();
    is_remembered(url) && (start.starts_with("http://") || start.starts_with("https://"))
}

/// The pages of `items`, each once in its folder, in order.
pub fn entries(items: &[Bookmark]) -> Vec<Entry> {
    fn walk(items: &[Bookmark], path: &mut Vec<String>, known: &mut HashSet<Spot>, out: &mut Vec<Entry>) {
        for item in items {
            if item.is_folder() {
                path.push(item.title.clone());
                walk(item.items(), path, known, out);
                path.pop();
                continue;
            }
            let spot = Spot { path: path.clone(), url: item.url.clone() };
            if travels(&item.url) && known.insert(spot.clone()) {
                out.push(Entry { spot, title: item.title.clone() });
            }
        }
    }
    let mut out = Vec::new();
    walk(items, &mut Vec::new(), &mut HashSet::new(), &mut out);
    out
}

/// Tells one state of the favorites from another.
pub fn mark(entries: &[Entry]) -> String {
    // FNV-1a: the same in every run and version, as the extension keeps it.
    let mut hash = 0xcbf2_9ce4_8422_2325u64;
    let mut take = |text: &str| {
        for byte in text.bytes().chain([0]) {
            hash = (hash ^ u64::from(byte)).wrapping_mul(0x0100_0000_01b3);
        }
    };
    for entry in entries {
        entry.spot.path.iter().for_each(|name| take(name));
        take(&entry.spot.url);
        take(&entry.title);
    }
    format!("{hash:016x}")
}

/// Whether so much of `base` is gone from `now` that it is rather a list that was lost than pages
/// that were removed.
fn is_lost(now: &HashMap<&Spot, &str>, base: &[Entry]) -> bool {
    let gone = base.iter().filter(|e| !now.contains_key(&e.spot)).count();
    gone > 0 && (now.is_empty() || gone > MANY && gone * 2 > base.len())
}

/// Makes `here` and `there` one, `base` being what both had.
pub fn merge(here: &[Entry], there: &[Entry], base: &[Entry]) -> Merged {
    fn index(entries: &[Entry]) -> HashMap<&Spot, &str> {
        entries.iter().map(|e| (&e.spot, e.title.as_str())).collect()
    }
    let (ours, theirs) = (index(here), index(there));
    // A list that was lost takes nothing from the other: it gets all of it back.
    let had = if is_lost(&ours, base) || is_lost(&theirs, base) { HashMap::new() } else { index(base) };
    let mut out = Merged::default();
    for entry in here {
        let Some(&title) = theirs.get(&entry.spot) else {
            if had.contains_key(&entry.spot) {
                out.here.push(Change::Remove(entry.spot.clone()));
            } else {
                out.there.push(Change::Add(entry.clone()));
            }
            continue;
        };
        if title == entry.title {
            out.base.push(entry.clone());
        } else if had.get(&entry.spot) == Some(&title) {
            // Renamed here. Until it shows the new name, both still have the old one.
            out.there.push(Change::Rename(entry.clone()));
            out.base.push(Entry { spot: entry.spot.clone(), title: title.to_string() });
        } else {
            let named = Entry { spot: entry.spot.clone(), title: title.to_string() };
            out.here.push(Change::Rename(named.clone()));
            out.base.push(named);
        }
    }
    for entry in there.iter().filter(|e| !ours.contains_key(&e.spot)) {
        if had.contains_key(&entry.spot) {
            // Stays in the base until it is gone there.
            out.there.push(Change::Remove(entry.spot.clone()));
        } else {
            out.here.push(Change::Add(entry.clone()));
        }
        out.base.push(entry.clone());
    }
    out
}

/// The folder at `path` in `items`, made where there is none.
fn folder<'a>(mut items: &'a mut Vec<Bookmark>, path: &[String]) -> &'a mut Vec<Bookmark> {
    for name in path.iter().take(MOST_DEPTH - 1) {
        let at = items.iter().position(|b| b.is_folder() && b.title == *name).unwrap_or_else(|| {
            items.push(Bookmark { title: name.clone(), items: Some(Vec::new()), ..Bookmark::default() });
            items.len() - 1
        });
        items = items[at].items.get_or_insert_with(Vec::new);
    }
    items
}

/// Does `work` to every page at `spot`: folders of one name in one place are one to sync. A folder
/// `work` empties goes too.
fn at_spot(items: &mut Vec<Bookmark>, spot: &Spot, depth: usize, work: &mut impl FnMut(&mut Bookmark) -> bool) {
    let Some(name) = spot.path.get(depth) else {
        items.retain_mut(|b| b.is_folder() || b.url != spot.url || work(b));
        return;
    };
    items.retain_mut(|b| {
        if !b.is_folder() || b.title != *name {
            return true;
        }
        let inside = b.items.get_or_insert_with(Vec::new);
        let was_empty = inside.is_empty();
        at_spot(inside, spot, depth + 1, work);
        was_empty || !inside.is_empty()
    });
}

/// Does `changes` to the favorites `items`.
pub fn apply(items: &mut Vec<Bookmark>, changes: &[Change]) {
    for change in changes {
        match change {
            Change::Add(entry) => folder(items, &entry.spot.path).push(Bookmark {
                title: entry.title.clone(),
                url: entry.spot.url.clone(),
                ..Bookmark::default()
            }),
            Change::Remove(spot) => at_spot(items, spot, 0, &mut |_| false),
            Change::Rename(entry) => at_spot(items, &entry.spot, 0, &mut |page| {
                page.title.clone_from(&entry.title);
                true
            }),
        }
    }
}

impl Library {
    /// Takes in what a browser sent, and says what it has to do. The favorites or the history here
    /// changed when the second is true.
    pub fn sync_with(&mut self, kept: &mut Kept, mut sent: Sent, now: i64) -> (Answer, bool) {
        let mut known = HashSet::new();
        sent.favorites.retain(|e| travels(&e.spot.url) && e.spot.path.len() < MOST_DEPTH && known.insert(e.spot.clone()));
        let partner = kept.partners.entry(sent.id).or_default();
        let merged = merge(&entries(&self.favorites), &sent.favorites, &partner.base);
        apply(&mut self.favorites, &merged.here);
        self.tidy_favorites();
        *partner = Partner { name: sent.name.chars().take(40).collect(), last: now, base: merged.base };
        let visits: Vec<Visit> = sent.history.into_iter().take(MOST_VISITS).filter(|s| travels(&s.url)).map(|s| visit(s, now)).collect();
        let changed = !merged.here.is_empty() || !visits.is_empty();
        if !visits.is_empty() {
            self.merge_history(visits);
        }
        let answer = Answer { changes: merged.there, mark: mark(&entries(&self.favorites)), companion: COMPANION };
        (answer, changed)
    }
}

fn visit(seen: Seen, now: i64) -> Visit {
    let last = ((seen.last / 1000.0) as i64).clamp(0, now);
    Visit {
        url: seen.url,
        title: seen.title,
        last,
        count: seen.count.max(1),
        typed: seen.typed,
        recent: vec![(last, seen.typed > 0)],
        days: vec![last],
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn entry(path: &str, url: &str, title: &str) -> Entry {
        let path = path.split('/').filter(|p| !p.is_empty()).map(str::to_string).collect();
        Entry { spot: Spot { path, url: format!("https://{url}/") }, title: title.to_string() }
    }

    /// Another browser: it sends what it has and does as it is told.
    struct Other(&'static str, Vec<Bookmark>);

    impl Other {
        fn sync(&mut self, here: &mut Library, kept: &mut Kept) -> Vec<Change> {
            let sent = Sent { id: self.0.into(), name: self.0.into(), favorites: entries(&self.1), ..Sent::default() };
            let changes = here.sync_with(kept, sent, 1_000).0.changes;
            apply(&mut self.1, &changes);
            changes
        }
    }

    fn all(items: &[Bookmark]) -> Vec<Entry> {
        let mut all = entries(items);
        all.sort_by(|a, b| a.spot.cmp(&b.spot));
        all
    }

    fn of(entries: &[Entry]) -> Vec<Bookmark> {
        let mut items = Vec::new();
        apply(&mut items, &entries.iter().cloned().map(Change::Add).collect::<Vec<_>>());
        items
    }

    #[test]
    fn what_each_has_goes_to_the_others_and_so_does_what_is_removed() {
        let (mut here, mut kept) = (Library { favorites: of(&[entry("", "a", "A"), entry("Dev", "rust", "Rust")]), ..Library::default() }, Kept::default());
        let mut comet = Other("comet", of(&[entry("", "b", "B"), entry("Dev", "rust", "Rust")]));
        let mut chrome = Other("chrome", of(&[entry("Dev/Deep", "c", "C")]));
        for _ in 0..2 {
            comet.sync(&mut here, &mut kept);
            chrome.sync(&mut here, &mut kept);
        }
        assert_eq!(all(&here.favorites).len(), 4);
        assert_eq!((all(&comet.1), all(&chrome.1)), (all(&here.favorites), all(&here.favorites)));
        assert!(comet.sync(&mut here, &mut kept).is_empty(), "all is said");

        // Removed in one, gone from all; its folder too, once empty.
        apply(&mut chrome.1, &[Change::Remove(entry("Dev/Deep", "c", "").spot)]);
        apply(&mut here.favorites, &[Change::Remove(entry("", "a", "").spot)]);
        for _ in 0..2 {
            chrome.sync(&mut here, &mut kept);
            comet.sync(&mut here, &mut kept);
        }
        let left = [entry("", "b", "B"), entry("Dev", "rust", "Rust")];
        for items in [&here.favorites, &comet.1, &chrome.1] {
            assert_eq!(all(items), left);
        }
        assert_eq!(here.favorites.iter().find(|b| b.is_folder()).unwrap().items().len(), 1);
    }

    #[test]
    fn a_new_name_wins_over_the_one_both_had() {
        let mut here = Library { favorites: of(&[entry("", "a", "A"), entry("", "b", "B")]), ..Library::default() };
        let (mut kept, mut comet) = (Kept::default(), Other("comet", Vec::new()));
        comet.sync(&mut here, &mut kept);
        comet.sync(&mut here, &mut kept);
        here.favorites[0].title = "Here".into();
        comet.1[1].title = "There".into();
        comet.sync(&mut here, &mut kept);
        comet.sync(&mut here, &mut kept);
        let named = [entry("", "a", "Here"), entry("", "b", "There")];
        assert_eq!((all(&here.favorites), all(&comet.1)), (named.to_vec(), named.to_vec()));
    }

    #[test]
    fn a_browser_that_stopped_halfway_loses_nothing() {
        let mut here = Library { favorites: of(&[entry("", "a", "A"), entry("", "b", "B")]), ..Library::default() };
        let (mut kept, mut comet) = (Kept::default(), Other("comet", of(&[entry("", "x", "X")])));
        // Told to add both, it closed before it did.
        let sent = Sent { id: "comet".into(), favorites: entries(&comet.1), ..Sent::default() };
        assert_eq!(here.sync_with(&mut kept, sent, 1).0.changes.len(), 2);
        comet.sync(&mut here, &mut kept);
        assert_eq!((all(&here.favorites).len(), all(&comet.1).len()), (3, 3));
        // It shows them, as the extension does after every change.
        comet.sync(&mut here, &mut kept);
        // The same with one to remove: asked again, and not brought back.
        apply(&mut here.favorites, &[Change::Remove(entry("", "a", "").spot)]);
        comet.sync(&mut here, &mut kept);
        let sent = Sent { id: "comet".into(), favorites: vec![entry("", "a", "A"), entry("", "b", "B"), entry("", "x", "X")], ..Sent::default() };
        assert_eq!(here.sync_with(&mut kept, sent, 1).0.changes, [Change::Remove(entry("", "a", "").spot)]);
        assert_eq!(all(&here.favorites).len(), 2);
    }

    #[test]
    fn a_list_that_was_lost_comes_back_and_empties_no_other() {
        let many: Vec<Entry> = (0..60).map(|n| entry("", &format!("p{n}"), "P")).collect();
        let (mut here, mut kept) = (Library { favorites: of(&many), ..Library::default() }, Kept::default());
        let mut comet = Other("comet", Vec::new());
        comet.sync(&mut here, &mut kept);
        comet.sync(&mut here, &mut kept);
        for lost in [0, 10] {
            comet.1.truncate(lost);
            comet.sync(&mut here, &mut kept);
            assert_eq!((here.favorites.len(), comet.1.len()), (60, 60));
            comet.sync(&mut here, &mut kept);
            here.favorites.truncate(lost);
            comet.sync(&mut here, &mut kept);
            assert_eq!((here.favorites.len(), comet.1.len()), (60, 60));
            comet.sync(&mut here, &mut kept);
        }
        // A few less are a few removed.
        comet.1.truncate(50);
        comet.sync(&mut here, &mut kept);
        assert_eq!(here.favorites.len(), 50);
    }

    #[test]
    fn pages_only_this_browser_can_open_stay_here() {
        let mut here = Library { favorites: vec![Bookmark::page("Own", "mako://history"), Bookmark::page("A", "https://a/")], ..Library::default() };
        let mut comet = Other("comet", vec![Bookmark::page("Theirs", "chrome://settings")]);
        let mut kept = Kept::default();
        comet.sync(&mut here, &mut kept);
        comet.sync(&mut here, &mut kept);
        assert_eq!((here.favorites.len(), comet.1.len()), (2, 2));
    }

    #[test]
    fn history_comes_in_once() {
        let (mut here, mut kept) = (Library::default(), Kept::default());
        let seen = Seen { url: "https://a.com/".into(), title: "A".into(), last: 500_000.0, count: 3, typed: 1 };
        let sent = Sent { id: "comet".into(), history: vec![seen, Seen { url: "chrome://newtab".into(), ..Seen::default() }], ..Sent::default() };
        for _ in 0..2 {
            assert!(here.sync_with(&mut kept, sent.clone(), 1_000).1);
        }
        assert_eq!(here.history.len(), 1);
        assert_eq!((here.history[0].last, here.history[0].count), (500, 3));
    }

    #[test]
    fn it_is_written_as_the_extension_reads_it() {
        let add = serde_json::to_value(Change::Add(entry("Dev", "a", "A"))).unwrap();
        assert_eq!(add, serde_json::json!({"do": "add", "path": ["Dev"], "url": "https://a/", "title": "A"}));
        let sent: Sent = serde_json::from_str(r#"{"id":"1","name":"Comet","favorites":[{"path":[],"url":"https://a/","title":"A"}]}"#).unwrap();
        assert_eq!(sent.favorites, [entry("", "a", "A")]);
        assert_ne!(mark(&[entry("", "a", "A")]), mark(&[entry("", "a", "B")]));
    }
}
