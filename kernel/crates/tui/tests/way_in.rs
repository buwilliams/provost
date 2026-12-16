//! The way in and the way out: signing in with his password (`provost tui`), signing out; and the TUI started
//! by the program that found or started the daemon (`./provost`), which signs it in, tells it its role, and is
//! asked what runs when he leaves. `hud/public/signin.html`.

mod support;

use provost_tui::app::App;
use provost_tui::client::Client;
use provost_tui::colour::{Mode, Roles};
use provost_tui::host::{Ended, Hello, Host, Role, Running};
use provost_tui::walk::Walk;
use provost_tui::words;
use ratatui::crossterm::event::{KeyCode, KeyModifiers};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex};

#[test]
fn he_signs_in_with_his_password_and_a_wrong_one_is_said() {
    let world = support::lantern();
    for (width, height) in [Walk::PHONE, Walk::DESK] {
        let mut walk = Walk::sized(&world.origin, width, height, None, false);
        assert!(walk.app.at_sign_in());
        walk.holds().sees(words::sign::TITLE).sees(words::sign::LABEL);
        assert_eq!(walk.keys_line(), words::frame::KEYS_SIGN_IN);
        walk.type_text("not the password");
        walk.sees_no("not the password");
        walk.key(KeyCode::Enter);
        walk.sees("That password is not");
        assert!(walk.app.at_sign_in());
        walk.type_text(support::PASSWORD);
        walk.key(KeyCode::Enter);
        assert!(!walk.app.at_sign_in());
        assert_eq!(walk.line_one(), "Products");
        walk.sees(" 2 Lantern");
    }
}

#[test]
fn sign_out_asks_first_and_leaves_him_at_the_sign_in() {
    let world = support::lantern();
    let mut walk = world.phone();
    walk.keys("96").holds();
    walk.sees(" 1 Yes, sign out").sees(" 2 No");
    assert!(!walk.app.at_sign_in());
    walk.keys("2");
    assert_eq!(walk.way(), ["Products", "More"]);
    walk.keys("61");
    assert!(walk.app.at_sign_in());
    walk.sees(words::sign::TITLE);
    // The session is ended at the kernel, not only forgotten here.
    assert!(walk.client.read("place", &[]).is_err());
}

/// The program that started the TUI, played: it answers what a daemon would.
struct Played {
    hello: Hello,
    running: Mutex<Running>,
    asked: Mutex<Vec<&'static str>>,
    front: Arc<provost_front::Front>,
    links: AtomicU64,
}

impl Played {
    fn of(world: &support::World, role: Role, password_set: bool) -> Arc<Played> {
        let session = world.cookie.split_once('=').expect("a cookie").1.to_owned();
        let hello = Hello { session, connect: world.origin.clone(), origin: world.origin.clone(), password_set, role, left_running_since_ms: None };
        Arc::new(Played { hello, running: Mutex::new(Running::default()), asked: Mutex::new(Vec::new()), front: world.front.clone(), links: AtomicU64::new(0) })
    }

    fn note(&self, what: &'static str) {
        self.asked.lock().unwrap().push(what);
    }

    fn asked(&self) -> Vec<&'static str> {
        self.asked.lock().unwrap().clone()
    }

    fn walk(self: &Arc<Played>, size: (u16, u16)) -> Walk {
        let host: Arc<dyn Host> = self.clone();
        let hello = host.hello().unwrap();
        let renew = host.clone();
        let client = Arc::new(Client::with_session(&hello.connect, &hello.origin, &hello.session, Box::new(move || renew.session().ok())).unwrap());
        Walk::of(App::new(client.clone(), Roles::of(Mode::Dark, false)).hosted(host, &hello), client, size.0, size.1, false)
    }
}

impl Host for Played {
    fn hello(&self) -> Result<Hello, String> {
        Ok(self.hello.clone())
    }
    fn session(&self) -> Result<String, String> {
        self.note("session");
        Ok(self.hello.session.clone())
    }
    fn setup_link(&self) -> Result<String, String> {
        self.note("setup");
        self.links.fetch_add(1, Ordering::SeqCst);
        let code = self.front.setup_code().map_err(|refusal| format!("{refusal:?}"))?;
        Ok(format!("{}/setup?code={code}", self.hello.origin))
    }
    fn leave(&self) -> Result<Running, String> {
        self.note("leave");
        Ok(*self.running.lock().unwrap())
    }
    fn stop(&self) -> Result<(), String> {
        self.note("stop");
        Ok(())
    }
    fn keep(&self) -> Result<(), String> {
        self.note("keep");
        Ok(())
    }
}

#[test]
fn started_by_the_program_he_is_in_with_nothing_to_type_and_the_first_screen_tells_the_web_address() {
    let world = support::lantern();
    let played = Played::of(&world, Role::Starter, true);
    let mut walk = played.walk(Walk::PHONE);
    assert!(!walk.app.at_sign_in());
    walk.holds().sees(&format!("Web {}", world.origin)).sees(" 2 Lantern").sees_no("no password yet");
    assert_eq!(walk.links(), [world.origin.as_str()]);
    // "Sign out" is not shown: he did not sign in.
    walk.keys("9").sees(" 3 Tokens").sees_no("Sign out");
}

#[test]
fn the_first_time_the_first_screen_says_the_browser_has_no_password_and_web_makes_the_link_that_sets_it() {
    let world = support::lantern();
    let played = Played::of(&world, Role::Starter, false);
    let mut walk = played.walk(Walk::PHONE);
    walk.holds().sees("The browser has no password yet: w");
    walk.keys("w").holds();
    walk.sees("The browser has no password yet.").sees(" 1 Copy the address").sees(" 2 Make the link that sets the password");
    assert!(played.asked().is_empty(), "no link is made until he asks");
    walk.keys("2").holds();
    assert_eq!(played.asked(), ["setup"]);
    // The link is on the screen whole, as a link and as text he can select, and can be copied.
    let links = walk.links();
    let made = links.iter().find(|link| link.contains("/setup?code=")).unwrap_or_else(|| panic!("the link that sets the password: {links:?}\n{}", walk.text()));
    walk.sees("Open this link once, in the browser, to set").sees(" 1 Copy the link").sees_no("Make the link");
    // A link works once: while there is still no password another can be made from here.
    walk.sees(" 2 Make a new link");
    // The link's screen is the Web screen, one level under the first: Esc goes back one level.
    assert_eq!(walk.way(), ["Products", "Web"]);
    // Its text stands whole on the screen, over as many lines as it takes, and is never cut short.
    let shown: String = walk.lines().iter().skip_while(|line| !line.starts_with("http")).take_while(|line| !line.is_empty()).map(String::as_str).collect();
    assert_eq!(&shown, made, "{}", walk.text());
    walk.app.take_out();
    walk.keys("1");
    assert!(walk.app.take_out().iter().any(|bytes| *bytes == provost_tui::link::copy_sequence(made)));
}

#[test]
fn the_one_that_started_provost_leaves_at_once_with_nothing_running() {
    let world = support::lantern();
    for key in [(KeyCode::Char('q'), KeyModifiers::NONE), (KeyCode::Char('c'), KeyModifiers::CONTROL)] {
        let played = Played::of(&world, Role::Starter, true);
        let mut walk = played.walk(Walk::PHONE);
        walk.key_with(key.0, key.1);
        // The daemon is asked what runs; the TUI never counts for itself, and never stops the daemon itself.
        assert_eq!(played.asked(), ["leave"]);
        assert_eq!((walk.app.quit, walk.app.ended), (true, Some(Ended::Stop)));
    }
}

#[test]
fn with_work_running_he_is_asked_first_and_each_of_the_three_answers_is_taken() {
    let world = support::lantern();
    let leaving = |answer: &str| {
        let played = Played::of(&world, Role::Starter, true);
        *played.running.lock().unwrap() = Running { agents: 2, idle_sessions: 0 };
        let mut walk = played.walk(Walk::PHONE);
        walk.keys("2q").holds();
        assert!(!walk.app.quit, "nothing closes before he answers");
        assert_eq!(walk.line_one(), "Products > Lantern > Leave");
        walk.sees("2 agents are working.");
        walk.sees(" 1 Stop the work and leave").sees("   it goes on at the next start").sees(" 2 Keep Provost running in the background").sees(" 3 Stay");
        assert_eq!(walk.keys_line(), "1-3 choose · Esc stay");
        walk.keys(answer);
        (played, walk)
    };
    let (played, walk) = leaving("1");
    assert_eq!((walk.app.quit, walk.app.ended, played.asked()), (true, Some(Ended::Stop), vec!["leave"]));
    // A newer Provost that is ready is said where he decides whether to stop this one (item 252).
    world.front.set_update_ready("0.2.0");
    let played = Played::of(&world, Role::Starter, true);
    *played.running.lock().unwrap() = Running { agents: 2, idle_sessions: 0 };
    let mut walk = played.walk(Walk::PHONE);
    // The one that started Provost: its first screen says to quit and start again, which takes the new one up.
    walk.holds();
    assert!(walk.lines().join(" ").contains("Provost 0.2.0 is ready. Quit and start provost again to use it."), "{}", walk.text());
    // One that joined stops nothing by quitting, and would join the same Provost again: it says what does.
    let joined = Played::of(&world, Role::Joined, true);
    let other = joined.walk(Walk::PHONE);
    other.holds();
    assert!(other.lines().join(" ").contains("Provost 0.2.0 is ready. Stop Provost and start it again to use it."), "{}", other.text());
    assert!(!other.lines().join(" ").contains("Quit and start provost again"), "{}", other.text());
    walk.keys("2q").holds();
    assert_eq!(walk.line_one(), "Products > Lantern > Leave");
    assert!(walk.lines().join(" ").contains("Provost 0.2.0 is ready. Quit and start provost again to use it."), "{}", walk.text());
    walk.sees(" 1 Stop the work and leave").sees(" 3 Stay");
    let (played, walk) = leaving("2");
    assert_eq!((walk.app.quit, walk.app.ended, played.asked()), (true, Some(Ended::Kept), vec!["leave", "keep"]));
    // Stay, and Esc, which is Stay: he is back where he was, and nothing was asked of the daemon but the counts.
    for stay in ["3", "<"] {
        let (played, walk) = leaving(stay);
        assert_eq!((walk.app.quit, walk.app.ended, played.asked()), (false, None, vec!["leave"]));
        assert_eq!(walk.way(), ["Products", "Lantern"]);
    }
}

#[test]
fn idle_sessions_are_separate_from_work_and_ask_before_discarding_input() {
    let world = support::empty();
    let played = Played::of(&world, Role::Starter, true);
    *played.running.lock().unwrap() = Running { agents: 0, idle_sessions: 1 };
    let mut walk = played.walk(Walk::PHONE);
    walk.keys("q").holds().sees("1 session is idle.").sees_no("working.").sees_no("next start");
    walk.sees(" 1 Stop Provost and leave").sees("Open sessions close. Unsent text is lost.");
    walk.keys("3");
    assert!(!walk.app.quit);
    *played.running.lock().unwrap() = Running { agents: 1, idle_sessions: 2 };
    walk.keys("q").holds().sees("1 agent is working.").sees("2 sessions are idle.");
    walk.sees(" 1 Stop the work and leave").sees(" 2 Keep Provost running in the background").sees(" 3 Stay");
    walk.keys("1");
    assert_eq!(walk.app.ended, Some(Ended::Stop));
}

#[test]
fn a_tui_that_joined_leaves_at_once_and_asks_nothing_and_one_taking_the_place_says_since_when() {
    let world = support::lantern();
    let played = Played::of(&world, Role::Joined, true);
    *played.running.lock().unwrap() = Running { agents: 2, idle_sessions: 0 };
    let mut walk = played.walk(Walk::PHONE);
    walk.keys("q");
    assert_eq!((walk.app.quit, walk.app.ended), (true, Some(Ended::Joined)));
    assert!(played.asked().is_empty());
    // The next start after "Keep" takes the starter's place, and the first screen says so.
    let world = support::empty();
    let mut hello = Played::of(&world, Role::Starter, true).hello.clone();
    hello.left_running_since_ms = Some(9 * 3_600_000 + 14 * 60_000);
    let played = Arc::new(Played { hello, running: Mutex::new(Running::default()), asked: Mutex::new(Vec::new()), front: world.front.clone(), links: AtomicU64::new(0) });
    let walk = played.walk(Walk::DESK);
    walk.sees("Provost was left running since 09:14.");
}

#[test]
fn a_session_the_kernel_ends_is_asked_for_again_with_no_sign_in_screen() {
    let world = support::lantern();
    let played = Played::of(&world, Role::Starter, true);
    // The session the program gave is not one the kernel knows (as after the password is set, which ends
    // every session): the client asks the program for a fresh one, silently, and goes on.
    let mut stale = played.hello.clone();
    let good = std::mem::replace(&mut stale.session, "a-session-the-kernel-ended".to_owned());
    struct Renews(Arc<Played>, String);
    impl Host for Renews {
        fn hello(&self) -> Result<Hello, String> {
            self.0.hello()
        }
        fn session(&self) -> Result<String, String> {
            self.0.note("session");
            Ok(self.1.clone())
        }
        fn setup_link(&self) -> Result<String, String> {
            self.0.setup_link()
        }
        fn leave(&self) -> Result<Running, String> {
            self.0.leave()
        }
        fn stop(&self) -> Result<(), String> {
            self.0.stop()
        }
        fn keep(&self) -> Result<(), String> {
            self.0.keep()
        }
    }
    let host: Arc<dyn Host> = Arc::new(Renews(played.clone(), good));
    let renew = host.clone();
    let client = Arc::new(Client::with_session(&stale.connect, &stale.origin, &stale.session, Box::new(move || renew.session().ok())).unwrap());
    let mut walk = Walk::of(App::new(client.clone(), Roles::plain()).hosted(host, &stale), client, 45, 19, false);
    assert!(!walk.app.at_sign_in(), "{}", walk.text());
    walk.sees(" 2 Lantern");
    assert_eq!(played.asked(), ["session"]);
    walk.keys("2");
    assert_eq!(walk.way(), ["Products", "Lantern"]);
}
