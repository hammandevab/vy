//! The service over HTTP, for the site alone, on the private network:
//!
//! | Path | |
//! | --- | --- |
//! | `GET /hello` | 200 when the process is up (the deploy's health check) |
//! | `GET /health` | whether it builds, the SDK, and each layer of the sandbox |
//! | `POST /build` | a [`Request`] in, a [`crate::wire::Built`] out; 503 while another build runs |
//!
//! One build at a time; more at once is more replicas, not more threads.
//! Nothing of a body is logged.

use crate::builder::Builder;
use crate::wire::{Request, MAX_REQUEST_BYTES};
use serde_json::json;
use std::io::Read;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::Arc;
use std::thread::JoinHandle;
use std::time::Duration;

/// The most requests answered at once (each a thread; a build holds one).
pub const REQUESTS_AT_ONCE: usize = 8;
/// How long a request's body may wait for its next bytes.
pub const BODY_TIMEOUT: Duration = Duration::from_secs(30);

/// The service, running.
pub struct Handle {
    server: Arc<tiny_http::Server>,
    port: u16,
    accept: Option<JoinHandle<()>>,
}

impl Handle {
    /// The port it took.
    pub fn port(&self) -> u16 {
        self.port
    }

    /// Stop taking requests.
    pub fn stop(mut self) {
        self.shutdown();
    }

    fn shutdown(&mut self) {
        self.server.unblock();
        if let Some(t) = self.accept.take() {
            let _ = t.join();
        }
    }
}

impl Drop for Handle {
    fn drop(&mut self) {
        self.shutdown();
    }
}

struct State {
    builder: Result<Builder, String>,
    in_flight: AtomicUsize,
    log: bool,
}

/// Serve on `bind`:`port` (0 for any free one). `builder` is the builder,
/// or why there is none: the service then answers that it does not build.
pub fn start(
    bind: &str,
    port: u16,
    builder: Result<Builder, String>,
    log: bool,
) -> Result<Handle, String> {
    let addr = if bind.contains(':') && !bind.starts_with('[') {
        format!("[{bind}]:{port}")
    } else {
        format!("{bind}:{port}")
    };
    let server = Arc::new(tiny_http::Server::http(&addr).map_err(|e| format!("{addr}: {e}"))?);
    let port = server
        .server_addr()
        .to_ip()
        .map(|a| a.port())
        .unwrap_or(port);
    let state = Arc::new(State {
        builder,
        in_flight: AtomicUsize::new(0),
        log,
    });
    let accept = {
        let server = Arc::clone(&server);
        std::thread::spawn(move || {
            while let Ok(request) = server.recv() {
                if state.in_flight.fetch_add(1, Ordering::SeqCst) >= REQUESTS_AT_ONCE {
                    state.in_flight.fetch_sub(1, Ordering::SeqCst);
                    respond(request, 503, json!({"error": "too many requests at once"}));
                    continue;
                }
                let state = Arc::clone(&state);
                std::thread::spawn(move || {
                    answer(&state, request);
                    state.in_flight.fetch_sub(1, Ordering::SeqCst);
                });
            }
        })
    };
    Ok(Handle {
        server,
        port,
        accept: Some(accept),
    })
}

fn respond(request: tiny_http::Request, status: u16, body: serde_json::Value) {
    respond_bytes(
        request,
        status,
        serde_json::to_vec(&body).unwrap_or_default(),
    );
}

fn respond_bytes(mut request: tiny_http::Request, status: u16, body: Vec<u8>) {
    request.end_connection();
    // Whole, with its length: never in chunks, which the site's client
    // does not take (`wire::http`).
    let mut response = tiny_http::Response::from_data(body)
        .with_status_code(status)
        .with_chunked_threshold(usize::MAX);
    if let Ok(h) = tiny_http::Header::from_bytes(&b"Content-Type"[..], &b"application/json"[..]) {
        response = response.with_header(h);
    }
    let _ = request.respond(response);
}

fn answer(state: &State, mut request: tiny_http::Request) {
    let method = request.method().as_str().to_string();
    let path = request.url().split('?').next().unwrap_or("").to_string();
    let say = |status: u16, what: &str| {
        if state.log {
            eprintln!("{method} {path} {status}{what}");
        }
    };
    match (method.as_str(), path.as_str()) {
        ("GET", "/hello") => {
            say(200, "");
            respond_bytes(request, 200, b"vy-bygg\n".to_vec());
        }
        ("GET", "/health") => {
            let body = match &state.builder {
                Ok(b) => json!({
                    "ready": true,
                    "sdk": crate::sdk_name(),
                    "layers": b.layers().describe(),
                }),
                Err(why) => json!({
                    "ready": false,
                    "sdk": crate::sdk_name(),
                    "why": why,
                }),
            };
            say(200, "");
            respond(request, 200, body);
        }
        ("POST", "/build") => {
            let builder = match &state.builder {
                Ok(b) => b,
                Err(why) => {
                    say(503, "");
                    respond(
                        request,
                        503,
                        json!({"error": format!("the service does not build: {why}")}),
                    );
                    return;
                }
            };
            let length = match request.body_length() {
                None => {
                    say(411, "");
                    respond(
                        request,
                        411,
                        json!({"error": "a request states its length"}),
                    );
                    return;
                }
                Some(n) if n > MAX_REQUEST_BYTES => {
                    say(413, "");
                    respond(
                        request,
                        413,
                        json!({"error": format!("a request is at most {} MiB", MAX_REQUEST_BYTES >> 20)}),
                    );
                    return;
                }
                Some(n) => n,
            };
            let _ = request.set_read_timeout(Some(BODY_TIMEOUT));
            let mut body = Vec::with_capacity(length.min(1 << 20));
            if request
                .as_reader()
                .take(length as u64)
                .read_to_end(&mut body)
                .is_err()
                || body.len() != length
            {
                say(400, "");
                respond(request, 400, json!({"error": "the body was cut short"}));
                return;
            }
            let parsed = match Request::from_json(&body) {
                Ok(r) => r,
                Err(why) => {
                    say(400, "");
                    respond(request, 400, json!({"error": why}));
                    return;
                }
            };
            drop(body);
            match builder.build(&parsed) {
                Ok(built) => {
                    say(
                        200,
                        &format!(
                            ": {} in {:.1} s, {} bytes of files",
                            if built.ok { "built" } else { "failed" },
                            built.seconds,
                            parsed.files.size()
                        ),
                    );
                    respond_bytes(request, 200, built.to_json());
                }
                Err(_busy) => {
                    say(503, ": busy");
                    respond(
                        request,
                        503,
                        json!({"error": "the service is building another page"}),
                    );
                }
            }
        }
        _ => {
            say(404, "");
            respond(request, 404, json!({"error": "not found"}));
        }
    }
}
