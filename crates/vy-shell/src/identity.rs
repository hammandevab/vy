//! The user's identity in this client (SPEC appendix G): the wallet,
//! which is `vy_id::wallet` and is started by the shell in the process
//! that has the window (SPEC-G.2.5), and how it reaches an ID service
//! from here.

use vy_id::client::Transport;
pub use vy_id::wallet::{system_clock, Clock, Connect, Done, Unsigned, Wallet, Who};
use vy_proto::{NetClass, Options, Requester};

/// The most bytes of an answer from an ID service.
const ANSWER_MAX: u64 = 4096;

/// An ID service over HTTPS, or over HTTP when it is this machine
/// (SPEC-7.1.3).
pub struct Http {
    requester: Requester,
    base: String,
    class: NetClass,
}

impl Http {
    /// The service at `host` (`name` or `name:port`).
    pub fn to(host: &str) -> Http {
        let name = host.rsplit_once(':').map_or(host, |(name, port)| {
            if port.bytes().all(|b| b.is_ascii_digit()) {
                name
            } else {
                host
            }
        });
        let local = matches!(name, "localhost" | "127.0.0.1" | "[::1]");
        Http {
            // Nothing is cached: the directory is never made.
            requester: Requester::new(&Options::new(std::env::temp_dir().join("vy-id-http"))),
            base: format!("{}://{host}", if local { "http" } else { "https" }),
            class: if local {
                NetClass::Loopback
            } else {
                NetClass::Public
            },
        }
    }

    fn ask(&self, method: &str, path: &str, body: &[u8]) -> Result<(u16, Vec<u8>), String> {
        self.requester
            .request(
                method,
                &format!("{}{path}", self.base),
                body,
                self.class,
                ANSWER_MAX,
            )
            .map_err(|e| e.to_string())
    }
}

impl Transport for Http {
    fn post(&mut self, verb: &str, body: &[u8]) -> Result<(u16, Vec<u8>), String> {
        self.ask("POST", &format!("{}{verb}", vy_id::PREFIX), body)
    }

    fn key_file(&mut self) -> Result<String, String> {
        match self.ask("GET", vy_id::WELL_KNOWN, b"")? {
            (200, body) => String::from_utf8(body).map_err(|e| e.to_string()),
            (status, _) => Err(format!("{} answered {status}", vy_id::WELL_KNOWN)),
        }
    }
}

/// The code a page is told when the wallet has no assertion for it
/// (SPEC-G.2.3).
pub fn code(why: Unsigned) -> i32 {
    match why {
        Unsigned::Denied => vy_abi::err::E_DENIED,
        Unsigned::Net => vy_abi::err::E_NET,
    }
}
