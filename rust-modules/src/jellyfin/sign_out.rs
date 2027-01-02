// SPDX-License-Identifier: AGPL-3.0-or-later
//! The server's half of signing out: ask it to revoke the token this television is about to forget.
//!
//! Erasing a token here does not end it. The server keeps honouring it until somebody revokes the
//! device in its dashboard, so a copy of it would still open the library.
//!
//! Best effort, and never in the way. Signing out is local and immediate, and it has to work with
//! the server switched off, so each request runs on its own worker with the API deadlines
//! ([`crate::net::API`]) and its outcome only reaches the log.

use super::boot::{self, ServerEntry};
use super::client::JfClient;

/// *Sign out*: the active server's session. Call it before the entry leaves the list.
pub(crate) fn end_active_session() {
    if let Some(list) = boot::load_servers() {
        end(list.servers.into_iter().nth(list.active));
    }
}

/// *Delete all local data*: every configured server's session. Call it before the file is erased.
pub(crate) fn end_every_session() {
    if let Some(list) = boot::load_servers() {
        end(list.servers);
    }
}

/// How many workers were started: one per entry with a token, so an unreachable server does not
/// hold up the others.
fn end(entries: impl IntoIterator<Item = ServerEntry>) -> usize {
    entries
        .into_iter()
        .filter_map(|entry| {
            let origin = crate::origin::Origin::parse(&entry.url)?;
            let token = entry.token.filter(|t| !t.is_empty())?;
            let device_id = entry.device_id.unwrap_or_else(boot::device_id_persistent);
            Some(crate::task::spawn_small("jellyfin-sign-out", move || {
                let ended = JfClient::end_session(origin, device_id, &token);
                crate::log(if ended {
                    "jellyfin: session ended on the server"
                } else {
                    "jellyfin: session NOT ended on the server, its token may still be valid there"
                });
            }))
        })
        .filter(|started| *started)
        .count()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::jellyfin::MockServer;

    fn entry(port: u16, token: Option<&str>) -> ServerEntry {
        ServerEntry {
            url: format!("http://127.0.0.1:{port}"),
            user: "demo".into(),
            password: None,
            token: token.map(str::to_string),
            device_id: Some("dev-1".into()),
        }
    }

    /// No client is installed, which is the state sign-out leaves behind.
    #[test]
    fn every_configured_session_is_ended_with_its_own_token_after_the_client_is_gone() {
        let _guard = crate::testlock::serial();
        crate::jellyfin::uninstall();
        let (a, b) = (MockServer::start(vec![(200, "")]), MockServer::start(vec![(500, "")]));
        assert_eq!(end([entry(a.port, Some("tok-a")), entry(b.port, Some("tok-b"))]), 2);
        for (server, token) in [(a, "tok-a"), (b, "tok-b")] {
            let requests = server.finish();
            assert!(requests[0].starts_with("POST /Sessions/Logout "), "{}", requests[0]);
            assert!(requests[0].contains(token), "{}", requests[0]);
        }
    }

    #[test]
    fn an_entry_without_a_token_has_no_session_to_end() {
        assert_eq!(end([entry(1, None), entry(1, Some(""))]), 0);
    }
}
