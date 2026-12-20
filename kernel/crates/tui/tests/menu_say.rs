//! Typing to Provost: Tab opens the line at the level he is on, Tab again steps the level, Enter sends, Esc
//! keeps his words; the reply opens on its own screen; "Provost Agent" lists the exchanges. And the web
//! address, which the TUI tells him and he can open or copy.

mod support;

use ratatui::crossterm::event::KeyCode;

fn says(world: &support::World) -> Vec<serde_json::Value> {
    let held = world.read("/api/conversation?product=lantern");
    held["says"].as_array().unwrap_or_else(|| panic!("the conversation: {held}")).clone()
}

#[test]
fn tab_types_to_provost_at_this_level_and_enter_sends_and_the_reply_opens_on_its_own_screen() {
    let world = support::lantern();
    let mut walk = world.phone();
    walk.keys("2");
    assert!(walk.keys_line().contains("Tab type"));
    walk.key(KeyCode::Tab).holds();
    assert_eq!(walk.app.mode_name(), "typing");
    // The line stands in the place of the acts: what his words are about, then the field. The menu stays above.
    walk.sees("About Lantern · the Product").sees_no("u Pause").sees(" 1 Needs you (1)");
    assert_eq!(walk.keys_line(), "Enter send · Tab about · Esc keep, leave");
    // Every printable key is text: digits, letters of acts and q open and leave nothing.
    walk.type_text("dim it over 10 minutes, quietly");
    assert_eq!((walk.way(), walk.app.quit), (vec!["Products".to_owned(), "Lantern".to_owned()], false));
    walk.sees("> dim it over 10 minutes, quietly");
    assert!(walk.cursor.is_some(), "the cursor shows in a field");
    assert!(says(&world).is_empty(), "nothing is sent before Enter");
    walk.key(KeyCode::Enter).holds();
    // The reply is a level of its own, read top to bottom: his words, then Provost's.
    assert_eq!((walk.line_one().as_str(), walk.app.mode_name()), ("Products > Lantern > Provost Agent", "menu"));
    walk.sees("You · ").sees("about Lantern").sees("dim it over 10 minutes, quietly").sees("Provost · ");
    assert!(walk.cursor.is_none(), "no cursor outside a field");
    let held = says(&world);
    assert_eq!(held.iter().filter(|say| say["text"] == "dim it over 10 minutes, quietly").count(), 1, "{held:?}");
    // Tab types again from the reply: the next reply takes this one's place, and line 1 is as long as it was.
    walk.key(KeyCode::Tab);
    walk.type_text("and never brighter than a candle");
    walk.key(KeyCode::Enter).holds();
    assert_eq!(walk.line_one(), "Products > Lantern > Provost Agent");
    walk.sees("and never brighter than a candle").sees_no("dim it over 10 minutes, quietly");
    // Esc returns to the menu he was on.
    walk.key(KeyCode::Esc);
    assert_eq!(walk.way(), ["Products", "Lantern"]);
    walk.sees("u Pause");
}

#[test]
fn esc_keeps_his_words_and_tab_goes_on_with_them() {
    let world = support::lantern();
    let mut walk = world.phone();
    walk.keys("2\t");
    walk.type_text("half a thought");
    walk.key(KeyCode::Esc).holds();
    assert_eq!((walk.app.mode_name(), walk.way().len()), ("menu", 2));
    walk.sees("Your words are kept: Tab to go on").sees("u Pause");
    assert!(says(&world).is_empty());
    // The menu is live again: a digit opens, and the words wait.
    walk.keys("3<\t");
    walk.sees("> half a thought");
    walk.type_text(", finished");
    walk.key(KeyCode::Enter);
    assert_eq!(says(&world).iter().filter(|say| say["text"] == "half a thought, finished").count(), 1);
}

#[test]
fn tab_again_while_typing_steps_to_the_next_level_of_his_path() {
    let world = support::lantern();
    let mut walk = world.walk();
    walk.go("/p/lantern/f/FEA-9");
    walk.key(KeyCode::Tab);
    walk.sees("About FEA-9 · the Feature");
    let mut seen = Vec::new();
    for _ in 0..6 {
        walk.key(KeyCode::Tab);
        let about = walk.lines().into_iter().find(|line| line.starts_with("About ")).expect("the line that says what his words are about");
        seen.push(about);
    }
    // Up his path and round again: the Outcome or Release it is in, the Product, and back to the Feature.
    assert!(seen.iter().any(|about| about.starts_with("About Lantern · the Product")), "{seen:?}");
    assert!(seen.iter().any(|about| about.starts_with("About FEA-9 · the Feature")), "{seen:?}");
    assert_eq!(walk.app.mode_name(), "typing");
    // His words go to the level he stepped to.
    while !walk.lines().iter().any(|line| line.starts_with("About Lantern · the Product")) {
        walk.key(KeyCode::Tab);
    }
    walk.type_text("about the whole of it");
    walk.key(KeyCode::Enter);
    let held = says(&world);
    let said = held.iter().find(|say| say["text"] == "about the whole of it").expect("the words were sent");
    assert_eq!((&said["level"]["id"], &said["at"]["id"]), (&serde_json::json!("lantern"), &serde_json::json!("FEA-9")), "about the Product, said at the Feature: {said}");
}

#[test]
fn you_and_provost_lists_the_exchanges_newest_first_and_a_row_opens_one() {
    let world = support::lantern();
    let mut walk = world.phone();
    walk.keys("2\t");
    walk.type_text("the first thing said");
    walk.key(KeyCode::Enter);
    walk.keys("<\t");
    walk.type_text("the second thing said");
    walk.key(KeyCode::Enter);
    walk.keys("<");
    assert_eq!(walk.way(), ["Products", "Lantern"]);
    // Its place is fixed: item 1 of More.
    walk.keys("91").holds();
    assert_eq!(walk.line_one(), "Products > Lantern > Settings > Provost Agent");
    let lines = walk.lines();
    let (second, first) = (lines.iter().position(|line| line.contains("the second thing said")).expect("the newer"), lines.iter().position(|line| line.contains("the first thing said")).expect("the older"));
    assert!(second < first && lines[second].starts_with(" 1 "), "newest first\n{}", walk.text());
    walk.sees("f File");
    walk.keys("2").holds();
    // Opened from the list it has a name of its own: line 1 never says "Provost Agent" twice.
    assert_eq!(walk.line_one(), "… > Settings > Provost Agent > What was said");
    walk.sees("the first thing said").sees("Provost · ").sees_no("the second thing said");
    walk.keys("<<<");
    assert_eq!(walk.way(), ["Products", "Lantern"]);
}

#[test]
fn tab_is_offered_only_where_it_works() {
    let world = support::lantern();
    let mut walk = world.phone();
    // A new Product is available even when this portfolio has just one Product.
    walk.key(KeyCode::Tab);
    assert_eq!(walk.app.mode_name(), "typing");
    walk.sees("About Products");
    walk.key(KeyCode::Tab);
    walk.sees("About Lantern");
    walk.key(KeyCode::Esc);
    // Planning starts a new draft, even if the last conversation was about an existing Product.
    for label in ["Plan from a specification", "Plan from a repository"] {
        walk.keys("9").open_item(label);
        assert!(walk.keys_line().contains("Tab"), "{}", walk.text());
        walk.key(KeyCode::Tab);
        assert_eq!(walk.app.mode_name(), "typing");
        walk.sees("About Products").sees_no("About Lantern");
        walk.keys("<<");
        assert_eq!(walk.way(), ["Products"]);
    }
    // On the Web screen Tab does nothing and has no hint.
    walk.keys("w");
    assert!(!walk.keys_line().contains("Tab"), "{}", walk.text());
    walk.key(KeyCode::Tab);
    assert_eq!(walk.app.mode_name(), "menu");
    walk.key(KeyCode::Esc);
    assert_eq!(walk.way(), ["Products"]);
}

#[test]
fn the_web_address_is_told_as_a_link_and_as_plain_text_and_can_be_copied() {
    let world = support::lantern();
    support::at_both(&world, |walk| {
        walk.sees(&format!("Web {}", world.origin));
        walk.keys("w").holds();
        assert_eq!(walk.line_one(), "Products > Web");
        walk.sees(&world.origin).sees("From another device this address opens").sees("127.0.0.1 is this machine.").sees(" 1 Copy the address");
        assert_eq!(walk.links(), [world.origin.as_str()]);
        // Signed in by his password, the browser has one: nothing is said of making a link.
        walk.sees_no("no password yet").sees_no("Make the link");
        walk.app.take_out();
        walk.keys("1");
        let sent = walk.app.take_out();
        assert!(sent.iter().any(|bytes| *bytes == provost_tui::link::copy_sequence(&world.origin)), "the address goes to the clipboard: {sent:?}");
        walk.sees("Copied");
        walk.key(KeyCode::Esc);
        assert_eq!(walk.way(), ["Products"]);
    });
}

#[test]
fn on_the_first_screen_chat_before_picking_a_product_is_separate_from_product_conversations() {
    let world = support::lantern();
    world.product("Thimble");
    world.product("Quill");
    let mut walk = world.phone();
    walk.key(KeyCode::Tab).holds();
    assert_eq!(walk.app.mode_name(), "typing");
    // As in the UI: with more than one Product none is chosen for him.
    walk.sees("About Products · Tab changes it").sees_no("About Lantern");
    walk.type_text("hello");
    walk.key(KeyCode::Enter).holds();
    walk.sees("Queued").sees("hello");
    walk.key(KeyCode::Esc).holds();
    walk.key(KeyCode::Tab).holds();
    walk.sees_no("> hello");
    walk.type_text("hello");
    for product in ["lantern", "thimble", "quill"] {
        let said = world.read(&format!("/api/conversation?product={product}"));
        assert!(said["says"].as_array().is_none_or(|says| says.is_empty()), "{product}: {said}");
    }
    // Tab picks one, then the next; Enter then sends to the one picked.
    walk.key(KeyCode::Tab);
    walk.sees("About Lantern · the Product");
    walk.key(KeyCode::Tab);
    let picked = walk.lines().iter().find(|line| line.starts_with("About ")).cloned().expect("the level");
    assert!(picked != "About Lantern · the Product" && picked.ends_with(" · the Product"), "{picked}");
    let name = picked.trim_start_matches("About ").trim_end_matches(" · the Product").to_owned();
    walk.key(KeyCode::Enter).holds();
    assert_eq!(walk.line_one(), "Products > Provost Agent");
    walk.sees(&format!("about {name}")).sees("hello");
    let said = world.read(&format!("/api/conversation?product={}", name.to_lowercase()));
    assert_eq!(said["says"].as_array().map(Vec::len), Some(1), "{said}");
    assert!(world.read("/api/conversation?product=lantern")["says"].as_array().is_none_or(|says| says.is_empty()));
}


#[test]
fn installations_keep_chat_before_a_product_exists_and_accept_more_than_one_pending_turn() {
    let world = support::empty();
    let mut first = world.phone();
    first.keys("\t").type_text("Plan a notebook").keys("\n").holds().sees("RUN-1 · Queued").sees("Plan a notebook");
    assert_eq!(first.app.address(), "/agent-runs/RUN-1");
    first.keys("\t").type_text("Include search").keys("\n").holds().sees("RUN-2 · Queued").sees("Include search");
    first.open_item("Chat history").holds().sees("Plan a notebook").sees("Include search");
    assert_eq!(first.app.address(), "/agent-runs");
    assert_eq!(first.way(), ["Products", "Provost Agent"]);
    drop(first);

    let mut next = world.phone();
    next.keys("91").holds().sees("1 Queued · Include search").sees("2 Queued · Plan a notebook");
    assert_eq!(next.app.address(), "/agent-runs");
    next.open_item("Plan a notebook").keys("r").holds().sees("RUN-1 · Queued").sees("Plan a notebook");
    assert_eq!(next.app.address(), "/agent-runs/RUN-1");
    next.keys("\t").sees("About Products");
    let page = world.read("/api/conversation?home=products");
    assert_eq!(page["turns"][0]["text"], "Plan a notebook");
    assert_eq!(page["turns"][1]["text"], "Include search");
    assert_eq!(page["turns"].as_array().unwrap().len(), 2);
}

#[test]
fn agent_profiles_keep_a_separate_chat_and_the_editor_selection_through_history() {
    let world = support::lantern();
    world.his_ok("/api/agent/save", serde_json::json!({"name":"Daily", "command":"codex"}));
    let mut first = world.phone();
    first.keys("\t").type_text("Plan a notebook").keys("\n").holds().sees("Queued");
    first.go("/agents").open_item("Daily").open_item("Provost Agent").holds().sees_no("Plan a notebook");
    assert_eq!(first.app.address(), "/agents/runs");
    first.keys("\t").sees("About Agent profiles · Daily");
    first.type_text("Set the model").keys("\n").holds().sees("RUN-2 · Queued");
    assert_eq!(first.app.address(), "/agents/runs/RUN-2");
    drop(first);

    let mut next = world.phone();
    next.go("/agents").open_item("Daily").open_item("Provost Agent").sees_no("Plan a notebook");
    next.open_item("Set the model").holds().sees("Profile · Daily");
    next.keys("\t").sees("About Agent profiles · Daily");
    next.type_text("Explain the options").keys("\n").holds().sees("RUN-3 · Queued");
    let page = world.read("/api/conversation?home=profiles");
    assert_eq!(page["turns"].as_array().unwrap().len(), 2);
    for turn in page["turns"].as_array().unwrap() {
        assert_eq!(turn["selection"]["name"], "Daily");
        assert_eq!(turn["selection"]["command"], "codex");
    }
}

#[test]
fn historical_product_runs_create_paused_once_and_imports_stay_in_review() {
    let world = support::empty();
    for (bring, words) in [(false, "Notebook"), (true, "Import my repository")] {
        world.his_ok("/api/say", serde_json::json!({"text":words, "home":{"scope":"products", "queue":true}}));
        let own = world.front.own();
        let (turn, _) = own.claim_home_turn(100, None).unwrap().unwrap();
        let answer = serde_json::json!({"message":"Ready", "creation":{"words":words,"bring":bring}});
        own.finish_home_turn(turn.n, true, &answer.to_string(), 101).unwrap();
    }

    let mut walk = world.walk();
    let review = "/agent-runs/RUN-2?review=import";
    walk.go(review).holds().sees("Its words · Import my repository").sees("Bring it in");
    assert_eq!(walk.app.address(), review);
    walk.keys("<").holds().sees("Review import");
    assert_eq!(walk.app.address(), "/agent-runs/RUN-2");
    walk.open_item("Review import").holds().sees("Bring it in");
    assert_eq!(walk.app.address(), review);
    walk.keys("<<<").go("/agent-runs/RUN-1?review=import").holds().sees("Create paused").sees_no("Bring it in");
    assert_eq!(world.read("/api/place")["page"]["products"], serde_json::json!([]));
    walk.open_item("Create paused").holds().sees("Open Product").sees_no("Agent profile");
    let products = world.read("/api/place")["page"]["products"].clone();
    assert_eq!(products.as_array().unwrap().len(), 1);
    assert_eq!(products[0]["banner"]["product"]["paused"], true);
    drop(walk);

    let mut next = world.phone();
    next.go("/agent-runs/RUN-1").holds().sees("Open Product").sees_no("Create paused");
    next.open_item("Open Product");
    assert_eq!(next.app.address(), products[0]["href"].as_str().unwrap());
}

#[test]
fn direct_chat_run_links_open_in_the_right_conversation_even_outside_the_latest_page() {
    let world = support::lantern();
    for n in 1..=32 {
        let scope = if n == 2 { "profiles" } else { "products" };
        world.his_ok("/api/say", serde_json::json!({"text":format!("Question {n}."), "home":{"scope":scope,"queue":true}}));
    }
    let mut walk = world.phone();
    walk.go("/agents/runs/RUN-1").holds().sees("Agent Run not found").sees_no("Question 1.");
    walk.go("/agents/runs/RUN-2").holds().sees("Question 2.").sees_no("Question 1.");
    assert_eq!(walk.app.address(), "/agents/runs/RUN-2");
    walk.keys("<").sees("Agent profiles · Tab");
    assert_eq!(walk.app.address(), "/agents/runs");
    walk.keys("<").sees("Add profile");
    assert_eq!(walk.app.address(), "/agents");
    walk.go("/agent-runs/RUN-1").holds().sees("Question 1.").sees_no("Question 2.");
    assert_eq!(walk.app.address(), "/agent-runs/RUN-1");
    walk.keys("<").sees("Question 32.");
    assert_eq!(walk.app.address(), "/agent-runs");
    walk.keys("<");
    assert_eq!(walk.app.address(), "/");
}
