//! Local relay between mpv and a live TS stream. mpv's timeshift buffer dies
//! with its connection, so mpv reads from here over one connection that stays
//! open while the real stream is redialled underneath it.

use std::io::{Read, Write};
use std::net::{TcpListener, TcpStream};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::Arc;
use std::time::Duration;

pub const RETRY_DELAY: Duration = Duration::from_secs(5);
const CONNECT_TIMEOUT: Duration = Duration::from_secs(10);
/// A stream silent for this long counts as disconnected.
const READ_TIMEOUT: Duration = Duration::from_secs(10);
const OK_RESPONSE: &[u8] = b"HTTP/1.0 200 OK\r\nContent-Type: video/mp2t\r\n\r\n";
const FAILED_RESPONSE: &[u8] = b"HTTP/1.0 502 Bad Gateway\r\n\r\n";

/// Whether `url` is a stream the relay can keep alive: playlists (m3u8) and
/// other protocols can't simply be picked up again mid-stream.
pub fn can_relay(url: &str) -> bool {
    let url = url.to_ascii_lowercase();
    let path = url.split(['?', '#']).next().unwrap_or(&url);
    (url.starts_with("http://") || url.starts_with("https://")) && path.ends_with(".ts")
}

#[derive(Default)]
struct State {
    stop: AtomicBool,
    /// The real stream is gone and being redialled.
    lost: AtomicBool,
    /// mpv's newest connection; older ones stop (it reconnects on `loadfile`).
    current: AtomicU64,
}

/// Stops when dropped.
pub struct Relay {
    port: u16,
    state: Arc<State>,
}

impl Relay {
    pub fn start(url: &str) -> std::io::Result<Self> {
        let listener = TcpListener::bind(("127.0.0.1", 0))?;
        listener.set_nonblocking(true)?;
        let port = listener.local_addr()?.port();
        let state = Arc::new(State::default());
        let (url, shared) = (url.to_string(), state.clone());
        std::thread::spawn(move || accept_loop(listener, url, shared));
        Ok(Self { port, state })
    }

    /// Where mpv should read the stream from.
    pub fn url(&self) -> String {
        format!("http://127.0.0.1:{}/live.ts", self.port)
    }

    pub fn stream_lost(&self) -> bool {
        self.state.lost.load(Ordering::Relaxed)
    }
}

impl Drop for Relay {
    fn drop(&mut self) {
        self.state.stop.store(true, Ordering::Relaxed);
    }
}

fn accept_loop(listener: TcpListener, url: String, state: Arc<State>) {
    let agent = ureq::AgentBuilder::new()
        .timeout_connect(CONNECT_TIMEOUT)
        .timeout_read(READ_TIMEOUT)
        .user_agent("libmpv")
        .build();
    let mut id = 0;
    while !state.stop.load(Ordering::Relaxed) {
        let Ok((conn, _)) = listener.accept() else {
            std::thread::sleep(Duration::from_millis(50));
            continue;
        };
        id += 1;
        state.current.store(id, Ordering::Relaxed);
        state.lost.store(false, Ordering::Relaxed);
        let (agent, url, state) = (agent.clone(), url.clone(), state.clone());
        std::thread::spawn(move || {
            let _ = serve(conn, &agent, &url, &state, id);
        });
    }
}

/// Feeds one mpv connection. Ends when mpv disconnects or the relay stops, or
/// right away if the stream can't be opened, so mpv reports that as usual.
fn serve(
    mut mpv: TcpStream,
    agent: &ureq::Agent,
    url: &str,
    state: &State,
    id: u64,
) -> std::io::Result<()> {
    mpv.set_nonblocking(false)?;
    read_request(&mut mpv)?;
    let Some(mut stream) = open(agent, url) else {
        return mpv.write_all(FAILED_RESPONSE);
    };
    mpv.write_all(OK_RESPONSE)?;
    let active = || !state.stop.load(Ordering::Relaxed) && state.current.load(Ordering::Relaxed) == id;
    let mut buf = vec![0; 64 * 1024];
    while active() {
        match stream.read(&mut buf) {
            Ok(n) if n > 0 => mpv.write_all(&buf[..n])?,
            _ => {
                state.lost.store(true, Ordering::Relaxed);
                let Some(new_stream) = redial(agent, url, &active) else { break };
                stream = new_stream;
                state.lost.store(false, Ordering::Relaxed);
            }
        }
    }
    Ok(())
}

/// Tries to reopen the stream every `RETRY_DELAY` for as long as `active`.
fn redial(agent: &ureq::Agent, url: &str, active: &impl Fn() -> bool) -> Option<Box<dyn Read>> {
    loop {
        let step = Duration::from_millis(100);
        for _ in 0..RETRY_DELAY.as_millis() / step.as_millis() {
            if !active() {
                return None;
            }
            std::thread::sleep(step);
        }
        if let Some(stream) = open(agent, url) {
            return Some(stream);
        }
    }
}

fn open(agent: &ureq::Agent, url: &str) -> Option<Box<dyn Read>> {
    Some(Box::new(agent.get(url).call().ok()?.into_reader()))
}

/// Reads past mpv's request headers; the relay only ever serves one stream.
fn read_request(mpv: &mut TcpStream) -> std::io::Result<()> {
    let mut head = Vec::new();
    let mut byte = [0];
    while !head.ends_with(b"\r\n\r\n") {
        if mpv.read(&mut byte)? == 0 {
            return Err(std::io::ErrorKind::UnexpectedEof.into());
        }
        head.push(byte[0]);
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::Instant;

    fn get(relay: &Relay) -> TcpStream {
        let mut conn = TcpStream::connect(("127.0.0.1", relay.port)).unwrap();
        conn.write_all(b"GET /live.ts HTTP/1.1\r\n\r\n").unwrap();
        conn.set_read_timeout(Some(Duration::from_secs(20))).unwrap();
        conn
    }

    fn read_until(conn: &mut TcpStream, wanted: &[u8]) -> Vec<u8> {
        let mut got = Vec::new();
        let mut buf = [0; 256];
        while !got.windows(wanted.len()).any(|w| w == wanted) {
            let n = conn.read(&mut buf).unwrap();
            assert!(n > 0, "connection closed, got {:?}", String::from_utf8_lossy(&got));
            got.extend_from_slice(&buf[..n]);
        }
        got
    }

    /// Answers one request with `body`, then either closes or holds the connection.
    fn upstream(listener: &TcpListener, body: &str, hold: bool) {
        let (mut conn, _) = listener.accept().unwrap();
        read_request(&mut conn).unwrap();
        conn.write_all(format!("HTTP/1.0 200 OK\r\n\r\n{body}").as_bytes()).unwrap();
        if hold {
            std::thread::sleep(Duration::from_secs(3));
        }
    }

    #[test]
    fn only_http_ts_streams_are_relayed() {
        assert!(can_relay("http://host:80/live/u/p/1.ts"));
        assert!(can_relay("https://host/a.TS?token=1"));
        assert!(!can_relay("http://host/live/u/p/1.m3u8"));
        assert!(!can_relay("rtmp://host/a.ts"));
    }

    #[test]
    fn keeps_mpv_connected_across_a_drop() {
        let listener = TcpListener::bind(("127.0.0.1", 0)).unwrap();
        let port = listener.local_addr().unwrap().port();
        let relay = Relay::start(&format!("http://127.0.0.1:{port}/1.ts")).unwrap();
        let server = std::thread::spawn(move || {
            upstream(&listener, "first", false);
            upstream(&listener, "second", true);
        });
        let mut conn = get(&relay);
        read_until(&mut conn, b"first");
        let dropped = Instant::now();
        std::thread::sleep(Duration::from_secs(2));
        assert!(relay.stream_lost());
        read_until(&mut conn, b"second");
        assert!(dropped.elapsed() >= RETRY_DELAY - Duration::from_millis(200));
        assert!(dropped.elapsed() < RETRY_DELAY + Duration::from_secs(2));
        assert!(!relay.stream_lost());
        server.join().unwrap();
    }

    #[test]
    fn reports_a_stream_that_never_opens() {
        let listener = TcpListener::bind(("127.0.0.1", 0)).unwrap();
        let port = listener.local_addr().unwrap().port();
        drop(listener);
        let relay = Relay::start(&format!("http://127.0.0.1:{port}/1.ts")).unwrap();
        let mut conn = get(&relay);
        read_until(&mut conn, b"502");
    }
}
