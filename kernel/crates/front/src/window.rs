//! His window on DEV: a caller of its own kind. He opens it from the HUD
//! (`window open` makes a one-time code, carried in the DEV page's address);
//! the frame trades the code once for a session of the window's own, which
//! reads, says and marks for one Product and one line, and nothing more,
//! because the page around the frame was written by agents. It never
//! carries his cookie. Codes and sessions are long random values kept only
//! as hashes in `own/`.

use crate::devs;
use crate::path::{Caller, Front};
use crate::refusal::Refusal;
use provost_model::{kind, Line, LineDev, LineState, Ms};
use serde_json::{json, Value};

/// Everything the window's session may call, by name. `window open` is
/// there for the flip to another line's DEV: it answers an address on a
/// registered DEV of the same Product, and writes nothing.
pub const WINDOW_MAY: [&str; 11] = ["place", "needs", "changed", "conversation", "since", "say", "seen", "vetted", "window open", "window feedback", "window progress"];
/// The one command the window's session may name another line of its Product in.
pub const WINDOW_FLIPS: &str = "window open";
/// A one-time code is good once, for this long.
pub const WINDOW_CODE_GOOD_MS: Ms = 60_000;
/// A window's session lasts twelve hours, or until he signs out.
pub const WINDOW_LASTS_MS: Ms = 12 * 3_600_000;

/// The origin of a registered DEV address: its scheme, host and port. `None`
/// where the host holds anything but a name's or an address's own letters,
/// so that nothing else is ever written into a header.
pub fn origin_of(address: &str) -> Option<String> {
    let (scheme, rest) = address.split_once("://")?;
    let host = rest.split('/').next()?;
    let plain = !host.is_empty() && host.bytes().all(|byte| byte.is_ascii_alphanumeric() || b".-:[]".contains(&byte));
    (matches!(scheme, "http" | "https") && plain).then(|| format!("{scheme}://{}", host.to_ascii_lowercase()))
}

/// A path on DEV to open the window over: it begins with '/', is one line,
/// and carries no fragment (the code goes there).
fn path_on_dev(given: &str) -> Result<&str, Refusal> {
    let plain = given.starts_with('/') && !given.starts_with("//") && given.len() <= 500 && !given.chars().any(|letter| letter.is_whitespace() || letter.is_control() || ['#', '\\', '@'].contains(&letter));
    if !plain {
        return Err(Refusal::invalid("path", format!("\"{}\" is not a path on DEV: one begins with '/', such as /list", given.chars().take(80).collect::<String>())));
    }
    Ok(given)
}

impl Front {
    fn lines_of(&self, product: &str) -> Result<Vec<Line>, Refusal> {
        self.read(product, |store| Ok(store.record().copy().product_wide::<Line>(kind::LINE)?.into_iter().map(|stored| stored.value).collect()))
    }

    /// Where a line's DEV is registered, with its origin.
    fn dev_of_line(&self, product: &str, line: u32) -> Result<Option<(LineDev, String)>, Refusal> {
        let found = self.lines_of(product)?.into_iter().find(|known| known.n == line).ok_or_else(|| Refusal::not_found(format!("line {line} of the Product {product}")))?;
        Ok(found.dev.and_then(|dev| origin_of(&dev.address).map(|origin| (dev, origin))))
    }

    /// The origin of every registered DEV, of every open Product's live
    /// lines: the only pages that may hold the window's frame. A Product
    /// that cannot be read is said and left out.
    pub fn dev_origins(&self) -> Vec<String> {
        let mut origins = Vec::new();
        for product in self.product_ids() {
            match self.lines_of(&product) {
                Ok(lines) => origins.extend(lines.into_iter().filter(|line| line.state == LineState::Live).filter_map(|line| origin_of(&line.dev?.address))),
                Err(refusal) => self.say(&product, format!("its lines could not be read for the window's frame: {refusal}")),
            }
        }
        origins.sort();
        origins.dedup();
        origins
    }

    /// `window open`: a one-time code for a window over one line's DEV, in
    /// the address he then opens. The line is live and its DEV is up: the
    /// main line's own where it is registered, a variation's once the
    /// kernel has seen it up and until he takes it off. No fact is written;
    /// a variation's DEV is asked which commit it serves at the clock's next look.
    pub(crate) fn window_open(&self, product: &str, line: u32, path: Option<&str>, now_ms: Ms) -> Result<Value, Refusal> {
        let path = path_on_dev(path.unwrap_or("/"))?;
        let found = self.lines_of(product)?.into_iter().find(|known| known.n == line).ok_or_else(|| Refusal::not_found(format!("line {line} of the Product {product}")))?;
        let not_on_dev = |why: &str| Refusal::invalid_because("line", "not_on_dev", why);
        if found.state != LineState::Live {
            return Err(not_on_dev("this line is set aside: nothing of it is on DEV to look at"));
        }
        if !devs::can_open(&found) {
            return Err(not_on_dev(match devs::his(&found) {
                true => "this variation is not on DEV: it is there once you put it there and Provost has seen it up",
                false => "no DEV address is registered for this line: it is set on Configure, or named once by the agent that deploys",
            }));
        }
        if devs::his(&found) && self.dev_silent(product, line) {
            return Err(not_on_dev("this variation's DEV did not answer when Provost last asked it: there is nothing to open until it answers again"));
        }
        let Some((dev, origin)) = found.dev.clone().and_then(|dev| origin_of(&dev.address).map(|origin| (dev, origin))) else {
            return Err(not_on_dev("this line's DEV address is not one a window can be opened over"));
        };
        let code = self.own().make_window_code(product, line, &origin, now_ms)?;
        if devs::his(&found) {
            self.dev_opened(product, line);
        }
        Ok(json!({ "address": format!("{}{path}#provost={code}", dev.address.trim_end_matches('/')), "expires_ms": now_ms + WINDOW_CODE_GOOD_MS }))
    }

    /// The frame trades its code for a session: once, within the code's
    /// minute, and only while that line's DEV is still where it was.
    pub fn window_session(&self, code: &str) -> Result<Value, Refusal> {
        let refused = || Refusal::not_allowed("this code opens no window: a code is good once, for a minute; open the window again from the HUD");
        let now_ms = self.now_ms();
        let traded = self.own().trade_window_code(code, now_ms, WINDOW_CODE_GOOD_MS, WINDOW_LASTS_MS)?;
        let (row, token) = traded.ok_or_else(refused)?;
        // Checked with the session made: a session over a DEV that has moved is no caller (`window_caller`).
        if !self.dev_of_line(&row.product, row.line).is_ok_and(|dev| dev.is_some_and(|(_, origin)| origin == row.dev_origin)) {
            return Err(refused());
        }
        Ok(json!({
            "token": token,
            "product": row.product,
            "line": row.line,
            "dev_origin": row.dev_origin,
            "hud": self.settings().origin,
            "expires_ms": row.expires_ms,
        }))
    }

    /// The window a session's secret names. It is a caller only while its
    /// session is live and its line's DEV is still at the origin the window
    /// was opened over; anything else is not signed in.
    pub fn window_caller(&self, token: &str) -> Result<Caller, Refusal> {
        let row = self.own().window_session(token, self.now_ms())?.ok_or_else(Refusal::not_signed_in)?;
        match self.dev_of_line(&row.product, row.line) {
            Ok(Some((_, origin))) if origin == row.dev_origin => Ok(Caller::Window { session: row.id, product: row.product, line: row.line }),
            Ok(_) => Err(Refusal::not_signed_in()),
            Err(refusal) if refusal.code == crate::refusal::Code::NotFound => Err(Refusal::not_signed_in()),
            Err(refusal) => Err(refusal),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_origin_is_a_scheme_a_host_and_a_port_and_nothing_else() {
        assert_eq!(origin_of("http://127.0.0.1:8792").as_deref(), Some("http://127.0.0.1:8792"));
        assert_eq!(origin_of("https://Dev.Lantern.example/app/one").as_deref(), Some("https://dev.lantern.example"));
        assert_eq!(origin_of("http://[::1]:9000/x").as_deref(), Some("http://[::1]:9000"));
        for bad in ["ftp://dev.example", "dev.example", "http://", "http://a;b.example", "http://a b", "http://a'b", "http://a,b"] {
            assert_eq!(origin_of(bad), None, "{bad}");
        }
    }

    #[test]
    fn a_path_on_dev_begins_with_a_slash_and_carries_no_fragment() {
        for good in ["/", "/list", "/list?sort=date", "/a/b-c_d.html"] {
            assert_eq!(path_on_dev(good).ok(), Some(good));
        }
        for bad in ["", "list", "//evil.example", "/a#b", "/a b", "/a\nb", "/\\evil.example", "/x@y"] {
            assert!(path_on_dev(bad).is_err(), "{bad:?}");
        }
    }
}
