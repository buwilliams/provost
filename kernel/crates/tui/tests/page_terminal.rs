//! A session of his own (the Product's coding agent): `/p/lantern/terminal/RUN-1`. `hud/src/pages/Terminal.tsx`.
//!
//! The kernel these tests start has no runner, so no run is ever there: what is proven here is the address, the
//! read and what is said of a session the kernel does not have. The session's menu is proven from a made-up
//! read in the page's own tests (`src/pages/terminal.rs`). The session itself (the one line above its screen,
//! its screen drawn at the window's size, his keys, the leave key, "End it", "Open it again", a run that is no
//! terminal, what is said when the kernel is away) is walked with the real binary and the stand-in agent, in
//! `crates/provost/tests/tui_session.rs`; the emulator, the key table and the sender have their own tests in
//! `src/session.rs`.

mod support;

use provost_tui::place::{Place, RouteName};

#[test]
fn a_session_that_is_not_there_is_said_with_the_way_back() {
    let world = support::lantern();
    support::at_both(&world, |walk| {
        walk.go("/p/lantern");
        walk.go("/p/lantern/terminal/RUN-1");
        walk.holds();
        assert_eq!(walk.app.address(), "/p/lantern/terminal/RUN-1");
        assert_eq!(Place::parse("/p/lantern/terminal/RUN-1").name, RouteName::Terminal);
        walk.sees("RUN-1").sees(" 1 Read it again").sees(" 2 Back to Lantern");
        // No session was opened, so the keys stay the menu's.
        assert_eq!(walk.app.mode_name(), "menu");
        walk.sees_no("Ctrl+] leaves");
        walk.keys("<");
        assert_eq!((walk.app.address(), walk.line_one().as_str()), ("/p/lantern", "Products > Lantern"));
    });
}
