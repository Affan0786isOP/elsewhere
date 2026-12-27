//! The door sync comes in by: a few lines of HTTP on this PC's own address, for the extension in the
//! other browsers alone. Every request has to have the token only its folder has, to come from an
//! extension or from no page at all, and to be meant for this address, so that no website gets in.

use std::io::{self, BufRead, BufReader, Read, Write};
use std::net::{Ipv4Addr, SocketAddr, TcpListener, TcpStream};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;

/// The favorites and history of anybody are smaller.
const MOST_BODY: usize = 32 << 20;
const MOST_HEAD: u64 = 16 << 10;
const WAITS: Duration = Duration::from_secs(10);

/// What is asked for: where, and what came with it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Request {
    pub to: String,
    pub body: String,
}

/// The answer as JSON, or what it is turned down with (an HTTP status).
pub type Reply = Result<String, u16>;

/// Open until it is dropped.
#[derive(Debug)]
pub struct Door {
    at: SocketAddr,
    shut: Arc<AtomicBool>,
}

impl Door {
    /// Opens on `port` (0: any) for who has `token`; `answer` runs on a thread of its own.
    pub fn open(port: u16, token: String, answer: impl Fn(Request) -> Reply + Send + 'static) -> io::Result<Self> {
        let listener = TcpListener::bind((Ipv4Addr::LOCALHOST, port))?;
        let at = listener.local_addr()?;
        let shut = Arc::new(AtomicBool::new(false));
        let door = Self { at, shut: Arc::clone(&shut) };
        std::thread::Builder::new().name("sync-door".into()).spawn(move || {
            for stream in listener.incoming() {
                if shut.load(Ordering::Acquire) {
                    break;
                }
                if let Ok(stream) = stream {
                    let _ = serve(&stream, at, &token, &answer);
                }
            }
        })?;
        Ok(door)
    }

    pub fn port(&self) -> u16 {
        self.at.port()
    }
}

impl Drop for Door {
    fn drop(&mut self) {
        self.shut.store(true, Ordering::Release);
        // It waits for somebody to come.
        let _ = TcpStream::connect_timeout(&self.at, Duration::from_millis(200));
    }
}

fn serve(stream: &TcpStream, at: SocketAddr, token: &str, answer: &impl Fn(Request) -> Reply) -> io::Result<()> {
    stream.set_read_timeout(Some(WAITS))?;
    stream.set_write_timeout(Some(WAITS))?;
    let reply = match read(stream, at, token)? {
        Ok(request) => answer(request),
        Err(status) => Err(status),
    };
    let (status, body) = match reply {
        Ok(body) => (200, body),
        Err(status) => (status, "{}".to_string()),
    };
    let mut stream = stream;
    write!(stream, "HTTP/1.1 {status} -\r\nContent-Type: application/json\r\nContent-Length: {}\r\nCache-Control: no-store\r\nConnection: close\r\n\r\n", body.len())?;
    stream.write_all(body.as_bytes())?;
    stream.flush()
}

/// The request, or the status it is turned down with.
fn read(stream: &TcpStream, at: SocketAddr, token: &str) -> io::Result<Result<Request, u16>> {
    let mut reader = BufReader::new(stream);
    let mut head = (&mut reader).take(MOST_HEAD);
    let mut first = String::new();
    head.read_line(&mut first)?;
    let mut words = first.split_whitespace();
    let (method, to) = (words.next().unwrap_or_default().to_string(), words.next().unwrap_or_default().to_string());
    let (mut length, mut knows, mut here, mut from_page) = (0usize, false, false, false);
    loop {
        let mut line = String::new();
        if head.read_line(&mut line)? == 0 {
            return Ok(Err(400));
        }
        let Some((name, value)) = line.trim_end().split_once(':') else { break };
        let value = value.trim();
        match name.to_ascii_lowercase().as_str() {
            "content-length" => length = value.parse().unwrap_or(usize::MAX),
            "x-elsewhere-token" => knows = same(value, token),
            "host" => here = value == at.to_string(),
            "origin" => from_page = !value.starts_with("chrome-extension://"),
            _ => {}
        }
    }
    if !knows || !here || from_page || token.is_empty() {
        return Ok(Err(403));
    }
    if method != "POST" {
        return Ok(Err(405));
    }
    if length > MOST_BODY {
        return Ok(Err(413));
    }
    let mut body = vec![0; length];
    reader.read_exact(&mut body)?;
    Ok(String::from_utf8(body).map(|body| Request { to, body }).map_err(|_| 400))
}

/// Whether the two are the same, taking as long wherever they differ.
fn same(a: &str, b: &str) -> bool {
    a.len() == b.len() && a.bytes().zip(b.bytes()).fold(0, |all, (a, b)| all | (a ^ b)) == 0
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ask(door: &Door, head: &str, body: &str) -> String {
        let mut stream = TcpStream::connect(door.at).unwrap();
        write!(stream, "{head}\r\nContent-Length: {}\r\n\r\n{body}", body.len()).unwrap();
        let mut said = String::new();
        let _ = stream.read_to_string(&mut said);
        said
    }

    #[test]
    fn only_the_extension_gets_in() {
        let door = Door::open(0, "secret".into(), |asked| Ok(format!("{}{}", asked.to, asked.body))).unwrap();
        let host = format!("Host: 127.0.0.1:{}", door.port());
        let good = format!("POST /sync HTTP/1.1\r\n{host}\r\nX-Elsewhere-Token: secret");
        let said = ask(&door, &format!("{good}\r\nOrigin: chrome-extension://abc"), "hi");
        assert!(said.starts_with("HTTP/1.1 200") && said.ends_with("/synchi"), "{said}");
        for bad in [
            format!("{good}\r\nOrigin: https://evil.example"),
            format!("POST /sync HTTP/1.1\r\n{host}\r\nX-Elsewhere-Token: secreT"),
            format!("POST /sync HTTP/1.1\r\n{host}"),
            "POST /sync HTTP/1.1\r\nHost: evil.example\r\nX-Elsewhere-Token: secret".to_string(),
        ] {
            assert!(ask(&door, &bad, "").starts_with("HTTP/1.1 403"), "{bad}");
        }
        let port = door.port();
        drop(door);
        std::thread::sleep(Duration::from_millis(100));
        assert!(Door::open(port, "x".into(), |_| Err(503)).is_ok(), "shut, its port is free");
    }
}
