//! "See it on DEV": the product's own page with Provost's window over it. The HUD opens it in a new tab
//! (`hud/src/parts/changes.tsx`, openOnDev; `hud/src/frame/Rail.tsx`, seeOnDev). A terminal draws no web page,
//! so the TUI asks the kernel for the same one-time address (`window/open`) and shows it on a screen of its
//! own: as a link he can open, and as the plain text it is. The window's own acts stay in Chrome.
//!
//! A page opens it with [`crate::pages::Effect::Screen`] (the body of `window/open`).

use crate::client::Refusal;
use crate::json::J;
use crate::menu::{link, Item, Screen, Tab};
use crate::pages::Effect;
use crate::words::frame::{COPY_SENT, READING};
use serde_json::Value;

/// The tag the kernel's answer to `window/open` comes back with.
pub const TAG: &str = "screen:open";
/// The screen's name among the frame's own, and what its presses begin with.
pub const SUB: &str = "frame:dev";
pub const ACTS: &str = "dev:";

/// What a terminal says in place of the new tab.
pub const NOT_DRAWN: &str = "Your product's screen is not drawn in a terminal. Open it in Chrome:";
pub const COPY: &str = "Copy the address";
/// `hud/src/pages/Report.tsx`: what is said once the text was given to the clipboard.
pub const COPIED: &str = "Copied, as plain text.";
pub const IT_OPENS_ONCE: &str = "It opens once.";

/// The one-time address, asked for and shown.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Dev {
    /// The kernel is being asked: a second press does nothing until it answers.
    opening: bool,
    /// The registered DEV address with its one-time code, as the kernel gave it.
    address: Option<String>,
    /// The kernel's refusal, in its words.
    refusal: Option<String>,
    copied: bool,
}

/// The screen's name on line 1: the act's own, so that it is not taken for the DEV menu it may be opened from.
pub const NAME: &str = "See it on DEV";

impl Dev {
    /// Asks the kernel for the window's one-time address. One ask at a time.
    pub fn open(&mut self, body: Value) -> Vec<Effect> {
        if self.opening {
            return Vec::new();
        }
        *self = Dev { opening: true, ..Dev::default() };
        vec![Effect::Change { tag: TAG.to_owned(), name: "window/open".to_owned(), body }]
    }

    /// The kernel's answer, or why not.
    pub fn answered(&mut self, answer: Result<Value, Refusal>) {
        self.opening = false;
        match answer {
            Ok(opened) => match opened.text("address") {
                Some(address) if !address.is_empty() => self.address = Some(address.to_owned()),
                _ => self.refusal = Some("The kernel gave no address for the window.".to_owned()),
            },
            Err(refusal) => self.refusal = Some(refusal.message),
        }
    }

    /// He went elsewhere: the address was for where he stood.
    pub fn clear(&mut self) {
        *self = Dev::default();
    }

    /// The screen: the sentence, the address whole (a link, on as many lines as it takes), and the item that
    /// copies it; or that the kernel is being asked; or its refusal. `under_tmux`: `TMUX` is set, so the
    /// clipboard's sequence may not reach his terminal, and "Copied" is not said.
    pub fn screen(&self, under_tmux: bool) -> Screen {
        let mut screen = Screen::menu(NAME, Vec::new()).tab(Tab::No);
        if self.opening {
            screen = screen.say(READING);
        }
        screen.refusal = self.refusal.clone();
        if let Some(address) = &self.address {
            screen = screen.say(NOT_DRAWN).say_bits(vec![link(address.clone())]);
            if self.copied {
                screen = screen.say(if under_tmux { COPY_SENT } else { COPIED });
            }
            screen.body = crate::menu::Body::Menu(vec![Item::new(COPY).note(IT_OPENS_ONCE).act(format!("{ACTS}copy"))]);
        }
        screen
    }

    /// A press of the screen.
    pub fn press(&mut self, act: &str) -> Vec<Effect> {
        match (act.strip_prefix(ACTS), &self.address) {
            (Some("copy"), Some(address)) => {
                self.copied = true;
                vec![Effect::Copy(address.clone())]
            }
            _ => Vec::new(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;
    use crate::menu::plain;

    #[test]
    fn the_address_is_shown_whole_and_a_refusal_in_the_kernels_words() {
        let mut dev = Dev::default();
        let asked = dev.open(json!({ "product": "lantern" }));
        assert_eq!(asked, [Effect::Change { tag: TAG.to_owned(), name: "window/open".to_owned(), body: json!({ "product": "lantern" }) }]);
        // A second press while the kernel is asked does nothing.
        assert!(dev.open(json!({ "product": "lantern" })).is_empty());
        let address = "https://dev.lantern.test/#provost=abcdefghijklmnopqrstuvwxyz";
        dev.answered(Ok(json!({ "address": address, "expires_ms": 1 })));
        let screen = dev.screen(false);
        assert_eq!(plain(&screen.says[0]), NOT_DRAWN);
        assert_eq!(screen.says[1][0].link(), Some(address));
        assert_eq!(dev.press("dev:copy"), [Effect::Copy(address.to_owned())]);
        assert_eq!(plain(dev.screen(false).says.last().unwrap()), COPIED);
        assert_eq!(plain(dev.screen(true).says.last().unwrap()), COPY_SENT);

        let mut refused = Dev::default();
        refused.open(json!({ "product": "lantern" }));
        refused.answered(Err(Refusal { status: 409, code: "not_on_dev".to_owned(), message: "Lantern has no DEV address.".to_owned(), detail: Value::Null }));
        assert_eq!(refused.screen(false).refusal.as_deref(), Some("Lantern has no DEV address."));
    }
}
