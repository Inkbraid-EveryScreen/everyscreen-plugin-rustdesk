//! everyscreen-rustdesk: RustDesk support for EveryScreen.
//!
//! EveryScreen starts this program once per tab and talks to it over stdin and
//! stdout (see docs/plugin-protocol.md). Logs go to stderr.
//!
//! On Windows it is built for the GUI subsystem, so no console window
//! appears however it is started; the redirected standard handles work the
//! same.

#![cfg_attr(windows, windows_subsystem = "windows")]

fn main() {
    everyscreen_rustdesk::stdio::init_logging();
    let out = everyscreen_rustdesk::stdio::take_protocol_output();
    let host = everyscreen_rustdesk::host::Host::new(out);
    let code = everyscreen_rustdesk::run(host, std::io::stdin().lock());
    std::process::exit(code);
}
