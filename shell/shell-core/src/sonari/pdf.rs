//! The PDF viewer's decisions: whether a response the engine holds is ours to show, the page it is
//! answered with, what that page says to us, and the places remembered. The contract is
//! `docs/PDF_VIEWER.md`. All that comes from a server, a PDF or a page is untrusted.

use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

/// Where the viewer's files come from: a name no server can have, answered from this program.
pub const ORIGIN: &str = "https://pdf.elsewhere.invalid/";

/// The policy of the page a PDF is answered with.
pub const POLICY: &str = "default-src 'none'; script-src https://pdf.elsewhere.invalid blob: 'wasm-unsafe-eval'; worker-src blob:; style-src https://pdf.elsewhere.invalid 'unsafe-inline'; img-src blob: data: https://pdf.elsewhere.invalid; font-src blob: data: https://pdf.elsewhere.invalid; connect-src 'self' https://pdf.elsewhere.invalid blob:; form-action 'none'; base-uri 'none'";

/// The longest message heard from the page.
const MOST_SAID: usize = 4096;
/// The most places remembered.
const MOST_PLACES: usize = 200;
/// The longest address a place is remembered for.
const MOST_ADDRESS: usize = 4096;
/// The longest name a document has, in characters.
const MOST_NAME: usize = 180;
/// The headers of the server's that our answer keeps: what they set is the site's to set.
const KEPT: [&str; 2] = ["set-cookie", "strict-transport-security"];

/// The viewer's texts.
const TEXTS: &str = include_str!("../i18n/pdf/en.json");

#[derive(Deserialize)]
struct Id {
    #[serde(rename = "requestId")]
    id: String,
}

/// The engine's number for what `json`, a `Fetch.requestPaused`, holds. Read by itself, so that
/// whatever else is odd in the event, it can still be let go.
pub fn request_id(json: &str) -> Option<String> {
    serde_json::from_str::<Id>(json).ok().map(|id| id.id)
}

/// A response the engine holds: the parameters of `Fetch.requestPaused`.
pub struct Paused(Value);

/// A PDF to be shown by the viewer.
#[derive(Clone, Debug, PartialEq)]
pub struct Document {
    /// Its address, without the fragment.
    pub url: String,
    pub name: String,
    /// The headers of the server's to answer with too.
    pub kept: Vec<(String, String)>,
}

impl Paused {
    pub fn parse(json: &str) -> Option<Self> {
        serde_json::from_str(json).ok().map(Self)
    }

    fn url(&self) -> &str {
        self.0["request"]["url"].as_str().unwrap_or_default()
    }

    fn status(&self) -> i64 {
        self.0["responseStatusCode"].as_i64().unwrap_or(0)
    }

    fn header(&self, name: &str) -> Option<&str> {
        self.0["responseHeaders"]
            .as_array()?
            .iter()
            .find(|header| header["name"].as_str().is_some_and(|theirs| theirs.eq_ignore_ascii_case(name)))?["value"]
            .as_str()
    }

    /// Whether it answers the tab's own page, which set off for `going`, and no frame of it.
    pub fn is_main(&self, going: Option<&str>) -> bool {
        let dest = self.0["request"]["headers"].as_object().and_then(|headers| headers.iter().find(|(name, _)| name.eq_ignore_ascii_case("sec-fetch-dest")));
        let framed = dest.and_then(|(_, value)| value.as_str()).is_some_and(|dest| dest != "document");
        !framed && going.is_some_and(|going| same_address(going, self.url()))
    }

    /// Whether the server sends the request elsewhere: more of it is to come.
    pub fn is_redirect(&self) -> bool {
        matches!(self.status(), 301 | 302 | 303 | 307 | 308)
    }

    /// The PDF it is, when it is one the viewer shows: a page got, found, and not to be kept as a
    /// file.
    pub fn document(&self) -> Option<Document> {
        let url = without_fragment(self.url());
        let scheme = url.split_once(':').map(|(scheme, _)| scheme.to_ascii_lowercase())?;
        let file = scheme == "file";
        let got = self.0["request"]["method"].as_str() == Some("GET");
        if !(file || scheme == "http" || scheme == "https") || !got || self.status() != 200 || url.len() > 1 << 20 {
            return None;
        }
        let disposition = self.header("content-disposition").unwrap_or_default();
        let kind = disposition.split(';').next().unwrap_or_default().trim();
        if kind.eq_ignore_ascii_case("attachment") {
            return None;
        }
        let pdf = self.header("content-type").and_then(|kind| kind.split(';').next()).is_some_and(|kind| kind.trim().eq_ignore_ascii_case("application/pdf"));
        let named = file && url.split('?').next().is_some_and(|path| path.to_ascii_lowercase().ends_with(".pdf"));
        if !(pdf || named) {
            return None;
        }
        let kept = self.0["responseHeaders"].as_array().into_iter().flatten().filter_map(|header| {
            let (name, value) = (header["name"].as_str()?, header["value"].as_str()?);
            KEPT.iter().any(|kept| name.eq_ignore_ascii_case(kept)).then(|| (name.to_string(), value.to_string()))
        });
        Some(Document { url: url.to_string(), name: name(disposition, url), kept: kept.collect() })
    }
}

/// `url` as far as its fragment.
pub fn without_fragment(url: &str) -> &str {
    url.split('#').next().unwrap_or_default()
}

/// Whether two addresses are of one document: fragments aside, and however each is escaped.
pub fn same_address(a: &str, b: &str) -> bool {
    unescape(without_fragment(a)) == unescape(without_fragment(b))
}

/// The bytes `text` stands for, its `%XX` read.
fn unescape(text: &str) -> Vec<u8> {
    let mut bytes = Vec::with_capacity(text.len());
    let mut rest = text.as_bytes();
    while let [first, more @ ..] = rest {
        let escaped = (*first == b'%')
            .then(|| more.get(..2))
            .flatten()
            .filter(|hex| hex.iter().all(u8::is_ascii_hexdigit))
            .and_then(|hex| u8::from_str_radix(std::str::from_utf8(hex).ok()?, 16).ok());
        bytes.push(escaped.unwrap_or(*first));
        rest = if escaped.is_some() { &more[2..] } else { more };
    }
    bytes
}

/// The value of parameter `wanted` of a `Content-Disposition`, quotes and backslashes read.
fn parameter(disposition: &str, wanted: &str) -> Option<String> {
    let mut parts = Vec::new();
    let (mut part, mut quoted, mut escaped) = (String::new(), false, false);
    for c in disposition.chars() {
        match c {
            _ if escaped => {
                escaped = false;
                part.push(c);
            }
            '\\' if quoted => escaped = true,
            '"' => quoted = !quoted,
            ';' if !quoted => parts.push(std::mem::take(&mut part)),
            _ => part.push(c),
        }
    }
    parts.push(part);
    parts.iter().skip(1).find_map(|part| {
        let (name, value) = part.split_once('=')?;
        name.trim().eq_ignore_ascii_case(wanted).then(|| value.trim().to_string())
    })
}

/// What a PDF got from `url` with `disposition` is called: `filename*`, `filename`, or the end of
/// its address; safe as the name of a file.
pub fn name(disposition: &str, url: &str) -> String {
    let extended = parameter(disposition, "filename*").and_then(|value| {
        let mut parts = value.splitn(3, '\'');
        let (charset, _, text) = (parts.next()?, parts.next()?, parts.next()?);
        let bytes = unescape(text);
        if charset.eq_ignore_ascii_case("iso-8859-1") {
            return Some(bytes.into_iter().map(char::from).collect());
        }
        charset.eq_ignore_ascii_case("utf-8").then(|| String::from_utf8_lossy(&bytes).into_owned())
    });
    let last = || {
        let path = without_fragment(url).split('?').next().unwrap_or_default();
        let path = path.split_once("://").map_or(path, |(_, rest)| rest.split_once('/').map_or("", |(_, path)| path));
        String::from_utf8_lossy(&unescape(path.rsplit('/').next().unwrap_or_default())).into_owned()
    };
    let given = extended.or_else(|| parameter(disposition, "filename")).map(|name| clean(&name)).filter(|name| !name.is_empty());
    let mut name = given.unwrap_or_else(|| clean(&last()));
    if name.is_empty() {
        name = "document".into();
    }
    if !name.to_ascii_lowercase().ends_with(".pdf") {
        name.push_str(".pdf");
    }
    name
}

/// `name` with nothing a file may not be called, and nothing that turns the reading of it around.
fn clean(name: &str) -> String {
    let unseen = |c: char| c.is_control() || matches!(c, '\u{200b}'..='\u{200f}' | '\u{2028}'..='\u{202e}' | '\u{2066}'..='\u{2069}' | '\u{feff}');
    let name: String = name.chars().filter(|&c| !unseen(c)).map(|c| if "\\/:*?\"<>|".contains(c) { '-' } else { c }).collect();
    let name = name.trim_matches([' ', '.']);
    if name.chars().count() <= MOST_NAME {
        return name.to_string();
    }
    let start: String = name.chars().take(MOST_NAME - 4).collect();
    let pdf = if name.to_ascii_lowercase().ends_with(".pdf") { ".pdf" } else { "" };
    format!("{}{pdf}", start.trim_end_matches([' ', '.']))
}

/// The Windows path of a `file:` address; `None` when it is none.
pub fn local_path(url: &str) -> Option<String> {
    let url = without_fragment(url).split('?').next()?;
    let rest = url.get(..7).filter(|start| start.eq_ignore_ascii_case("file://")).map(|_| &url[7..])?;
    let (host, path) = rest.split_at(rest.find('/')?);
    let path = String::from_utf8(unescape(path)).ok()?.replace('/', "\\");
    if path.contains('\0') || host.contains(['\\', '%', '?']) {
        return None;
    }
    if !host.is_empty() && !host.eq_ignore_ascii_case("localhost") {
        // Another computer's share. `.` and `?` name devices, not computers.
        return (host != ".").then(|| format!("\\\\{host}{path}"));
    }
    let path = path.trim_start_matches('\\');
    let mut start = path.chars();
    let drive = start.next()?.is_ascii_alphabetic() && matches!(start.next()?, ':' | '|') && start.next() == Some('\\');
    drive.then(|| format!("{}:{}", &path[..1], &path[2..]))
}

/// The part of a file of `total` bytes a `Range` header asks for, as where it starts and how long
/// it is. `Ok(None)` when the whole is to be given, `Err` when nothing of it can be.
#[allow(clippy::result_unit_err)]
pub fn range(header: &str, total: u64) -> Result<Option<(u64, u64)>, ()> {
    let Some((from, to)) = header.trim().strip_prefix("bytes=").and_then(|one| one.split_once('-')) else {
        return Ok(None);
    };
    let number = |text: &str| text.trim().parse::<u64>().ok();
    let (first, last) = match (number(from), number(to)) {
        (Some(first), Some(last)) if first <= last => (first, last.min(total.saturating_sub(1))),
        (Some(first), None) if to.trim().is_empty() => (first, total.saturating_sub(1)),
        (None, Some(end)) if from.trim().is_empty() && end > 0 => (total.saturating_sub(end), total.saturating_sub(1)),
        (None, Some(0)) => return Err(()),
        // Several ranges, or nonsense: the whole.
        _ => return Ok(None),
    };
    if first >= total {
        return Err(());
    }
    Ok(Some((first, last - first + 1)))
}

/// The viewer's texts, by their keys.
pub fn texts() -> Value {
    serde_json::from_str(TEXTS).unwrap_or_else(|_| json!({}))
}

/// How the viewer is dressed: the window's theme and accent.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Look {
    pub dark: bool,
    /// As `0xRRGGBB`.
    pub accent: u32,
}

impl Default for Look {
    fn default() -> Self {
        Self { dark: true, accent: 0x2B_B3C0 }
    }
}

impl Look {
    fn theme(self) -> &'static str {
        if self.dark { "dark" } else { "light" }
    }

    fn accent(self) -> String {
        format!("#{:06X}", self.accent & 0x00FF_FFFF)
    }
}

/// The page a PDF is answered with: it reads `file`, is called `name` and opens at `place`.
pub fn page(file: &str, name: &str, look: Look, place: Option<&Place>) -> String {
    let setup = json!({
        "file": file, "name": name, "lang": "en", "texts": texts(),
        "theme": look.theme(), "accent": look.accent(), "place": place,
    });
    // With no `<` in it, nothing in it ends the script or starts a comment there.
    let setup = setup.to_string().replace('<', "\\u003c");
    let title = name.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;");
    let theme = look.theme();
    format!(
        "<!doctype html><html lang=\"en\" data-theme=\"{theme}\"><meta charset=\"utf-8\"><title>{title}</title>\n\
         <link rel=\"stylesheet\" href=\"{ORIGIN}ui/viewer.css\">\n\
         <script type=\"application/json\" id=\"setup\">{setup}</script>\n\
         <script type=\"module\" src=\"{ORIGIN}ui/viewer.mjs\"></script>\n"
    )
}

/// What the host says to the page.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Say {
    Find,
    Print,
    Save,
    /// In (1), out (-1), or as it was (0).
    Zoom(i8),
    Theme(Look),
}

impl Say {
    pub fn json(self) -> String {
        match self {
            Self::Find => json!({"sonari": "pdf", "do": "find"}),
            Self::Print => json!({"sonari": "pdf", "do": "print"}),
            Self::Save => json!({"sonari": "pdf", "do": "save"}),
            Self::Zoom(by) => json!({"sonari": "pdf", "do": "zoom", "by": by}),
            Self::Theme(look) => json!({"sonari": "pdf", "do": "theme", "theme": look.theme(), "accent": look.accent()}),
        }
        .to_string()
    }
}

/// How far in the pages are: a named fit, or a factor.
#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(untagged)]
pub enum Zoom {
    Named(String),
    Times(f64),
}

/// Where a document was left.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Place {
    pub page: u32,
    pub top: f64,
    pub zoom: Zoom,
    pub layout: String,
    pub side: String,
    pub paper: String,
}

impl Place {
    /// The place `said` tells of, held to what the contract allows. `None` when it tells of none.
    fn read(said: &Value) -> Option<Self> {
        let one_of = |key: &str, all: &[&str]| {
            let said = said[key].as_str().unwrap_or_default();
            all.iter().find(|one| **one == said).unwrap_or(&all[0]).to_string()
        };
        let zoom = match &said["zoom"] {
            Value::Number(times) => Zoom::Times(times.as_f64()?.clamp(0.1, 10.0)),
            _ => Zoom::Named(one_of("zoom", &["auto", "page-width", "page-fit"])),
        };
        let side = said["side"].as_str().unwrap_or_default();
        let plain = side.len() <= 16 && side.bytes().all(|b| b.is_ascii_lowercase());
        Some(Self {
            page: u32::try_from(said["page"].as_u64()?.clamp(1, 1_000_000)).ok()?,
            top: said["top"].as_f64().unwrap_or(0.0).clamp(-1e7, 1e7),
            zoom,
            layout: one_of("layout", &["scroll", "single", "two"]),
            side: if plain { side.to_string() } else { String::new() },
            paper: one_of("paper", &["plain", "sepia", "night"]),
        })
    }
}

/// What the page says.
#[derive(Clone, Debug, PartialEq)]
pub enum Message {
    /// The first page shows.
    Ready,
    Place(Place),
    /// It could not be opened: the engine's viewer is to.
    Engine,
    /// There are changes not saved, or no longer.
    Dirty(bool),
}

/// The message `json` is, when it is one of the viewer's.
pub fn message(json: &str) -> Option<Message> {
    if json.len() > MOST_SAID {
        return None;
    }
    let said: Value = serde_json::from_str(json).ok()?;
    if said["sonari"] != "pdf" {
        return None;
    }
    match said["do"].as_str()? {
        "ready" => Some(Message::Ready),
        "place" => Place::read(&said["place"]).map(Message::Place),
        "engine" => Some(Message::Engine),
        "dirty" => said["on"].as_bool().map(Message::Dirty),
        _ => None,
    }
}

/// The places remembered, the one left last at the end.
#[derive(Debug, Default, PartialEq)]
pub struct Places(Vec<(String, i64, Place)>);

impl Places {
    pub fn get(&self, url: &str) -> Option<&Place> {
        let url = without_fragment(url);
        self.0.iter().find(|(theirs, ..)| theirs == url).map(|(.., place)| place)
    }

    /// `url` was left at `place` at `now` (seconds since 1970).
    pub fn put(&mut self, url: &str, place: Place, now: i64) {
        let url = without_fragment(url);
        if url.len() > MOST_ADDRESS {
            return;
        }
        self.0.retain(|(theirs, ..)| theirs != url);
        self.0.push((url.to_string(), now, place));
        let over = self.0.len().saturating_sub(MOST_PLACES);
        self.0.drain(..over);
    }

    /// Forgets those of since `since`, or all: the history of then is cleared.
    pub fn forget(&mut self, since: Option<i64>) {
        self.0.retain(|(_, at, _)| since.is_some_and(|since| *at < since));
    }

    /// Takes in `older`, read from the disk, what was done meanwhile staying.
    pub fn take_older(&mut self, older: Self) {
        let newer = std::mem::replace(self, older);
        for (url, at, place) in newer.0 {
            self.put(&url, place, at);
        }
    }

    pub fn to_json(&self) -> String {
        let all: Vec<Value> = self.0.iter().map(|(url, at, place)| json!({"url": url, "at": at, "place": place})).collect();
        Value::Array(all).to_string()
    }

    pub fn from_json(text: &str) -> Self {
        let all: Vec<Value> = serde_json::from_str(text).unwrap_or_default();
        let mut places = Self::default();
        for one in all {
            if let (Some(url), Some(at), Some(place)) = (one["url"].as_str(), one["at"].as_i64(), Place::read(&one["place"])) {
                places.put(url, place, at);
            }
        }
        places
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn paused(url: &str, method: &str, status: u16, headers: &[(&str, &str)]) -> String {
        let headers: Vec<Value> = headers.iter().map(|(name, value)| json!({"name": name, "value": value})).collect();
        json!({"requestId": "interception-job-1.0", "frameId": "F", "resourceType": "Document",
            "request": {"url": url, "method": method, "headers": {}}, "responseStatusCode": status, "responseHeaders": headers})
        .to_string()
    }

    fn document(url: &str, method: &str, status: u16, headers: &[(&str, &str)]) -> Option<Document> {
        Paused::parse(&paused(url, method, status, headers)).unwrap().document()
    }

    const PDF: (&str, &str) = ("Content-Type", "application/pdf");

    #[test]
    fn only_a_pdf_got_and_found_is_taken() {
        let url = "https://a.example/b.pdf";
        assert!(document(url, "GET", 200, &[PDF]).is_some());
        assert!(document(url, "GET", 200, &[("content-type", "Application/PDF; qs=0.001")]).is_some());
        assert!(document(url, "GET", 200, &[PDF, ("Content-Disposition", "inline; filename=a.pdf")]).is_some());
        assert!(document(url, "POST", 200, &[PDF]).is_none());
        assert!(document(url, "GET", 206, &[PDF]).is_none());
        assert!(document(url, "GET", 404, &[PDF]).is_none());
        assert!(document(url, "GET", 200, &[("Content-Type", "text/html")]).is_none(), "the name alone says nothing on the web");
        assert!(document(url, "GET", 200, &[]).is_none());
        assert!(document(url, "GET", 200, &[PDF, ("Content-Disposition", "Attachment; filename=a.pdf")]).is_none());
        assert!(document("data:application/pdf,x", "GET", 200, &[PDF]).is_none());
        assert!(document("file:///C:/a/B.PDF#page=2", "GET", 200, &[]).is_some());
        assert!(document("file:///C:/a/b.txt", "GET", 200, &[]).is_none());
    }

    #[test]
    fn what_the_server_sets_for_the_site_is_kept() {
        let found = document("https://a.example/x", "GET", 200, &[PDF, ("Set-Cookie", "a=1"), ("Content-Security-Policy", "sandbox")]).unwrap();
        assert_eq!(found.kept, [("Set-Cookie".to_string(), "a=1".to_string())]);
    }

    #[test]
    fn a_frames_response_is_not_the_tabs() {
        let event = Paused::parse(&paused("https://a.example/b%C3%A9.pdf", "GET", 200, &[PDF])).unwrap();
        assert!(event.is_main(Some("https://a.example/bé.pdf#page=3")));
        assert!(!event.is_main(Some("https://a.example/")));
        assert!(!event.is_main(None));
        let framed = json!({"request": {"url": "https://a.example/x", "headers": {"Sec-Fetch-Dest": "iframe"}}});
        assert!(!Paused(framed).is_main(Some("https://a.example/x")));
    }

    #[test]
    fn the_number_is_read_whatever_else_is_there() {
        assert_eq!(request_id(r#"{"request":{"postData":"\ud800"},"requestId":"7"}"#).as_deref(), Some("7"));
        assert_eq!(request_id("{}"), None);
        assert_eq!(request_id("nonsense"), None);
    }

    #[test]
    fn a_name_comes_from_the_headers_or_the_address_and_is_safe() {
        let url = "https://a.example/files/The%20report?x=1#page=2";
        assert_eq!(name("", url), "The report.pdf");
        assert_eq!(name(r#"inline; filename="a;b \"c\".pdf""#, url), "a;b -c-.pdf");
        assert_eq!(name("inline; filename=old.pdf; filename*=UTF-8''n%C3%A9w.pdf", url), "néw.pdf");
        assert_eq!(name("inline; filename*=iso-8859-1'en'%E9.pdf", url), "é.pdf");
        assert_eq!(name("inline; filename=\"../../evil\u{202e}fdp.exe\"", url), "-..-evilfdp.exe.pdf");
        assert_eq!(name("inline; filename=\"  \"", url), "The report.pdf");
        assert_eq!(name("", "https://a.example/"), "document.pdf");
        assert_eq!(name("", "https://a.example"), "document.pdf");
        assert_eq!(name("", "file:///C:/x/%2e%2e%5Cy.pdf"), "-y.pdf");
        assert!(name(&format!("x; filename={}.pdf", "é".repeat(500)), url).chars().count() <= MOST_NAME);
    }

    #[test]
    fn a_file_address_is_a_path() {
        assert_eq!(local_path("file:///C:/a%20b/%C3%A9.pdf#p").as_deref(), Some("C:\\a b\\é.pdf"));
        assert_eq!(local_path("file://server/share/a.pdf").as_deref(), Some("\\\\server\\share\\a.pdf"));
        assert_eq!(local_path("file://./pipe/a"), None);
        assert_eq!(local_path("file:///etc/a.pdf"), None);
        assert_eq!(local_path("file:///C:/a%00.pdf"), None);
        assert_eq!(local_path("https://a/b.pdf"), None);
        assert_eq!(local_path("file:///%3F/a"), None);
    }

    #[test]
    fn a_range_is_held_to_the_file() {
        assert_eq!(range("", 10), Ok(None));
        assert_eq!(range("bytes=0-3", 10), Ok(Some((0, 4))));
        assert_eq!(range("bytes=4-", 10), Ok(Some((4, 6))));
        assert_eq!(range("bytes=-3", 10), Ok(Some((7, 3))));
        assert_eq!(range("bytes=8-99", 10), Ok(Some((8, 2))));
        assert_eq!(range("bytes=-99", 10), Ok(Some((0, 10))));
        assert_eq!(range("bytes=10-", 10), Err(()));
        assert_eq!(range("bytes=0-", 0), Err(()));
        assert_eq!(range("bytes=0-1,3-4", 10), Ok(None));
    }

    #[test]
    fn nothing_in_the_setup_ends_its_script() {
        let name = "</script><!--<script>&.pdf";
        let html = page("https://a.example/x", name, Look::default(), None);
        assert!(html.contains("<title>&lt;/script&gt;&lt;!--&lt;script&gt;&amp;.pdf</title>"));
        let setup = html.split("id=\"setup\">").nth(1).unwrap().split("</script>").next().unwrap();
        assert!(!setup.contains('<'));
        let setup: Value = serde_json::from_str(setup).unwrap();
        assert_eq!(setup["name"], name);
        assert_eq!(setup["accent"], "#2BB3C0");
        assert_eq!(setup["theme"], "dark");
        assert_eq!(setup["place"], Value::Null);
    }

    #[test]
    fn only_the_viewers_messages_are_heard_and_they_are_held_to_the_contract() {
        assert_eq!(message(r#"{"sonari":"pdf","do":"engine"}"#), Some(Message::Engine));
        assert_eq!(message(r#"{"do":"dirty","on":true,"sonari":"pdf"}"#), Some(Message::Dirty(true)));
        assert_eq!(message(r#"{"sonari":"af","do":"engine"}"#), None);
        assert_eq!(message(r#"{"sonari":"pdf","do":"open","path":"C:\\x"}"#), None);
        assert_eq!(message(&format!(r#"{{"sonari":"pdf","do":"engine","x":"{}"}}"#, "a".repeat(MOST_SAID))), None);
        let said = r#"{"sonari":"pdf","do":"place","place":{"page":3,"top":1.5,"zoom":99,"layout":"odd","side":"<x>","paper":"night"}}"#;
        let Some(Message::Place(place)) = message(said) else { panic!("no place") };
        assert_eq!((place.page, place.zoom.clone(), place.layout.as_str(), place.side.as_str(), place.paper.as_str()), (3, Zoom::Times(10.0), "scroll", "", "night"));
        assert_eq!(message(r#"{"sonari":"pdf","do":"place","place":{}}"#), None);
    }

    fn at(page: u32) -> Place {
        Place::read(&json!({"page": page, "zoom": "page-fit"})).unwrap()
    }

    #[test]
    fn places_are_by_address_and_the_oldest_goes() {
        let mut places = Places::default();
        for n in 0..=MOST_PLACES {
            places.put(&format!("https://a.example/{n}#x"), at(1), n as i64);
        }
        assert_eq!(places.get("https://a.example/0"), None);
        assert_eq!(places.get("https://a.example/1#other"), Some(&at(1)));
        places.put("https://a.example/1", at(7), 500);
        places.put("https://a.example/new", at(2), 501);
        assert_eq!(places.get("https://a.example/1"), Some(&at(7)), "used again, it is not the oldest");
        assert_eq!(places.get("https://a.example/2"), None);
        assert_eq!(Places::from_json(&places.to_json()), places);
        places.forget(Some(501));
        assert_eq!((places.get("https://a.example/new"), places.get("https://a.example/1")), (None, Some(&at(7))));
        places.forget(None);
        assert_eq!(places, Places::default());
    }

    #[test]
    fn what_was_done_while_the_disk_was_read_stays() {
        let (mut now, mut before) = (Places::default(), Places::default());
        before.put("a:1", at(1), 1);
        before.put("a:2", at(1), 2);
        now.put("a:1", at(5), 3);
        now.take_older(before);
        assert_eq!((now.get("a:1"), now.get("a:2")), (Some(&at(5)), Some(&at(1))));
    }

    #[test]
    fn every_text_says_something_and_its_marks_are_whole() {
        let texts: std::collections::BTreeMap<String, String> = serde_json::from_str(TEXTS).unwrap();
        for (key, text) in texts {
            assert!(!text.trim().is_empty(), "{key} is empty");
            let mut rest = text.as_str();
            while let Some(at) = rest.find(['{', '}']) {
                let (digits, after) = rest[at..].strip_prefix('{').and_then(|mark| mark.split_once('}')).unwrap_or_else(|| panic!("{key}: a brace alone"));
                assert!(!digits.is_empty() && digits.bytes().all(|b| b.is_ascii_digit()), "{key}: {{{digits}}}");
                rest = after;
            }
        }
    }
}
