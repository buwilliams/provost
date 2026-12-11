//! The sign-in's sentences: `hud/public/signin.html` and `hud/public/public/sign.js:7-9`, unchanged. The two
//! sentences below them are the TUI's own, for what a browser shows by itself and a terminal does not.

pub const MARK: &str = "Provost";
pub const TITLE: &str = "Sign in";
pub const LABEL: &str = "Password";
pub const FINE: &str = "One person signs in here. Agents carry tokens instead.";

pub const WRONG: &str = "That password is not right.";
pub const LOCKED: &str = "Too many wrong tries. Sign-in is locked for fifteen minutes.";
pub const SETUP: &str = "No password is set yet. Run “provost setup” on the machine Provost runs on, and open the link it prints.";
pub const ORIGIN: &str = "That did not come from this page. Type it here and send it again.";

/// The sentence for the `e` of the address the kernel sends a failed sign-in to; none for one this TUI does not know.
pub fn sentence(e: &str) -> Option<&'static str> {
    match e {
        "wrong" => Some(WRONG),
        "locked" => Some(LOCKED),
        "setup" => Some(SETUP),
        "origin" => Some(ORIGIN),
        _ => None,
    }
}

/// Said by `answer` in `hud/src/api.ts` when no answer came at all.
pub const NOT_REACHED: &str = "The kernel could not be reached.";

/// The TUI's own: the kernel is away when it starts. The HUD has no like of it, since the kernel serves the HUD.
pub fn away(address: &str) -> String {
    format!("The kernel could not be reached at {address}. Start it with `provost serve`, or set PROVOST_URL.")
}

/// The TUI's own: a password is not sent in the clear to another machine.
pub fn not_safe(address: &str) -> String {
    format!("{address} is not this machine and is not https: a password is not sent to it in the clear. Set PROVOST_URL to its https address.")
}

/// The TUI's own: the window is smaller than the least the menus are drawn in (`menu::FLOOR_W` by
/// `menu::FLOOR_H`). While it shows, no key and no paste is taken but Ctrl+C.
pub fn too_small(width: u16, height: u16) -> String {
    format!("Make the window at least {width} by {height}.")
}
