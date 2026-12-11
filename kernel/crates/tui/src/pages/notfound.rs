//! What is shown where there is nothing to show: an address the TUI does not know, a thing the kernel does not
//! have, or a read that failed. `hud/src/pages/NotFound.tsx`.

use super::{bold, Ask, Cx, Effect, Item, Page, Press, Screen};
use crate::place::{Crumb, Place, RouteName};

/// Why nothing is shown.
#[derive(Clone, Debug, Default)]
pub struct NotFound {
    /// The kernel's own words, when a read was refused.
    pub said: Option<String>,
    /// False when the read failed for another reason than that nothing is there.
    pub missing: Option<bool>,
}

pub fn page(_place: &Place) -> Box<dyn Page> {
    Box::new(NotFound::default())
}

/// The read of this page: the frame of the Product named in the address when there is one, else the glance's.
/// (Where the Product is not found either, the frame falls back to the glance's by itself.)
pub fn frame_read(place: &Place) -> Vec<Ask> {
    vec![Ask::of("place").at(place)]
}

/// The screen: the kernel's words, then `1 Read it again` and `2 Back to <the level above>`.
pub fn screen(cx: &Cx, said: Option<&str>, failed: bool) -> Screen {
    let known = cx.place.name != RouteName::NotFound;
    let mut screen = Screen::menu(if failed { "Not read" } else { "Not found" }, Vec::new()).say_bits(vec![bold(if failed {
        "This could not be read."
    } else if known {
        "Nothing is here."
    } else {
        "Nothing is at this address."
    })]);
    if let Some(said) = said {
        screen = screen.say(said);
    }
    screen = screen.say(cx.place.address.clone());
    let mut items = vec![Item::new(crate::words::frame::READ_IT_AGAIN).act("again")];
    // The nearest stop that is not this page itself; the menu he came by is one Esc away too.
    items.push(match Crumb::path(cx.frame).iter().rev().find(|crumb| crumb.href != cx.place.path()) {
        Some(up) => Item::new(format!("Back to {}", up.name)).press(Press::go("", up.href.clone())),
        None => Item::new("Back").press(Press::back("")),
    });
    if let super::Body::Menu(had) = &mut screen.body {
        *had = items;
    }
    screen.tab(super::Tab::No)
}

impl Page for NotFound {
    fn read(&self, place: &Place) -> Vec<Ask> {
        frame_read(place)
    }

    fn screen(&self, cx: &Cx, sub: &str) -> Option<Screen> {
        sub.is_empty().then(|| screen(cx, self.said.as_deref(), self.missing == Some(false)))
    }

    fn press(&mut self, act: &str, _cx: &Cx) -> Vec<Effect> {
        if act == "again" { vec![Effect::Again] } else { Vec::new() }
    }
}
