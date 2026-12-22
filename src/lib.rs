//! RustDesk support for EveryScreen: an EveryScreen protocol plugin (protocol v1)
//! that shows RustDesk peers behind a self-hosted ID/relay server.

pub mod address;
pub mod display;
pub mod host;
pub mod protocol;
pub mod rustdesk;
pub mod session;
pub mod sim;
pub mod sound;
pub mod stdio;
pub mod surface;
pub mod test_pattern;

use address::Address;
use host::Host;
use protocol::{read_frame, FromEveryScreen, State, ToEveryScreen, PROTOCOL_VERSION};
use std::io::Read;
use std::sync::Arc;

/// Reads the next message, skipping undecodable ones. `None` when the stream
/// ends or breaks.
fn next_message(input: &mut impl Read) -> Option<FromEveryScreen> {
    loop {
        match read_frame(input) {
            Ok(None) => return None,
            Ok(Some(body)) => match serde_json::from_slice::<FromEveryScreen>(&body) {
                Ok(msg) => return Some(msg),
                Err(e) => log::warn!("ignoring a message I can't read: {e}"),
            },
            Err(e) => {
                log::error!("can't read from EveryScreen: {e}");
                return None;
            }
        }
    }
}

/// Runs the plugin over `input` (EveryScreen's messages) until the tab ends.
/// Returns the exit code.
pub fn run(host: Arc<Host>, mut input: impl Read) -> i32 {
    // Start: hello, then connect.
    let connect = loop {
        match next_message(&mut input) {
            None => return 0,
            Some(FromEveryScreen::Hello { protocol, app }) => {
                log::info!(
                    "{app} offers protocol {protocol}; everyscreen-rustdesk {} speaks {PROTOCOL_VERSION}",
                    env!("CARGO_PKG_VERSION")
                );
                host.send(&ToEveryScreen::hello());
            }
            Some(c @ FromEveryScreen::Connect { .. }) => break c,
            Some(FromEveryScreen::Disconnect) => return 0,
            Some(other) => log::debug!("before connect, ignoring {other:?}"),
        }
    };
    let FromEveryScreen::Connect {
        address, password, ..
    } = connect
    else {
        unreachable!()
    };

    let mut session = match address::parse(&address) {
        Err(text) => host.finish(State::Failed, &text),
        Ok(Address::Test(opts)) => test_pattern::start(host.clone(), opts, &password),
        Ok(Address::Peer(peer)) => {
            log::info!(
                "peer {} via {} (RustDesk code from {})",
                peer.id,
                peer.server,
                rustdesk::RUSTDESK_COMMIT
            );
            rustdesk::start(host.clone(), peer, password)
        }
    };

    loop {
        match next_message(&mut input) {
            None | Some(FromEveryScreen::Disconnect) => {
                session.disconnect();
                return 0;
            }
            Some(m @ (FromEveryScreen::Surface { .. } | FromEveryScreen::FrameAck { .. })) => {
                host.display().handle(&m)
            }
            Some(
                FromEveryScreen::Hello { .. }
                | FromEveryScreen::Connect { .. }
                | FromEveryScreen::Unknown,
            ) => {}
            Some(m) => session.input(&m),
        }
    }
}
