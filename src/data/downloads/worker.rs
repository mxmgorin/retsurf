//! One background thread per file (ureq is blocking): stream to `<path>.part`,
//! rename into place. Requests present as the browser (User-Agent, Referer) and
//! the save name is picked from the response (Content-Disposition, `download`
//! attribute, redirect target). A peer that stops sending fails the read itself
//! (see [`crate::platform::net::agent`]); a watchdog resolves a cancel the worker, blocked
//! in that read, cannot answer in time.

use super::naming::{create_unique, pick_filename, sent_a_page};
use super::DownloadRequest;
use crate::event::user::{UserEvent, UserEventSender};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

/// How often the watchdog checks the cancel flag.
const WATCH_INTERVAL: Duration = Duration::from_secs(1);

/// Cancel grace before the watchdog resolves the entry for a blocked worker.
const CANCEL_GRACE: Duration = Duration::from_secs(3);

/// Worker-to-main-thread progress; `result` is write-once via `done`.
pub(super) struct Shared {
    pub received: AtomicU64,
    pub total: AtomicU64,
    pub cancel: AtomicBool,
    /// The transfer is complete and only the hand-off remains, which no cancel
    /// can cut short.
    saved: AtomicBool,
    /// Destination path, set once the response headers picked the final name.
    pub path: Mutex<Option<String>>,
    /// A web page the site sent where the file was expected: its URL, set
    /// before the failed `result`.
    pub page: Mutex<Option<String>>,
    /// Claimed (exactly once) by whoever stores `result`.
    done: AtomicBool,
    pub result: Mutex<Option<Result<(), String>>>,
}

/// Everything one worker needs to fetch its file.
struct Job {
    url: String,
    referer: Option<String>,
    suggested_name: Option<String>,
    cookie: Option<String>,
    user_agent: String,
    dir: String,
    /// Hand the saved file on (see [`super::hand_off`]).
    publish: bool,
}

/// Spawn the worker and its watchdog; the destination path arrives through the
/// returned handle once known.
pub(super) fn spawn(
    request: &DownloadRequest,
    user_agent: &str,
    dir: &str,
    publish: bool,
    sender: &UserEventSender,
) -> Arc<Shared> {
    let shared = Arc::new(Shared {
        received: AtomicU64::new(0),
        total: AtomicU64::new(0),
        cancel: AtomicBool::new(false),
        saved: AtomicBool::new(false),
        path: Mutex::new(None),
        page: Mutex::new(None),
        done: AtomicBool::new(false),
        result: Mutex::new(None),
    });
    {
        let job = Job {
            url: request.url.clone(),
            referer: request.referer.clone(),
            suggested_name: request.suggested_name.clone(),
            cookie: request.cookie.clone(),
            user_agent: user_agent.to_string(),
            dir: dir.to_string(),
            publish,
        };
        let shared = shared.clone();
        let sender = sender.clone();
        std::thread::spawn(move || run(job, shared, sender));
    }
    {
        let shared = shared.clone();
        let sender = sender.clone();
        std::thread::spawn(move || watch(shared, sender));
    }
    shared
}

/// Worker-thread entry: fetch, then publish the result.
fn run(job: Job, shared: Arc<Shared>, sender: UserEventSender) {
    let result = fetch(&job, &shared, &sender);
    if let Err(e) = &result {
        log::warn!("download `{}` failed: {e}", job.url);
    }
    finish(&shared, result, &sender);
}

/// Publish `result` once (first of worker/watchdog wins) and wake the main loop.
fn finish(shared: &Shared, result: Result<(), String>, sender: &UserEventSender) {
    if shared.done.swap(true, Ordering::Relaxed) {
        return;
    }
    *shared.result.lock().expect("no panics under this lock") = Some(result);
    sender.send(UserEvent::DownloadUpdate);
}

/// Resolve what the worker can't: a cancel it does not acknowledge in time.
fn watch(shared: Arc<Shared>, sender: UserEventSender) {
    let mut cancelled_at: Option<Instant> = None;
    loop {
        std::thread::sleep(WATCH_INTERVAL);
        if shared.done.load(Ordering::Relaxed) || shared.saved.load(Ordering::Relaxed) {
            return;
        }
        if shared.cancel.load(Ordering::Relaxed)
            && cancelled_at.get_or_insert_with(Instant::now).elapsed() >= CANCEL_GRACE
        {
            finish(&shared, Err("cancelled".to_string()), &sender);
            return;
        }
    }
}

/// Fetch the URL, pick the save name from the response, and stream to
/// `<path>.part`; renamed into place on success, removed on failure.
fn fetch(job: &Job, shared: &Shared, sender: &UserEventSender) -> Result<(), String> {
    use ureq::ResponseExt;

    let mut request = crate::platform::net::agent()
        .get(&job.url)
        .header("User-Agent", &job.user_agent);
    if let Some(referer) = &job.referer {
        request = request.header("Referer", referer);
    }
    if let Some(cookie) = &job.cookie {
        request = request.header("Cookie", cookie);
    }
    let response = request.call().map_err(|e| e.to_string())?;
    if let Some(total) = crate::platform::net::content_length(response.headers()) {
        shared.total.store(total, Ordering::Relaxed);
    }

    let name = pick_filename(
        response.headers(),
        response.get_uri().path(),
        job.suggested_name.as_deref(),
        &job.url,
    );
    // A `download` attribute asks for the file whatever it is.
    if job.suggested_name.is_none() && sent_a_page(response.headers(), &name) {
        *shared.page.lock().expect("no panics under this lock") =
            Some(response.get_uri().to_string());
        return Err("the site sent a web page instead".to_string());
    }
    let (path, part, file) = create_unique(&job.dir, &name)?;
    log::info!("downloading `{}` -> `{path}`", job.url);
    *shared.path.lock().expect("no panics under this lock") = Some(path.clone());
    sender.send(UserEvent::DownloadUpdate);

    let reader = response.into_body().into_reader();
    let result = crate::platform::net::stream(reader, file, |_, received, due| {
        shared.received.store(received, Ordering::Relaxed);
        if due {
            sender.send(UserEvent::DownloadUpdate);
        }
        !shared.cancel.load(Ordering::Relaxed)
    })
    .and_then(|()| std::fs::rename(&part, &path).map_err(|e| format!("rename: {e}")));
    if let Err(e) = result {
        let _ = std::fs::remove_file(&part);
        return Err(e);
    }
    if job.publish {
        shared.saved.store(true, Ordering::Relaxed);
        *shared.path.lock().expect("no panics under this lock") = Some(super::hand_off(path));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::{BufRead, BufReader, Write};
    use std::net::TcpListener;

    /// Fresh download dir (with the trailing separator the workers expect).
    fn temp_dir(tag: &str) -> String {
        let dir = std::env::temp_dir().join(format!("retsurf-worker-{tag}-{}", std::process::id()));
        std::fs::create_dir_all(&dir).expect("temp dir");
        format!("{}/", dir.display())
    }

    /// Read one request's header block, returning its lines.
    fn read_request(stream: &mut std::net::TcpStream) -> Vec<String> {
        let mut lines = vec![];
        let mut reader = BufReader::new(stream);
        loop {
            let mut line = String::new();
            reader.read_line(&mut line).expect("request line");
            let line = line.trim_end().to_string();
            if line.is_empty() {
                return lines;
            }
            lines.push(line);
        }
    }

    fn wait_result(shared: &Shared) -> Result<(), String> {
        for _ in 0..1000 {
            if let Some(result) = shared.result.lock().unwrap().take() {
                return result;
            }
            std::thread::sleep(Duration::from_millis(10));
        }
        panic!("worker did not finish within 10s");
    }

    /// End to end: browser headers are sent, the redirect is followed, and the
    /// server's Content-Disposition names the saved file.
    #[test]
    fn fetch_follows_redirect_and_honors_disposition() {
        let listener = TcpListener::bind("127.0.0.1:0").expect("bind");
        let port = listener.local_addr().expect("addr").port();
        let server = std::thread::spawn(move || {
            let (mut first, _) = listener.accept().expect("accept");
            let request = read_request(&mut first);
            // Connection: close, or ureq reuses this socket for the redirect.
            first
                .write_all(
                    b"HTTP/1.1 302 Found\r\nLocation: /real/path\r\n\
                      Content-Length: 0\r\nConnection: close\r\n\r\n",
                )
                .expect("redirect");
            let (mut second, _) = listener.accept().expect("accept redirect");
            read_request(&mut second);
            second
                .write_all(
                    b"HTTP/1.1 200 OK\r\nContent-Length: 5\r\n\
                      Content-Disposition: attachment; filename=\"server.bin\"\r\n\r\nhello",
                )
                .expect("response");
            request
        });

        let dir = temp_dir("ok");
        let sender = UserEventSender::new();
        let request = DownloadRequest {
            url: format!("http://127.0.0.1:{port}/linked.zip"),
            referer: Some("https://example.test/page".to_string()),
            suggested_name: None,
            cookie: None,
        };
        let shared = spawn(&request, "retsurf-test-ua", &dir, false, &sender);

        assert_eq!(wait_result(&shared), Ok(()));
        let path = shared.path.lock().unwrap().take().expect("published path");
        assert_eq!(path, format!("{dir}server.bin"));
        assert_eq!(std::fs::read(&path).expect("saved file"), b"hello");
        assert!(!std::path::Path::new(&format!("{path}.part")).exists());
        let request = server.join().expect("server");
        let has = |h: &str| request.iter().any(|l| l.eq_ignore_ascii_case(h));
        assert!(has("user-agent: retsurf-test-ua"));
        assert!(has("referer: https://example.test/page"));
        std::fs::remove_dir_all(dir.trim_end_matches('/')).expect("cleanup");
    }

    /// Cancelling mid-body fails the entry and removes the partial file.
    #[test]
    fn cancel_mid_body_removes_the_partial() {
        let listener = TcpListener::bind("127.0.0.1:0").expect("bind");
        let port = listener.local_addr().expect("addr").port();
        let (hold_tx, hold_rx) = std::sync::mpsc::channel::<()>();
        std::thread::spawn(move || {
            let (mut stream, _) = listener.accept().expect("accept");
            read_request(&mut stream);
            stream
                .write_all(b"HTTP/1.1 200 OK\r\nContent-Length: 100\r\n\r\nfirst")
                .expect("partial body");
            stream.flush().expect("flush");
            // Hold the connection until the test has set cancel, then send the
            // rest so the worker's read returns and it sees the flag.
            hold_rx.recv().expect("cancel signal");
            let _ = stream.write_all(&[b'x'; 95]);
        });

        let dir = temp_dir("cancel");
        let sender = UserEventSender::new();
        let request = DownloadRequest {
            url: format!("http://127.0.0.1:{port}/big.iso"),
            referer: None,
            suggested_name: None,
            cookie: None,
        };
        let shared = spawn(&request, "retsurf-test-ua", &dir, false, &sender);

        for _ in 0..1000 {
            if shared.received.load(Ordering::Relaxed) > 0 {
                break;
            }
            std::thread::sleep(Duration::from_millis(10));
        }
        shared.cancel.store(true, Ordering::Relaxed);
        hold_tx.send(()).expect("unblock server");

        assert_eq!(wait_result(&shared), Err("cancelled".to_string()));
        let path = shared.path.lock().unwrap().take().expect("published path");
        assert!(!std::path::Path::new(&path).exists());
        assert!(!std::path::Path::new(&format!("{path}.part")).exists());
        std::fs::remove_dir_all(dir.trim_end_matches('/')).expect("cleanup");
    }
}
