//! A run: `/p/lantern/run/RUN-1`. `hud/src/pages/Run.tsx`.
//!
//! The kernel these tests start has no runner, so no run is ever there: what is proven here is the address, the
//! read and what is said of a run the kernel does not have. The run's menu and each of its screens are proven
//! from a made-up read in the page's own tests (`src/pages/run.rs`, `src/parts/detail.rs`), and a run in motion
//! is walked with the real binary and the stand-in agent, in `crates/provost/tests/tui_run.rs`.

mod support;

use provost_tui::place::{Place, RouteName};

#[test]
fn a_run_that_is_not_there_is_said_with_the_way_back() {
    let world = support::lantern();
    support::at_both(&world, |walk| {
        walk.go("/p/lantern");
        walk.go("/p/lantern/run/RUN-1");
        walk.holds();
        assert_eq!(walk.app.address(), "/p/lantern/run/RUN-1");
        assert_eq!(Place::parse("/p/lantern/run/RUN-1").name, RouteName::Run);
        // The kernel's words for it, under the Product's own status line, and the way back.
        walk.sees("RUN-1").sees("V +").sees(" 1 Read it again").sees(" 2 Back to Lantern");
        // Esc returns exactly one level.
        walk.keys("<");
        assert_eq!((walk.app.address(), walk.line_one().as_str()), ("/p/lantern", "Products > Lantern"));
    });
}
