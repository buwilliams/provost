//! What the kernel's log says of the door: a wrong password, the lock, a try
//! turned back by it, a setup code that is not known. Each line names the
//! caller's address as Fly's proxy gives it and never a password or a code.
//! And his way in while the sign-in is held locked: a new setup link.

mod support;

use support::{kernel, PASSWORD};

const WRONG: &str = "not-the-password-at-all";

fn form(password: &str) -> String {
    format!("password={}", password.replace(' ', "+"))
}

#[test]
fn each_try_turned_back_is_one_line_with_the_callers_address_and_no_secret() {
    let kernel = kernel();
    let from = [("fly-client-ip", "203.0.113.7")];

    // Before any password is set a try counts nothing, and is still said.
    kernel.post("/signin", &from, &form(WRONG));
    assert_eq!(kernel.said(), ["sign-in: a try from 203.0.113.7 before any password is set"]);

    // A setup code nobody was given.
    let unknown = kernel.post("/setup", &from, "code=never-given-0123456789&password=a+made-up+password&again=a+made-up+password");
    assert!(unknown.location().ends_with("&e=expired"));
    assert_eq!(kernel.said(), ["setup: a code that is not known, was used or has lapsed, from 203.0.113.7"]);

    // A good code with a password too short is his own slip, not a try at the door: no line. Setting it: no line.
    let code = kernel.front.setup_code().unwrap();
    kernel.post("/setup", &from, &format!("code={code}&password=short&again=short"));
    let cookie = kernel.set_up();
    assert_eq!(kernel.said(), Vec::<String>::new());

    // Wrong passwords: one line each, and the one that locks the sign-in says so.
    for _ in 0..4 {
        assert_eq!(kernel.post("/signin", &from, &form(WRONG)).location(), "/signin?e=wrong");
    }
    assert_eq!(kernel.said(), vec!["sign-in: a wrong password from 203.0.113.7"; 4]);
    assert_eq!(kernel.post("/signin", &[("fly-client-ip", "2001:db8::9")], &form(WRONG)).location(), "/signin?e=locked");
    assert_eq!(
        kernel.said(),
        ["sign-in: a wrong password from 2001:db8::9, wrong try 5 in a row: the sign-in is locked for 15 minutes, for everyone"]
    );

    // While it is locked the right password is turned back too, and that is a different line.
    assert_eq!(kernel.post("/signin", &from, &form(PASSWORD)).location(), "/signin?e=locked");
    assert_eq!(kernel.said(), ["sign-in: a try from 203.0.113.7 was turned back untried: the sign-in is locked"]);

    // What is not an address is not written: a caller cannot put words in the log. No address named: said so.
    kernel.post("/signin", &[("fly-client-ip", "provost: stopped\\n 203.0.113.7 <b>")], &form(WRONG));
    kernel.post("/signin", &[], &form(WRONG));
    assert_eq!(kernel.said(), vec!["sign-in: a try from an address not told was turned back untried: the sign-in is locked"; 2]);

    // His open session works through the lock.
    assert_eq!(kernel.his_read(&cookie, "/api/place").status, 200);
}

#[test]
fn no_line_holds_a_password_or_a_setup_code() {
    let kernel = kernel();
    let good = kernel.front.setup_code().unwrap();
    // A good code with passwords that differ, then an unknown code, then the door tried six times.
    kernel.post("/setup", &[], &format!("code={good}&password=a+made-up+password&again=another+made-up+one"));
    kernel.post("/setup", &[], "code=never-given-0123456789&password=a+made-up+password&again=a+made-up+password");
    kernel.set_up();
    for _ in 0..6 {
        kernel.post("/signin", &[], &form(WRONG));
    }
    let said = kernel.said();
    assert_eq!(said.len(), 7, "{said:?}");
    for line in &said {
        for secret in [WRONG, PASSWORD, "a+made-up+password", "never-given-0123456789", good.as_str()] {
            assert!(!line.contains(secret), "{line}");
        }
        assert!(!line.contains('\n'));
    }
}

#[test]
fn a_new_setup_link_lets_him_in_while_the_sign_in_is_held_locked() {
    let kernel = kernel();
    kernel.set_up();
    for _ in 0..5 {
        kernel.post("/signin", &[], &form(WRONG));
    }
    assert_eq!(kernel.post("/signin", &[], &form(PASSWORD)).location(), "/signin?e=locked");

    // `provost setup` on the kernel's machine: the link sets a password and signs him in, lock or no lock.
    let code = kernel.front.setup_code().unwrap();
    let done = kernel.post("/setup", &[("origin", &kernel.origin)], &format!("code={code}&password=a+second+made-up+one&again=a+second+made-up+one"));
    assert_eq!((done.status, done.location()), (303, "/"));
    assert_eq!(kernel.his_read(&done.cookie(), "/api/place").status, 200);
    // And the lock is lifted with it.
    let right = kernel.post("/signin", &[], "password=a+second+made-up+one");
    assert_eq!((right.status, right.location()), (303, "/"));
}
