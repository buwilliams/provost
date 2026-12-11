//! Nothing at this address. `hud/src/pages/NotFound.tsx`.

mod support;

use provost_tui::place::{Place, RouteName};

#[test]
fn an_address_nothing_is_at_is_said_with_the_way_back() {
    let world = support::lantern();
    support::at_both(&world, |walk| {
        walk.go("/p/lantern/nothing");
        walk.holds();
        assert_eq!(Place::parse(walk.app.address()).name, RouteName::NotFound);
        assert_eq!(walk.line_one(), "Products > Not found");
        walk.sees("Nothing is at this address.").sees("/p/lantern/nothing").sees(" 1 Read it again").sees(" 2 Back to Lantern");
        // Its Product's status line stands over it.
        walk.sees("V +");
        walk.keys("1");
        walk.sees("Nothing is at this address.");
        walk.keys("2");
        assert_eq!(walk.app.address(), "/p/lantern");
    });
}

#[test]
fn an_address_outside_any_product_goes_back_to_products_and_a_product_the_kernel_has_not_is_said() {
    let world = support::lantern();
    let mut walk = world.phone();
    walk.go("/needs");
    walk.sees("Nothing is at this address.").sees("1 Product · 0 running").sees(" 2 Back to Products");
    walk.keys("2");
    assert_eq!((walk.app.address(), walk.way()), ("/", vec!["Products".to_owned()]));
    walk.go("/p/thimble");
    walk.holds().sees("/p/thimble").sees("Back to Products");
    // Esc goes back one level too.
    walk.keys("<");
    assert_eq!(walk.app.address(), "/");
}
