//! Which tabs in the back rest, and which are at work there: in a call, recording, sharing the screen,
//! sending a file, reading an answer that is still written.
//!
//! The page of a tab that rested long enough is paused, and Memory Saver takes it. The engine tells
//! only of a page's sound, and a call can be silent for a while, or its microphone off. So a page is
//! asked before that, through DevTools, for its connections, for what it captures and for what it
//! sends or reads. Nothing is put in the page: a site that looks for functions that were changed (a
//! sign-in, a check for robots) finds none.

use std::cell::RefCell;
use std::collections::HashMap;
use std::rc::Rc;
use std::time::{Duration, Instant};

use webview2_com::Microsoft::Web::WebView2::Win32::{ICoreWebView2, ICoreWebView2DevToolsProtocolEventReceiver};

use super::web::{ask_frame_devtools, on_devtools};

/// A page that has not answered by now does not answer: nothing goes on in it.
const PATIENCE: Duration = Duration::from_secs(45);
/// What DevTools keeps the answers under until they are let go.
const GROUP: &str = "sonari-work";
/// What a page at work has, and what says that it goes on: a call, also one that connects again; what
/// is captured; something sent that is not answered; a file the user gave it, which may be going up;
/// an answer that is read as it is written.
const SIGNS: [(&str, &str); 6] = [
    ("RTCPeerConnection", "!['new', 'closed', 'failed'].includes(it.connectionState)"),
    ("MediaStreamTrack", "it.readyState === 'live'"),
    // A page may keep the stream and let go of its tracks.
    ("MediaStream", "it.active"),
    ("XMLHttpRequest", "it.readyState > 0 && it.readyState < 4"),
    ("File", "it.size > 0"),
    ("ReadableStreamDefaultReader", "it.closed instanceof Promise"),
];

/// How many windows are looked into in a page, or in a frame of another site: its own, and those of
/// the frames in it.
const WINDOWS: usize = 24;

/// What is to be done with a tab in the back.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Next {
    Stay,
    /// Its page is to be asked whether it is at work.
    Ask,
    /// Its page stays, and does nothing until it is looked at.
    Pause,
    Sleep,
}

#[derive(Clone, Copy, Debug)]
struct Tab {
    since: Instant,
    asked: Option<Instant>,
    /// It said that nothing goes on.
    free: bool,
    /// It was paused, or could not be: not tried again in this rest.
    paused: bool,
}

impl Tab {
    const fn rests(since: Instant) -> Self {
        Self { since, asked: None, free: false, paused: false }
    }
}

/// Since when each tab rests.
#[derive(Debug, Default)]
pub(super) struct Rest {
    tabs: HashMap<u64, Tab>,
}

impl Rest {
    /// Tab `id` is looked at, heard or busy: its rest starts anew.
    pub(super) fn used(&mut self, id: u64, now: Instant) {
        self.tabs.insert(id, Tab::rests(now));
    }

    /// Tab `id` rests at `now`. It is paused after `pause`, and may keep its page for `most`; without
    /// them, never and for ever. Paused, it is not asked again: nothing began in it since.
    pub(super) fn next(&mut self, id: u64, now: Instant, pause: Option<Duration>, most: Option<Duration>) -> Next {
        let tab = self.tabs.entry(id).or_insert(Tab::rests(now));
        let rested = now.saturating_duration_since(tab.since);
        let done = if most.is_some_and(|most| rested >= most) {
            Next::Sleep
        } else if !tab.paused && pause.is_some_and(|pause| rested >= pause) {
            Next::Pause
        } else {
            return Next::Stay;
        };
        match tab.asked {
            None if !tab.free => {
                tab.asked = Some(now);
                Next::Ask
            }
            Some(asked) if !tab.free && now.saturating_duration_since(asked) < PATIENCE => Next::Stay,
            _ => {
                tab.free = true;
                tab.paused |= done == Next::Pause;
                done
            }
        }
    }

    /// The page of tab `id` answered. One that was used meanwhile is asked again when its time comes.
    pub(super) fn said(&mut self, id: u64, works: bool, now: Instant) {
        if works {
            self.used(id, now);
        } else if let Some(tab) = self.tabs.get_mut(&id).filter(|tab| tab.asked.is_some()) {
            tab.free = true;
        }
    }

    /// The page of tab `id` could not be paused and goes on: before it sleeps it is asked anew.
    pub(super) fn refused(&mut self, id: u64) {
        if let Some(tab) = self.tabs.get_mut(&id).filter(|tab| tab.paused) {
            (tab.asked, tab.free) = (None, false);
        }
    }

    pub(super) fn forget(&mut self, id: u64) {
        self.tabs.remove(&id);
    }
}

/// What tells which windows a page has, of its own and of its frames: each has functions of its own,
/// and DevTools finds only what was made in the one it is asked in.
#[derive(Default)]
pub(super) struct Ear {
    /// The frame of another site each is in, which has no name for the page itself, and its number.
    windows: Windows,
    receiver: RefCell<Option<ICoreWebView2DevToolsProtocolEventReceiver>>,
}

type Windows = Rc<RefCell<Vec<(String, i64)>>>;

impl Ear {
    /// Asks the page of `view`, and then its frames of other sites (`sessions`), whether something
    /// goes on there that ends with the page.
    pub(super) fn ask(&self, view: &ICoreWebView2, mut sessions: Vec<String>, done: impl FnOnce(bool) + 'static) {
        if self.receiver.borrow().is_none() {
            let windows = self.windows.clone();
            *self.receiver.borrow_mut() = on_devtools(view, "Runtime.executionContextCreated", move |json, session| {
                if let Some(number) = own_window(&json) {
                    windows.borrow_mut().push((session, number));
                }
            });
        }
        // The page itself, which has no name, is the first to be taken off the list: a frame that
        // answers nothing does not keep it from saying that it is at work.
        sessions.reverse();
        sessions.push(String::new());
        look_into(view.clone(), sessions, self.windows.clone(), Box::new(done));
    }
}

/// Looks into the windows of the last of `sessions`, and of the others while nothing is found.
fn look_into(view: ICoreWebView2, mut sessions: Vec<String>, windows: Windows, done: Box<dyn FnOnce(bool)>) {
    let Some(session) = sessions.pop() else {
        return done(false);
    };
    windows.borrow_mut().clear();
    let (next, named) = (view.clone(), session.clone());
    ask_frame_devtools(&view, &session, "Runtime.enable", "{}", move |_| {
        // They are named as it is turned on: it is not left on, which a page could tell.
        ask_frame_devtools(&next, &named, "Runtime.disable", "{}", |_| {});
        let own = windows.take().into_iter().filter(|(session, _)| *session == named).take(WINDOWS);
        let mut looks: Vec<Look> = own.flat_map(|(session, window)| (0..SIGNS.len()).map(move |sign| Look { session: session.clone(), window, sign })).collect();
        looks.reverse();
        let view = next.clone();
        ask_next(next, looks, Box::new(move |works| if works { done(true) } else { look_into(view, sessions, windows, done) }));
    });
}

/// One of the things to look for: a sign, in a window of the page.
#[derive(Clone, Debug)]
struct Look {
    session: String,
    window: i64,
    sign: usize,
}

fn ask_next(view: ICoreWebView2, mut left: Vec<Look>, done: Box<dyn FnOnce(bool)>) {
    let Some(Look { session, window, sign }) = left.pop() else {
        return done(false);
    };
    let (kind, goes_on) = SIGNS[sign];
    // A frame with nothing of its own in it (an ad's, as a rule) is passed over.
    let kind = format!("window !== top && location.href === 'about:blank' ? null : window.{kind}?.prototype");
    let look = serde_json::json!({"expression": kind, "contextId": window, "objectGroup": GROUP});
    let (next, asks, place) = (view.clone(), view.clone(), session.clone());
    ask_frame_devtools(&view, &session, "Runtime.evaluate", &look.to_string(), move |answer| {
        let Some(kind) = object(&answer, "result") else {
            return ask_next(next, left, done);
        };
        let find = serde_json::json!({"prototypeObjectId": kind, "objectGroup": GROUP});
        let (view, session) = (asks.clone(), place.clone());
        ask_frame_devtools(&asks, &place, "Runtime.queryObjects", &find.to_string(), move |answer| {
            let Some(all) = object(&answer, "objects") else {
                return ask_next(next, left, done);
            };
            // Among them are the prototypes of narrower kinds, which throw when they are asked.
            let any = format!("function(){{ return this.some(it => {{ try {{ return {goes_on} }} catch {{ return false }} }}) }}");
            let count = serde_json::json!({"objectId": all, "functionDeclaration": any, "returnByValue": true});
            let (release, place) = (view.clone(), session.clone());
            ask_frame_devtools(&view, &session, "Runtime.callFunctionOn", &count.to_string(), move |answer| {
                let group = serde_json::json!({"objectGroup": GROUP}).to_string();
                ask_frame_devtools(&release, &place, "Runtime.releaseObjectGroup", &group, |_| {});
                if is_true(&answer) { done(true) } else { ask_next(next, left, done) }
            });
        });
    });
}

/// The number of the window that `Runtime.executionContextCreated` tells of, when it is where the
/// page's own scripts run.
fn own_window(json: &str) -> Option<i64> {
    let told: serde_json::Value = serde_json::from_str(json).ok()?;
    let window = told.get("context")?;
    window["auxData"]["isDefault"].as_bool().filter(|own| *own)?;
    window["id"].as_i64()
}

/// DevTools' name for the object that `answer` has under `key`.
fn object(answer: &str, key: &str) -> Option<String> {
    let answer: serde_json::Value = serde_json::from_str(answer).ok()?;
    answer.get(key)?.get("objectId")?.as_str().map(str::to_string)
}

fn is_true(answer: &str) -> bool {
    serde_json::from_str::<serde_json::Value>(answer).is_ok_and(|answer| answer["result"]["value"] == true)
}

#[cfg(test)]
mod tests {
    use super::*;

    const MOST: Option<Duration> = Some(Duration::from_secs(20 * 60));

    fn minutes(n: u64) -> Duration {
        Duration::from_secs(n * 60)
    }

    #[test]
    fn a_tab_rests_from_when_it_was_left_not_from_when_it_was_opened() {
        let (mut rest, start) = (Rest::default(), Instant::now());
        // In front for an hour, seen each minute, as Sonari wakes.
        for n in 0..=60 {
            rest.used(1, start + minutes(n));
        }
        assert_eq!(rest.next(1, start + minutes(61), None, MOST), Next::Stay);
        assert_eq!(rest.next(1, start + minutes(79), None, MOST), Next::Stay);
        assert_eq!(rest.next(1, start + minutes(80), None, MOST), Next::Ask);
    }

    #[test]
    fn a_silent_call_is_asked_and_stays() {
        let (mut rest, start) = (Rest::default(), Instant::now());
        assert_eq!(rest.next(1, start, None, MOST), Next::Stay);
        for round in 1..=3 {
            let now = start + minutes(20 * round);
            assert_eq!(rest.next(1, now, None, MOST), Next::Ask, "round {round}");
            assert_eq!(rest.next(1, now, None, MOST), Next::Stay, "asked once");
            rest.said(1, true, now);
            assert_eq!(rest.next(1, now + minutes(19), None, MOST), Next::Stay);
        }
    }

    #[test]
    fn a_page_where_nothing_goes_on_sleeps_and_so_does_one_that_never_answers() {
        let (mut rest, start) = (Rest::default(), Instant::now());
        for id in [1, 2] {
            rest.next(id, start, None, MOST);
            assert_eq!(rest.next(id, start + minutes(20), None, MOST), Next::Ask);
        }
        rest.said(1, false, start + minutes(20));
        assert_eq!(rest.next(1, start + minutes(20), None, MOST), Next::Sleep);
        assert_eq!(rest.next(2, start + minutes(20) + PATIENCE / 2, None, MOST), Next::Stay);
        assert_eq!(rest.next(2, start + minutes(20) + PATIENCE, None, MOST), Next::Sleep);
    }

    #[test]
    fn a_tab_looked_at_while_it_was_asked_does_not_sleep() {
        let (mut rest, start) = (Rest::default(), Instant::now());
        rest.next(1, start, None, MOST);
        assert_eq!(rest.next(1, start + minutes(20), None, MOST), Next::Ask);
        rest.used(1, start + minutes(20));
        rest.said(1, false, start + minutes(20));
        assert_eq!(rest.next(1, start + minutes(21), None, MOST), Next::Stay);
        assert_eq!(rest.next(1, start + minutes(40), None, MOST), Next::Ask, "what it said then is not about now");
        // One that is no longer here says nothing.
        rest.forget(1);
        rest.said(1, false, start + minutes(41));
        assert_eq!(rest.next(1, start + minutes(41), None, MOST), Next::Stay);
    }

    #[test]
    fn with_memory_saver_off_nothing_sleeps_and_the_rest_is_still_counted() {
        let (mut rest, start) = (Rest::default(), Instant::now());
        assert_eq!(rest.next(1, start, None, None), Next::Stay);
        assert_eq!(rest.next(1, start + minutes(900), None, None), Next::Stay);
        assert_eq!(rest.next(1, start + minutes(900), None, MOST), Next::Ask);
    }

    #[test]
    fn a_page_is_paused_first_and_sleeps_later_without_being_asked_again() {
        let (mut rest, start) = (Rest::default(), Instant::now());
        let pause = Some(minutes(5));
        rest.used(1, start);
        assert_eq!(rest.next(1, start + minutes(4), pause, MOST), Next::Stay);
        assert_eq!(rest.next(1, start + minutes(5), pause, MOST), Next::Ask);
        rest.said(1, false, start + minutes(5));
        assert_eq!(rest.next(1, start + minutes(5), pause, MOST), Next::Pause);
        assert_eq!(rest.next(1, start + minutes(6), pause, MOST), Next::Stay, "paused once");
        assert_eq!(rest.next(1, start + minutes(900), pause, None), Next::Stay, "with Memory Saver off it stays");
        assert_eq!(rest.next(1, start + minutes(20), pause, MOST), Next::Sleep);
        // Looked at, it is paused again after its next rest.
        rest.used(1, start + minutes(30));
        assert_eq!(rest.next(1, start + minutes(35), pause, None), Next::Ask);
    }

    #[test]
    fn a_page_that_could_not_be_paused_is_asked_again_before_it_sleeps() {
        let (mut rest, start) = (Rest::default(), Instant::now());
        let pause = Some(minutes(5));
        rest.used(1, start);
        assert_eq!(rest.next(1, start + minutes(5), pause, MOST), Next::Ask);
        rest.said(1, false, start + minutes(5));
        assert_eq!(rest.next(1, start + minutes(5), pause, MOST), Next::Pause);
        rest.refused(1);
        assert_eq!(rest.next(1, start + minutes(6), pause, MOST), Next::Stay);
        assert_eq!(rest.next(1, start + minutes(20), pause, MOST), Next::Ask);
    }

    #[test]
    fn only_the_windows_the_page_runs_in_are_looked_into() {
        let told = |own: bool| format!(r#"{{"context":{{"id":7,"origin":"https://a.com","name":"","auxData":{{"isDefault":{own},"type":"default","frameId":"F"}}}}}}"#);
        assert_eq!(own_window(&told(true)), Some(7));
        assert_eq!(own_window(&told(false)), None, "an extension's");
        assert_eq!(own_window(r#"{"context":{"id":7}}"#), None);
        assert_eq!(own_window(""), None);
    }

    #[test]
    fn devtools_answers_are_read() {
        assert_eq!(object(r#"{"result":{"type":"object","objectId":"7.1.2"}}"#, "result").as_deref(), Some("7.1.2"));
        assert_eq!(object(r#"{"objects":{"type":"object","objectId":"7.1.3"}}"#, "objects").as_deref(), Some("7.1.3"));
        for none in ["", r#"{"result":{"type":"undefined"}}"#] {
            assert_eq!(object(none, "result"), None);
        }
        assert!(is_true(r#"{"result":{"type":"boolean","value":true}}"#));
        for no in ["", r#"{"result":{"type":"boolean","value":false}}"#, r#"{"result":{"type":"object","subtype":"error"},"exceptionDetails":{}}"#] {
            assert!(!is_true(no), "{no}");
        }
    }
}
