//! The PDF viewer's host: it takes a tab's PDF over, answering it with a page of ours at the same
//! address, serves that page's files, and hears what it says. What is taken over, and what is
//! heard, is decided in `shell_core::sonari::pdf`; the contract is `docs/PDF_VIEWER.md`.
//!
//! **A response the engine holds for us is held until we let it go, and its tab with it.** So it is
//! in a [`Held`] from the moment its number is read, and letting go of a `Held` sends it on.

use std::cell::{Cell, RefCell};
use std::collections::HashMap;
use std::io::{Cursor, Read, Seek, SeekFrom};
use std::path::{Path, PathBuf};
use std::rc::{Rc, Weak};
use std::sync::OnceLock;
use std::sync::mpsc::{Receiver, Sender, channel};

use serde_json::json;
use shell_core::sonari::extensions::base64;
use shell_core::sonari::pdf::{self, Look, Message, ORIGIN, Paused, Places, Say};
use webview2_com::Microsoft::Web::WebView2::Win32::*;
use webview2_com::{
    CallDevToolsProtocolMethodCompletedHandler, ContentLoadingEventHandler, NavigationStartingEventHandler, SourceChangedEventHandler, WebMessageReceivedEventHandler,
    WebResourceRequestedEventHandler,
};
use windows_core_wv::{HSTRING, Interface};

use super::image;
use super::web::{devtools, on_devtools, read, read_bool};
use crate::app_window::AppWakeHandle;

/// The file a profile remembers the places in.
pub(super) const FILE: &str = "sonari-pdf.json";
/// The viewer, packed (`docs/PDF_VIEWER.md`).
static UI: &[u8] = include_bytes!("ui.zip");
/// The most of a file that is read into memory for one answer.
const MOST: u64 = 512 << 20;
/// The responses that are held for us: those of documents, once their headers are there.
const HOLD: &str = r#"{"patterns":[{"urlPattern":"*","resourceType":"Document","requestStage":"Response"}]}"#;

/// What the viewer of a page needs of the window that page is in, as that is now.
pub(super) struct Host {
    /// Whether the settings have PDFs shown by our viewer.
    pub wanted: Box<dyn Fn() -> bool>,
    pub look: Box<dyn Fn() -> Look>,
    pub wake: Box<dyn Fn() -> AppWakeHandle>,
    /// Takes back what is done to pages that are not ours: darkening, hiding.
    pub stand_aside: Box<dyn Fn()>,
    /// Where places are remembered; nowhere in a private window.
    pub places: Option<PathBuf>,
}

/// A document the tab was answered with our page for.
struct Shown {
    url: String,
    /// What a local file is read by, and its path.
    file: Option<(String, PathBuf)>,
}

#[derive(Default)]
struct State {
    /// Responses are held for us.
    holding: bool,
    /// The Web Inspector holds them its own way now, and lets them go.
    lent: bool,
    /// The page's files cannot be served: nothing is held.
    unfit: bool,
    /// Where the tab's page last set off for, until its response comes.
    going: Option<String>,
    /// Our page was answered and is not there yet.
    coming: Option<Shown>,
    /// The page there is ours.
    shown: Option<Shown>,
    /// The address to be given to the engine's viewer, once.
    engine: Option<String>,
    /// There are changes not saved.
    dirty: bool,
}

/// The viewer of one tab's page.
pub(super) struct Viewer {
    view: ICoreWebView2,
    environment: ICoreWebView2Environment,
    host: Host,
    /// Whether the page there is ours, for its keys.
    shows: Rc<Cell<bool>>,
    state: RefCell<State>,
    /// What the held responses are told by. Let go of while they are held, they would stay so.
    hears: RefCell<Option<ICoreWebView2DevToolsProtocolEventReceiver>>,
}

/// A response the engine holds. However this is let go of, the response is: fulfilled, or else sent
/// on as it came.
struct Held {
    view: ICoreWebView2,
    request: String,
    answered: bool,
    /// Run when our page was meant for it and it is sent on instead.
    failed: Option<Box<dyn FnOnce()>>,
}

impl Drop for Held {
    fn drop(&mut self) {
        if !self.answered {
            if let Some(failed) = self.failed.take() {
                failed();
            }
            devtools(&self.view, "Fetch.continueRequest", &json!({"requestId": self.request}).to_string(), || {});
        }
    }
}

impl Held {
    /// Answers it with `params` of `Fetch.fulfillRequest`; when the engine will not, it goes on as
    /// it came and `failed` is run.
    fn fulfill(mut self, params: &str, failed: impl FnOnce() + 'static) {
        self.failed = Some(Box::new(failed));
        let view = self.view.clone();
        // The handler owns the response: run or only let go of, it does not stay held.
        let mut held = Some(self);
        let handler = CallDevToolsProtocolMethodCompletedHandler::create(Box::new(move |result, _| {
            if let Some(mut held) = held.take() {
                // An error leaves it to the drop here.
                held.answered = result.is_ok();
            }
            Ok(())
        }));
        // SAFETY: A DevTools method on this thread's page. Refused at once, the handler is let go
        // of here, and with it the response.
        let _ = unsafe { view.CallDevToolsProtocolMethod(windows_core_wv::w!("Fetch.fulfillRequest"), &HSTRING::from(params), &handler) };
    }
}

/// A response `view` holds, told by `json`: it is let go of on every way out of here but the ones
/// that say why.
fn paused(viewer: &Weak<Viewer>, view: &ICoreWebView2, json: &str) {
    let Some(request) = pdf::request_id(json) else {
        // With no number to answer by: what is held is let go all at once, and held anew.
        if let Some(viewer) = viewer.upgrade().filter(|viewer| !viewer.state.borrow().lent) {
            viewer.state.borrow_mut().holding = false;
            devtools(view, "Fetch.disable", "{}", || {});
            viewer.sync();
        }
        return;
    };
    let viewer = viewer.upgrade();
    // The inspector's own holding: it lets go of what it does not keep, and what it keeps is its.
    if viewer.as_ref().is_some_and(|viewer| viewer.state.borrow().lent) {
        return;
    }
    let held = Held { view: view.clone(), request, answered: false, failed: None };
    if let Some(viewer) = viewer {
        viewer.answer(held, json);
    }
}

impl Viewer {
    /// Gives page `view` its viewer; `shows` says from now on whether the page there is it.
    pub(super) fn attach(view: &ICoreWebView2, environment: &ICoreWebView2Environment, shows: Rc<Cell<bool>>, host: Host) -> Rc<Self> {
        let viewer = Rc::new(Self { view: view.clone(), environment: environment.clone(), host, shows, state: RefCell::default(), hears: RefCell::default() });
        if let Some(path) = &viewer.host.places {
            with_store(path, (viewer.host.wake)(), |_| {});
        }
        // Without the files there is no viewer: responses are only held when this went well.
        if viewer.listen().is_ok() {
            viewer.sync();
        } else {
            viewer.state.borrow_mut().unfit = true;
        }
        viewer
    }

    fn listen(self: &Rc<Self>) -> windows_core_wv::Result<()> {
        let view = &self.view;
        let mut token = 0i64;
        let filter = HSTRING::from(format!("{ORIGIN}*"));
        let (going, began, moved, said, asked) = (Rc::downgrade(self), Rc::downgrade(self), Rc::downgrade(self), Rc::downgrade(self), Rc::downgrade(self));
        // SAFETY: A filter and event registrations on this thread's page.
        unsafe {
            match view.cast::<ICoreWebView2_22>() {
                // A worker asks for files too.
                Ok(view) => view.AddWebResourceRequestedFilterWithRequestSourceKinds(&filter, COREWEBVIEW2_WEB_RESOURCE_CONTEXT_ALL, COREWEBVIEW2_WEB_RESOURCE_REQUEST_SOURCE_KINDS_ALL)?,
                Err(_) => view.AddWebResourceRequestedFilter(&filter, COREWEBVIEW2_WEB_RESOURCE_CONTEXT_ALL)?,
            }
            view.add_WebResourceRequested(
                &WebResourceRequestedEventHandler::create(Box::new(move |_, args| match (asked.upgrade(), args) {
                    (Some(viewer), Some(args)) => viewer.serve(&args),
                    _ => Ok(()),
                })),
                &mut token,
            )?;
            view.add_NavigationStarting(
                &NavigationStartingEventHandler::create(Box::new(move |_, args| {
                    if let (Some(viewer), Some(args)) = (going.upgrade(), args) {
                        let url = read(|out| args.Uri(out));
                        let sent_on = read_bool(|out| args.IsRedirected(out));
                        let mut state = viewer.state.borrow_mut();
                        if !sent_on {
                            state.engine.take_if(|engine| !pdf::same_address(engine, &url));
                        }
                        state.going = Some(url);
                    }
                    Ok(())
                })),
                &mut token,
            )?;
            view.add_ContentLoading(
                &ContentLoadingEventHandler::create(Box::new(move |view, _| {
                    if let (Some(viewer), Some(view)) = (began.upgrade(), view) {
                        let url = read(|out| view.Source(out));
                        let mut state = viewer.state.borrow_mut();
                        state.shown = state.coming.take().filter(|coming| pdf::same_address(&coming.url, &url));
                        state.dirty = false;
                        viewer.shows.set(state.shown.is_some());
                    }
                    Ok(())
                })),
                &mut token,
            )?;
            view.add_SourceChanged(
                &SourceChangedEventHandler::create(Box::new(move |view, _| {
                    if let (Some(viewer), Some(view)) = (moved.upgrade(), view) {
                        let url = read(|out| view.Source(out));
                        let mut state = viewer.state.borrow_mut();
                        state.shown.take_if(|shown| !pdf::same_address(&shown.url, &url));
                        viewer.shows.set(state.shown.is_some());
                    }
                    Ok(())
                })),
                &mut token,
            )?;
            view.add_WebMessageReceived(
                &WebMessageReceivedEventHandler::create(Box::new(move |_, args| {
                    if let (Some(viewer), Some(args)) = (said.upgrade(), args) {
                        let source = read(|out| args.Source(out));
                        // Only the page we answered with is heard.
                        let ours = viewer.state.borrow().shown.as_ref().is_some_and(|shown| pdf::same_address(&shown.url, &source));
                        if ours && let Some(message) = pdf::message(&read(|out| args.WebMessageAsJson(out))) {
                            viewer.hear(message);
                        }
                    }
                    Ok(())
                })),
                &mut token,
            )?;
        }
        Ok(())
    }

    /// Holds documents' responses, or no longer, as the settings have it now.
    pub(super) fn sync(self: &Rc<Self>) {
        let wanted = (self.host.wanted)();
        {
            let state = self.state.borrow();
            if state.lent || state.unfit || state.holding == wanted {
                return;
            }
        }
        if !wanted {
            self.state.borrow_mut().holding = false;
            // What is held goes on by this too.
            return devtools(&self.view, "Fetch.disable", "{}", || {});
        }
        // Nothing is held before there is something to hear of it.
        if self.hears.borrow().is_none() {
            let (viewer, view) = (Rc::downgrade(self), self.view.clone());
            let receiver = on_devtools(&self.view, "Fetch.requestPaused", move |json, session| {
                // A frame's own holding is whoever asked for it: ours is only the page's.
                if session.is_empty() {
                    paused(&viewer, &view, &json);
                }
            });
            *self.hears.borrow_mut() = receiver;
        }
        if self.hears.borrow().is_some() {
            self.state.borrow_mut().holding = true;
            devtools(&self.view, "Fetch.enable", HOLD, || {});
        }
    }

    /// The Web Inspector takes the holding of responses over, or is done with it.
    pub(super) fn lend(self: &Rc<Self>, lent: bool) {
        {
            let mut state = self.state.borrow_mut();
            if !lent && !state.lent {
                return;
            }
            state.lent = lent;
            // What it did took the place of ours.
            state.holding = false;
        }
        self.sync();
    }

    /// Sends the held response `held`, told by `json`, on its way: with our page in its place when
    /// it is a PDF for us.
    fn answer(self: &Rc<Self>, held: Held, json: &str) {
        let Some(response) = Paused::parse(json) else {
            return;
        };
        let document = {
            let mut state = self.state.borrow_mut();
            // A frame's, or one more stop on the way.
            if !response.is_main(state.going.as_deref()) || response.is_redirect() {
                return;
            }
            state.going = None;
            state.coming = None;
            if state.engine.take().is_some() || !(self.host.wanted)() {
                return;
            }
            response.document()
        };
        let Some(document) = document else {
            return;
        };
        let file = if document.url.get(..5).is_some_and(|scheme| scheme.eq_ignore_ascii_case("file:")) {
            let (Some(path), Some(token)) = (pdf::local_path(&document.url), new_token()) else {
                return;
            };
            Some((token, PathBuf::from(path)))
        } else {
            None
        };
        let address = file.as_ref().map_or_else(|| document.url.clone(), |(token, _)| format!("{ORIGIN}file/{token}"));
        let place = self.host.places.as_ref().and_then(|path| with_store(path, (self.host.wake)(), |store| store.places.get(&document.url).cloned()));
        let page = pdf::page(&address, &document.name, (self.host.look)(), place.as_ref());
        let mut headers = vec![
            json!({"name": "content-type", "value": "text/html; charset=utf-8"}),
            json!({"name": "content-security-policy", "value": pdf::POLICY}),
            // Kept by nothing: gone back to, it is asked for and answered again.
            json!({"name": "cache-control", "value": "no-store"}),
            json!({"name": "x-content-type-options", "value": "nosniff"}),
        ];
        for (name, value) in &document.kept {
            headers.extend(value.lines().map(|value| json!({"name": name, "value": value})));
        }
        let params = json!({"requestId": held.request, "responseCode": 200, "responseHeaders": headers, "body": base64(page.as_bytes())});
        self.state.borrow_mut().coming = Some(Shown { url: document.url, file });
        (self.host.stand_aside)();
        let viewer = Rc::downgrade(self);
        held.fulfill(&params.to_string(), move || {
            if let Some(viewer) = viewer.upgrade() {
                viewer.state.borrow_mut().coming = None;
            }
        });
    }

    fn hear(&self, message: Message) {
        match message {
            Message::Ready => {}
            Message::Dirty(on) => self.state.borrow_mut().dirty = on,
            Message::Place(place) => {
                let url = self.state.borrow().shown.as_ref().map(|shown| shown.url.clone());
                if let (Some(path), Some(url)) = (&self.host.places, url) {
                    with_store(path, (self.host.wake)(), |store| {
                        store.places.put(&url, place, super::now_secs());
                        store.changed = true;
                    });
                    sweep();
                }
            }
            Message::Engine => {
                let mut state = self.state.borrow_mut();
                // Once from each page: it is gone after this.
                let Some(shown) = state.shown.take() else {
                    return;
                };
                state.engine = Some(shown.url);
                drop(state);
                self.shows.set(false);
                // SAFETY: Loads this thread's page again.
                let _ = unsafe { self.view.Reload() };
            }
        }
    }

    /// Whether the page there is our viewer.
    pub(super) fn shows(&self) -> bool {
        self.shows.get()
    }

    /// Whether it is, or is about to be.
    pub(super) fn is_ours(&self) -> bool {
        let state = self.state.borrow();
        state.shown.is_some() || state.coming.is_some()
    }

    /// Whether the viewer has changes not saved.
    pub(super) fn is_dirty(&self) -> bool {
        self.shows() && self.state.borrow().dirty
    }

    /// Says `say` to the viewer, when the page there is it.
    pub(super) fn say(&self, say: Say) {
        if self.shows() {
            // SAFETY: A message to this thread's page.
            let _ = unsafe { self.view.PostWebMessageAsJson(&HSTRING::from(say.json())) };
        }
    }

    /// Answers a request for the viewer's own files, or a local PDF's.
    fn serve(&self, args: &ICoreWebView2WebResourceRequestedEventArgs) -> windows_core_wv::Result<()> {
        // SAFETY: Reads what the engine handed this callback.
        let request = unsafe { args.Request() }?;
        // SAFETY: As above.
        let url = read(|out| unsafe { request.Uri(out) });
        let Some(name) = url.strip_prefix(ORIGIN) else {
            return Ok(());
        };
        let name = name.split(['?', '#']).next().unwrap_or_default();
        // SAFETY: As above.
        let method = read(|out| unsafe { request.Method(out) });
        if method == "OPTIONS" {
            return respond(&self.environment, args, &Answer::plain(204, "Access-Control-Allow-Methods: GET, HEAD\r\nAccess-Control-Allow-Headers: Range"));
        }
        // No other page has any business knowing that there is a viewer.
        if !self.is_ours() {
            return respond(&self.environment, args, &Answer::plain(404, ""));
        }
        if let Some(wanted) = name.strip_prefix("file/") {
            let path = {
                let state = self.state.borrow();
                let files = [&state.coming, &state.shown].into_iter().flatten().filter_map(|shown| shown.file.as_ref());
                files.into_iter().find(|(token, _)| token == wanted).map(|(_, path)| path.clone())
            };
            let Some(path) = path else {
                return respond(&self.environment, args, &Answer::plain(404, ""));
            };
            // SAFETY: Reads this request's headers.
            let range = unsafe { request.Headers() }.map(|headers| read(|out| unsafe { headers.GetHeader(windows_core_wv::w!("Range"), out) })).unwrap_or_default();
            return self.read_later(args, path, range, method == "HEAD");
        }
        match name.strip_prefix("ui/").and_then(packed) {
            Some((body, kind)) => respond(&self.environment, args, &Answer { status: 200, headers: format!("Content-Type: {kind}"), body }),
            None => respond(&self.environment, args, &Answer::plain(404, "")),
        }
    }

    /// Has the file read by a thread of its own, the answer waiting for it.
    fn read_later(&self, args: &ICoreWebView2WebResourceRequestedEventArgs, path: PathBuf, range: String, head: bool) -> windows_core_wv::Result<()> {
        // SAFETY: Has the engine wait for the answer.
        let deferral = unsafe { args.GetDeferral() }?;
        let waiting = Waiting { environment: self.environment.clone(), args: args.clone(), deferral };
        let (number, sender) = READ.with_borrow_mut(|read| {
            read.last += 1;
            read.waiting.insert(read.last, waiting);
            (read.last, read.sender.clone())
        });
        let wake = (self.host.wake)();
        let spawned = std::thread::Builder::new().name("pdf-file".into()).spawn(move || {
            let _ = sender.send((number, file_answer(&path, &range, head)));
            wake.wake();
        });
        if spawned.is_err() {
            // Let go of, it is completed with no answer.
            drop(READ.with_borrow_mut(|read| read.waiting.remove(&number)));
        }
        Ok(())
    }
}

struct Answer {
    status: u16,
    headers: String,
    body: Vec<u8>,
}

impl Answer {
    fn plain(status: u16, headers: &str) -> Self {
        Self { status, headers: headers.into(), body: Vec::new() }
    }
}

fn respond(environment: &ICoreWebView2Environment, args: &ICoreWebView2WebResourceRequestedEventArgs, answer: &Answer) -> windows_core_wv::Result<()> {
    let body = (!answer.body.is_empty()).then(|| image::stream_of(&answer.body).and_then(|stream| image::to_wv(&stream))).flatten();
    let status = if body.is_none() && !answer.body.is_empty() { 500 } else { answer.status };
    // Without any words the engine takes the answer for none.
    let reason = if status < 300 { "OK" } else { "no" };
    let mut headers = "Access-Control-Allow-Origin: *\r\nCache-Control: no-store\r\nX-Content-Type-Options: nosniff".to_string();
    if !answer.headers.is_empty() {
        headers = format!("{headers}\r\n{}", answer.headers);
    }
    // SAFETY: An answer to a request of this thread's page.
    unsafe { args.SetResponse(&environment.CreateWebResourceResponse(body.as_ref(), i32::from(status), &HSTRING::from(reason), &HSTRING::from(headers))?) }
}

/// The viewer's file `name`, and what kind it is.
fn packed(name: &str) -> Option<(Vec<u8>, &'static str)> {
    let mut pack = zip::ZipArchive::new(Cursor::new(UI)).ok()?;
    let mut entry = pack.by_name(name).ok()?;
    let mut bytes = Vec::with_capacity(entry.size() as usize);
    entry.read_to_end(&mut bytes).ok()?;
    let kind = match name.rsplit('.').next().unwrap_or_default() {
        "mjs" | "js" => "text/javascript; charset=utf-8",
        "css" => "text/css; charset=utf-8",
        "json" => "application/json",
        "wasm" => "application/wasm",
        "svg" => "image/svg+xml",
        "png" => "image/png",
        "ttf" => "font/ttf",
        _ => "application/octet-stream",
    };
    Some((bytes, kind))
}

/// The answer to a request for the PDF at `path`, or for the `range` of it.
fn file_answer(path: &Path, range: &str, head: bool) -> Answer {
    let whole = |status| Answer::plain(status, "");
    let Ok(mut file) = std::fs::File::open(path) else {
        return whole(404);
    };
    let Some(total) = file.metadata().ok().filter(std::fs::Metadata::is_file).map(|about| about.len()) else {
        return whole(404);
    };
    let exposed = "Content-Type: application/pdf\r\nAccept-Ranges: bytes\r\nAccess-Control-Expose-Headers: Accept-Ranges, Content-Range, Content-Length";
    let Ok(part) = pdf::range(range, total) else {
        return Answer::plain(416, &format!("Content-Range: bytes */{total}"));
    };
    let (from, long) = part.unwrap_or((0, total));
    let mut headers = format!("{exposed}\r\nContent-Length: {long}");
    if part.is_some() {
        headers = format!("{headers}\r\nContent-Range: bytes {from}-{}/{total}", from + long - 1);
    }
    let status = if part.is_some() { 206 } else { 200 };
    if head {
        return Answer::plain(status, &headers);
    }
    let mut body = Vec::new();
    if long > MOST || body.try_reserve_exact(long as usize).is_err() {
        return whole(413);
    }
    if file.seek(SeekFrom::Start(from)).is_err() || file.take(long).read_to_end(&mut body).is_err() || body.len() as u64 != long {
        return whole(500);
    }
    Answer { status, headers, body }
}

/// A request the engine waits on; let go of, it is completed.
struct Waiting {
    environment: ICoreWebView2Environment,
    args: ICoreWebView2WebResourceRequestedEventArgs,
    deferral: ICoreWebView2Deferral,
}

impl Drop for Waiting {
    fn drop(&mut self) {
        // SAFETY: A request of a page of this thread's, waited on.
        let _ = unsafe { self.deferral.Complete() };
    }
}

/// The files being read for the drawing thread's pages.
struct Reading {
    waiting: HashMap<u64, Waiting>,
    last: u64,
    sender: Sender<(u64, Answer)>,
    ready: Receiver<(u64, Answer)>,
}

/// The places of a profile.
struct Store {
    places: Places,
    /// What the disk had, while it is being read.
    reading: Option<Receiver<Places>>,
    /// What was cleared before the disk was read.
    cleared: Vec<Option<i64>>,
    changed: bool,
}

thread_local! {
    static READ: RefCell<Reading> = RefCell::new({
        let (sender, ready) = channel();
        Reading { waiting: HashMap::new(), last: 0, sender, ready }
    });
    static STORES: RefCell<HashMap<PathBuf, Store>> = RefCell::default();
}

/// Does `what` with the places kept at `path`, read by a thread of its own the first time.
fn with_store<T>(path: &Path, wake: AppWakeHandle, what: impl FnOnce(&mut Store) -> T) -> T {
    STORES.with_borrow_mut(|stores| {
        let store = stores.entry(path.to_path_buf()).or_insert_with(|| {
            let (sender, reading) = channel();
            let path = path.to_path_buf();
            // With no thread the sender goes, and there is nothing to wait for.
            let _ = std::thread::Builder::new().name("pdf-places".into()).spawn(move || {
                let _ = sender.send(Places::from_json(&std::fs::read_to_string(path).unwrap_or_default()));
                wake.wake();
            });
            Store { places: Places::default(), reading: Some(reading), cleared: Vec::new(), changed: false }
        });
        what(store)
    })
}

/// Forgets the places at `path` left since `since`, or all: the history of then is cleared.
pub(super) fn forget(path: &Path, since: Option<i64>, wake: AppWakeHandle) {
    with_store(path, wake, |store| {
        store.places.forget(since);
        store.cleared.push(since);
        store.changed = true;
    });
    sweep();
}

/// Writes the files handed over, one after another, so that the last is what stays.
fn write(path: PathBuf, json: String) {
    static WRITER: OnceLock<Sender<(PathBuf, String)>> = OnceLock::new();
    let writer = WRITER.get_or_init(|| {
        let (sender, files) = channel::<(PathBuf, String)>();
        let _ = std::thread::Builder::new().name("pdf-write".into()).spawn(move || {
            for (path, json) in files {
                super::write_atomically(&path, &json);
            }
        });
        sender
    });
    let _ = writer.send((path, json));
}

/// Answers the requests whose files are read, and takes in the places that are: called as a window
/// hears of anything.
pub(super) fn sweep() {
    // Answered with nothing of ours borrowed: the engine is called.
    let ready: Vec<_> = READ.with_borrow_mut(|read| {
        std::iter::from_fn(|| read.ready.try_recv().ok()).filter_map(|(number, answer)| Some((read.waiting.remove(&number)?, answer))).collect()
    });
    for (waiting, answer) in ready {
        let _ = respond(&waiting.environment, &waiting.args, &answer);
    }
    STORES.with_borrow_mut(|stores| {
        for (path, store) in stores {
            if let Some(reading) = &store.reading {
                match reading.try_recv() {
                    Ok(mut older) => {
                        for since in store.cleared.drain(..) {
                            older.forget(since);
                        }
                        store.places.take_older(older);
                        store.reading = None;
                    }
                    Err(std::sync::mpsc::TryRecvError::Empty) => continue,
                    Err(std::sync::mpsc::TryRecvError::Disconnected) => store.reading = None,
                }
            }
            if std::mem::take(&mut store.changed) {
                write(path.clone(), store.places.to_json());
            }
        }
    });
}

/// What a local file is asked for by: nothing a page could make up.
fn new_token() -> Option<String> {
    use windows::Win32::Security::Cryptography::{BCRYPT_USE_SYSTEM_PREFERRED_RNG, BCryptGenRandom};
    let mut bytes = [0u8; 16];
    // SAFETY: Fills this buffer.
    unsafe { BCryptGenRandom(None, &mut bytes, BCRYPT_USE_SYSTEM_PREFERRED_RNG) }.is_ok().then(|| shell_core::sonari::update::to_hex(&bytes))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_viewer_is_packed_with_what_its_page_asks_for() {
        for name in ["viewer.css", "viewer.mjs"] {
            assert!(packed(name).is_some(), "{name}");
        }
    }

    #[test]
    fn a_file_is_given_whole_or_in_part() {
        let path = std::env::temp_dir().join(format!("sonari-pdf-{}.pdf", std::process::id()));
        std::fs::write(&path, b"0123456789").unwrap();
        let all = file_answer(&path, "", false);
        assert_eq!((all.status, all.body.as_slice()), (200, &b"0123456789"[..]));
        let part = file_answer(&path, "bytes=2-4", false);
        assert_eq!((part.status, part.body.as_slice()), (206, &b"234"[..]));
        assert!(part.headers.contains("Content-Range: bytes 2-4/10"));
        assert_eq!(file_answer(&path, "bytes=20-", false).status, 416);
        assert!(file_answer(&path, "", true).body.is_empty());
        let _ = std::fs::remove_file(&path);
        assert_eq!(file_answer(&path, "", false).status, 404);
        assert_eq!(file_answer(&std::env::temp_dir(), "", false).status, 404);
    }
}
