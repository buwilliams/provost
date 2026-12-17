//! Installation chat Runs are durable and separate from the Runs of any one Product.

use super::*;
use std::collections::BTreeMap;

#[derive(Default)]
pub(super) struct Runs {
    session: Option<String>,
    rows: BTreeMap<i64, Value>,
    loaded: bool,
    more: bool,
    earlier: bool,
    failure: Option<String>,
    // A bookmark and the latest page can be read concurrently.
    run_errors: BTreeMap<String, String>,
    asked: u64,
    catch_up_to: Option<i64>,
}

impl Chat {
    fn displayed(&self) -> &Runs {
        self.filtered.as_ref().unwrap_or(&self.runs)
    }

    fn displayed_mut(&mut self) -> &mut Runs {
        self.filtered.as_mut().unwrap_or(&mut self.runs)
    }
}

impl Runs {
    pub(super) fn keep(&mut self, scope: &str, row: &Value) -> bool {
        let n = number_of(row.s("run"));
        if row.s("scope") != scope || n <= 0 || row.s("run") != format!("RUN-{n}") {
            return false;
        }
        self.run_errors.remove(row.s("run"));
        // A delayed receipt or older page can arrive after the worker's answer.
        if let Some(old) = self.rows.get_mut(&n)
            && (matches!(old.s("state"), "answered" | "failed") || (old.s("state") == "working" && row.s("state") == "queued"))
        {
            // An older draft can be created on a different client. Merge its
            // receipt without replacing the original answer with a stale page.
            if old.s("state") == "answered" && !old.has("created_product") && row.at("created_product").has("href") {
                old["created_product"] = row["created_product"].clone();
            }
            return true;
        }
        self.rows.insert(n, row.clone());
        true
    }

    fn oldest(&self) -> Option<i64> {
        self.rows.keys().next().copied()
    }
}

impl Talk {
    /// The browser and terminal open the same list or individual chat Run.
    pub(crate) fn chat_href(&self, sub: &str) -> Option<String> {
        let scope = self.home_scope()?;
        let base = if scope == PROFILES { "/agents/runs" } else { "/agent-runs" };
        if sub == SUBS {
            return Some(base.into());
        }
        let run = sub.strip_prefix(&format!("{SUBS}:home:{scope}:"))?;
        Some(format!("{base}/{run}"))
    }

    pub(in crate::say) fn home_scope(&self) -> Option<&'static str> {
        if !self.seen.frame.b("home_runs") {
            None
        } else if self.seen.agents_page {
            Some(PROFILES)
        } else if self.seen.products_page && self.of().is_none() {
            Some(PRODUCTS)
        } else {
            None
        }
    }

    pub(in crate::say) fn newest_home(&self, scope: &str) -> Option<i64> {
        let runs = &self.chat(scope).runs;
        runs.loaded.then(|| runs.rows.iter().rev()
            .find(|(_, row)| matches!(row.s("state"), "answered" | "failed"))
            .map_or(0, |(n, _)| *n))
    }

    pub(in crate::say) fn filter_history(&mut self, session: Option<&str>) {
        let chat = &mut self.home.products;
        if chat.displayed().session.as_deref() != session {
            chat.filtered = session.map(|id| Runs { session: Some(id.to_owned()), ..Runs::default() });
            self.home.watching = None;
        }
    }

    pub(in crate::say) fn follow_home(&mut self) -> Vec<Effect> {
        let scope = self.home_scope();
        if self.home.watching == scope {
            return Vec::new();
        }
        self.home.watching = scope;
        self.refresh_home()
    }

    pub(in crate::say) fn refresh_home(&mut self) -> Vec<Effect> {
        let Some(scope) = self.home_scope() else { return Vec::new() };
        let runs = self.chat_mut(scope).displayed_mut();
        runs.asked += 1;
        // Refresh until we reach the earliest pending Run, or the end of the last
        // page we knew before a disconnect. New pages can straddle several reads.
        runs.catch_up_to = runs.rows.iter().find(|(_, row)| matches!(row.s("state"), "queued" | "working"))
            .map(|(n, _)| *n).or_else(|| runs.rows.keys().next_back().copied());
        read(scope, &runs.asked.to_string(), None, runs.session.as_deref())
    }

    pub(in crate::say) fn history_press(&mut self, route: &str) -> Vec<Effect> {
        let Some((scope, action)) = route.split_once(':') else { return Vec::new() };
        if self.home_scope() != Some(scope) {
            return Vec::new();
        }
        let runs = self.chat_mut(scope).displayed_mut();
        match action {
            "refresh" => self.refresh_home(),
            "earlier" if runs.more && !runs.earlier => {
                runs.earlier = true;
                read(scope, action, runs.oldest(), runs.session.as_deref())
            }
            run if run.starts_with("RUN-") => {
                // A new receipt from Tab is independent of whichever list is open.
                let session = runs.session.as_deref().filter(|_| runs.rows.contains_key(&number_of(run)));
                read(scope, run, None, session)
            }
            _ => Vec::new(),
        }
    }

    pub(in crate::say) fn history_answered(&mut self, route: &str, answer: Result<Value, Refusal>) -> Vec<Effect> {
        let Some((scope, action)) = route.split_once(':') else { return Vec::new() };
        let (action, session) = action.split_once(":session:").map_or((action, None), |(a, s)| (a, Some(s)));
        let chat = self.chat_mut(scope);
        // Keep an in-flight read of every Run out of the filtered screen,
        // and discard a late page from a different conversation.
        let runs = if session.is_some() { chat.displayed_mut() } else { &mut chat.runs };
        if runs.session.as_deref() != session {
            return Vec::new();
        }
        let live = action.parse::<u64>().ok();
        if live.is_some_and(|asked| asked != runs.asked) {
            return Vec::new();
        }
        if action == "earlier" {
            runs.earlier = false;
        }
        let reply = match answer {
            Ok(reply) => reply,
            Err(error) if action.starts_with("RUN-") => {
                runs.run_errors.insert(action.to_owned(), error.message);
                return Vec::new();
            }
            Err(error) => {
                runs.failure = Some(error.message);
                return Vec::new();
            }
        };
        let page = reply.list("turns");
        let first = page.first().map(|row| number_of(row.s("run")));
        if !action.starts_with("RUN-") {
            runs.failure = None;
            if !runs.loaded || first <= runs.oldest() {
                runs.more = reply.b("more");
            }
            runs.loaded = true;
        }
        let catch_up = live.is_some() && reply.b("more")
            && first.zip(runs.catch_up_to).is_some_and(|(n, target)| n > target);
        for row in page {
            runs.keep(scope, row);
        }
        if catch_up { read(scope, action, first, session) } else { Vec::new() }
    }

    pub(in crate::say) fn history_screen(&self, scope: &str) -> Screen {
        let runs = self.chat(scope).displayed();
        let items = runs.rows.values().rev().map(|row| {
            let run = row.s("run");
            let state = capital(row.s("state"));
            let text = row.s("text").lines().next().unwrap_or_default();
            Item::new(format!("{state} · {text}"))
                .under(format!("{run} · {}", stamp_of(row.i("created_ms"), &self.seen.zone)))
                .sub(format!("{SUBS}:home:{scope}:{run}"))
        }).collect();
        let name = if runs.session.is_some() { "Agent Runs" } else { YOU_AND_PROVOST };
        let mut screen = Screen::items(name, items).flowing().refused(runs.failure.as_ref());
        if !runs.loaded && runs.failure.is_none() && runs.rows.is_empty() {
            screen = screen.say(READING);
        } else if runs.session.is_some() {
            if runs.loaded && runs.rows.is_empty() {
                screen = screen.say("No Runs in this conversation yet.");
            }
        } else {
            screen = screen.say(if scope == PROFILES { "Agent profiles · Tab to ask a question." } else { "Products · Tab to ask a question or describe a Product." });
        }
        if runs.more {
            screen = screen.more(Press::act(EARLIER, format!("{ACTS}history:{scope}:earlier")).off(runs.earlier));
        }
        screen.acts.push(refresh(scope, "refresh"));
        if scope == PRODUCTS && runs.session.is_none() { self.with_file(screen) } else { screen }
    }

    fn turn(&self, scope: &str, run: &str) -> Option<&Value> {
        if self.home_scope() != Some(scope) || (scope == PROFILES) != self.profiles_open() {
            return None;
        }
        let chat = self.chat(scope);
        let n = number_of(run);
        chat.displayed().rows.get(&n).or_else(|| chat.runs.rows.get(&n)).filter(|row| row.s("run") == run)
    }

    fn matches_editor(&self, row: &Value) -> bool {
        self.selection().is_none_or(|active| {
            let selection = row.at("selection");
            selection.is_object() && ["id", "name", "command"].iter().all(|key| active.at(key) == selection.at(key))
        })
    }

    pub(super) fn run_proposal(&self, scope: &str, run: &str) -> Option<Value> {
        let row = self.turn(scope, run)?;
        if row.s("state") != "answered" || !self.matches_editor(row) {
            return None;
        }
        proposal(scope, row.at("selection"), row)
    }

    /// Opening a link may show a form, but can never submit a creation.
    pub(crate) fn import_review(&self, run: &str) -> Vec<Effect> {
        match self.run_proposal(PRODUCTS, run) {
            Some(draft) if draft.at("creation").b("bring") => vec![Effect::ReviewHome(draft)],
            _ => Vec::new(),
        }
    }

    pub(super) fn run_screen(&self, scope: &str, run: &str) -> Screen {
        let failure = self.chat(scope).displayed().run_errors.get(run);
        let Some(row) = self.turn(scope, run) else {
            if self.home_scope() != Some(scope) {
                return Screen::menu(YOU_AND_PROVOST, Vec::new()).say("Return to this conversation to read the Run.");
            }
            let screen = Screen::menu(YOU_AND_PROVOST, vec![Item::new("Chat history").sub(SUBS)])
                .refused(failure)
                .act(refresh(scope, run));
            return if failure.is_some() { screen } else { screen.say(READING) };
        };
        let state = row.s("state");
        let mut lines = vec![vec![bold(format!("{run} · {}", capital(state)))]];
        for (key, label) in [("created_ms", "Sent"), ("started_ms", "Started"), ("ended_ms", "Finished")] {
            if row.has(key) {
                lines.push(vec![muted(format!("{label} {}", stamp_of(row.i(key), &self.seen.zone)))]);
            }
        }
        if let Some(name) = row.at("selection").text("name").filter(|name| !name.is_empty()) {
            lines.push(vec![muted(format!("Profile · {name}"))]);
        }
        lines.push(vec![muted("You")]);
        lines.extend(row.s("text").lines().map(|line| vec![bold(line)]));
        if let Some(name) = row.text("file") {
            lines.push(vec![muted(format!("File · {name}"))]);
        }
        if let Some(message) = row.text("message") {
            lines.push(vec![muted("Provost Agent")]);
            lines.extend(message.lines().map(|line| vec![if state == "failed" { loud(line) } else { t(line) }]));
        } else {
            lines.push(vec![muted("Tab to send another message.")]);
        }
        let mut items = Vec::new();
        if state == "answered" && let Some(draft) = proposal(scope, row.at("selection"), row) {
            if self.matches_editor(row) {
                items.push(self.home_action(&draft, &format!("{scope}:{run}")));
            } else {
                lines.push(vec![muted("Return to Agent profiles to review this draft.")]);
            }
        }
        items.push(Item::new("Chat history").sub(SUBS));
        let mut screen = Screen::text(YOU_AND_PROVOST, lines).with_items(items).refused(failure.or(self.chat(scope).displayed().failure.as_ref()));
        screen.acts.push(refresh(scope, run));
        screen
    }
}

fn read(scope: &str, action: &str, before: Option<i64>, session: Option<&str>) -> Vec<Effect> {
    let mut query = vec![("home".to_owned(), scope.to_owned())];
    if action.starts_with("RUN-") {
        query.push(("run".to_owned(), action.to_owned()));
    } else {
        if let Some(id) = session {
            query.push(("session".to_owned(), id.to_owned()));
        }
        query.push(("limit".to_owned(), PAGE.to_string()));
        if let Some(n) = before {
            query.push(("before".to_owned(), n.to_string()));
        }
    }
    let mut tag = format!("{TAG}history:{scope}:{action}");
    if let Some(id) = session {
        tag.push_str(&format!(":session:{id}"));
    }
    vec![Effect::Read { tag, name: "conversation".to_owned(), query }]
}

fn refresh(scope: &str, action: &str) -> LetterAct {
    LetterAct::new(Letter::R, "Refresh", Press::act("Refresh", format!("{ACTS}history:{scope}:{action}")))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn open(scope: &str) -> (Talk, String) {
        let mut talk = Talk::default();
        let place = Place::parse(if scope == PROFILES { "/agents" } else { "/" });
        let start = talk.moved(&json!({"home_runs":true}), &[], &place);
        if scope == PROFILES {
            talk.set_context(Some(AgentContext::Profiles(None)));
        }
        let tag = read_tag(start, scope, "limit", "30");
        (talk, tag)
    }

    fn read_tag(effects: Vec<Effect>, scope: &str, key: &str, value: &str) -> String {
        effects.iter().find_map(|effect| {
            if let Effect::Read { tag, name, query } = effect && name == "conversation" {
                assert!(query.contains(&("home".to_owned(), scope.to_owned())));
                assert!(query.contains(&(key.to_owned(), value.to_owned())));
                assert!(!query.iter().any(|(key, _)| key == "product"));
                return Some(tag.clone());
            }
            None
        }).unwrap_or_else(|| panic!("{effects:?}"))
    }

    #[test]
    fn receipt_after_an_answer_never_reverts_the_run_or_applies_the_draft() {
        let (mut talk, start) = open(PRODUCTS);
        talk.file = Some(("brief.md".into(), "Plan offline reading".into()));
        talk.words.set("A reading app");
        let change = talk.send();
        let [Effect::Change { tag, name, body }] = change.as_slice() else { panic!("{change:?}") };
        assert_eq!(name, "say");
        assert_eq!(body, &json!({"text":"A reading app", "home":{"scope":"products","queue":true},
            "file_name":"brief.md","file_text":"Plan offline reading"}));
        let live = talk.heard(&StreamEvent { event:"products".into(), data:"{}".into() });
        let latest = read_tag(live, PRODUCTS, "limit", "30");
        let mut row = json!({"scope":"products", "run":"RUN-42", "text":"A reading app", "state":"answered",
            "message":"Here is a plan.", "creation":{"words":"Offline reading", "bring":false}, "file":"brief.md"});
        assert!(talk.answered(&latest, Ok(json!({"turns":[row]}))).is_empty());
        assert!(talk.answered(&start, Ok(json!({"turns":[]}))).is_empty());
        row["state"] = json!("queued");
        let route = "home:products:RUN-42";
        assert_eq!(talk.answered(tag, Ok(json!({"turn":row}))), [Effect::Sub(format!("{SUBS}:{route}"))]);
        assert!(!talk.sending && talk.words.is_empty() && talk.file.is_none());
        let words = talk.exchange_screen(route).words();
        for text in ["Answered", "A reading app", "File · brief.md", "Here is a plan.", "Create paused"] {
            assert!(words.contains(text), "{words}");
        }
        let review = "review:products:RUN-42";
        let effects = talk.press(review);
        let [Effect::Change { tag, name, body }] = effects.as_slice() else { panic!() };
        assert_eq!(name, "make");
        assert_eq!(body, &json!({"kind":"product","words":"Offline reading","paused":true}));
        assert_eq!(Talk::creation_key(tag).as_deref(), Some("home-create-RUN-42"));
        assert!(talk.press(review).is_empty());
        let error = Refusal { status:409, code:"invalid".into(), message:"Check the name.".into(), detail:Value::Null };
        talk.answered(tag, Err(error));
        assert!(talk.exchange_screen(route).words().contains("Check the name."));
        assert_eq!(talk.press(review), effects);
        assert_eq!(talk.answered(tag, Ok(json!({"product":{"name":"Offline","href":"/p/offline"}}))), [Effect::Again]);
        assert!(talk.exchange_screen(route).words().contains("Open Product · Offline"));
        assert!(talk.press(review).is_empty());
        talk.mine = Some(vec![("lantern".into(),"Lantern".into())]);
        talk.step();
        assert!(talk.press(review).is_empty());
        assert!(!talk.exchange_screen(route).words().contains("Offline reading"));
        assert!(talk.heard(&StreamEvent { event:"products".into(), data:"{}".into() }).is_empty());
    }

    #[test]
    fn answered_product_runs_open_the_created_product_and_only_imports_get_a_form() {
        let (mut talk, start) = open(PRODUCTS);
        let made = json!({"scope":"products","run":"RUN-1","state":"answered","message":"Created paused.",
            "created_product":{"id":"books","name":"Books","href":"/p/books"}});
        let import = json!({"scope":"products","run":"RUN-2","state":"answered","message":"Review import",
            "creation":{"bring":true,"words":"Bring in my repository."}});
        assert!(talk.answered(&start, Ok(json!({"turns":[made,import]}))).is_empty());
        let screen = talk.exchange_screen("home:products:RUN-1");
        assert!(screen.words().contains("Open Product · Books"));
        assert!(!screen.words().contains("Create paused") && !screen.words().contains("Review"));
        assert_eq!(crate::menu::draw::items_of(&screen)[0].press.as_ref().unwrap().act, crate::menu::Act::Go("/p/books".into()));
        assert!(talk.press("review:products:RUN-1").is_empty());
        assert!(talk.import_review("RUN-1").is_empty());
        assert_eq!(talk.import_review("RUN-2"), [Effect::ReviewHome(json!({"creation":import["creation"]}))]);
        assert_eq!(talk.press("review:products:RUN-2"), [Effect::ReviewHome(json!({"creation":import["creation"]}))]);
    }

    #[test]
    fn historical_creations_follow_the_saved_product_across_clients_and_stale_reads() {
        let (mut talk, start) = open(PRODUCTS);
        let draft = json!({"scope":"products","run":"RUN-3","state":"answered","message":"First answer",
            "creation":{"bring":false,"words":"A notebook."}});
        talk.answered(&start, Ok(json!({"turns":[draft]})));
        let route = "home:products:RUN-3";
        assert!(talk.exchange_screen(route).words().contains("Create paused"));
        assert!(talk.import_review("RUN-3").is_empty());
        let read = read_tag(talk.press("history:products:RUN-3"), PRODUCTS, "run", "RUN-3");
        let mut made = draft.clone();
        made["created_product"] = json!({"id":"notes","name":"Notes","href":"/p/notes"});
        for turn in [made, draft] {
            talk.answered(&read, Ok(json!({"turns":[turn]})));
            assert!(talk.exchange_screen(route).words().contains("Open Product · Notes"));
            assert!(talk.press("review:products:RUN-3").is_empty());
        }
    }

    #[test]
    fn a_profile_answer_stays_with_the_original_editor_and_can_be_reviewed_from_the_list() {
        let (mut talk, start) = open(PROFILES);
        let original = json!({"id":"daily", "name":"Daily", "command":"claude"});
        let other = json!({"id":"fast", "name":"Fast", "command":"codex"});
        let mut turn = json!({"scope":"profiles", "state":"answered", "run":"RUN-5", "text":"Change it",
            "selection":original, "profile":{"id":"fast","name":"Daily","command":"codex"}});
        talk.set_context(Some(AgentContext::Profiles(Some(other))));
        talk.answered(&start, Ok(json!({"turns":[turn]})));
        let review = "review:profiles:RUN-5";
        let route = "home:profiles:RUN-5";
        assert!(!talk.exchange_screen(route).words().contains("Review profile"));
        assert!(talk.press(review).is_empty());
        talk.set_context(Some(AgentContext::Profiles(Some(original))));
        let wanted = [Effect::Back, Effect::ReviewHome(json!({"profile":{"id":"daily","name":"Daily","command":"codex"}}))];
        assert_eq!(talk.press(review), wanted);
        talk.set_context(Some(AgentContext::Profiles(None)));
        assert_eq!(talk.press(review), wanted);

        let new = json!({"name":"Other", "command":""});
        talk.set_context(Some(AgentContext::Profiles(Some(new.clone()))));
        turn["selection"] = new;
        turn["selection"]["id"] = Value::Null;
        turn["run"] = json!("RUN-6");
        let latest = read_tag(talk.press("history:profiles:refresh"), PROFILES, "limit", "30");
        talk.answered(&latest, Ok(json!({"turns":[turn]})));
        assert_eq!(talk.press("review:profiles:RUN-6"), [Effect::Back, Effect::ReviewHome(json!({
            "profile":{"name":"Daily","command":"codex"}
        }))]);
    }

    #[test]
    fn filtered_pages_stay_with_their_conversation_even_when_answers_arrive_late() {
        let (mut talk, all) = open(PRODUCTS);
        let switch = |talk: &mut Talk, id: &str| {
            let place = Place::parse(&format!("/agent-runs?session={id}"));
            read_tag(talk.moved(&json!({"home_runs":true}), &[], &place), PRODUCTS, "session", id)
        };
        let first = switch(&mut talk, "first");
        let row = |n| json!({"scope":"products","run":format!("RUN-{n}"),"text":format!("Question {n}"),"state":"working"});
        talk.answered(&first, Ok(json!({"turns":[row(8)],"more":true})));
        let next = talk.press("history:products:earlier");
        let earlier = read_tag(next.clone(), PRODUCTS, "before", "8");
        assert_eq!(read_tag(next, PRODUCTS, "session", "first"), earlier);
        let second = switch(&mut talk, "second");
        talk.answered(&second, Ok(json!({"turns":[row(6)]})));
        talk.answered(&all, Ok(json!({"turns":[row(9)]})));
        talk.answered(&earlier, Ok(json!({"turns":[row(4)]})));
        let screen = talk.list_screen();
        assert!(screen.more.is_none());
        let words = screen.words();
        assert!(words.contains("Question 6"));
        assert!(!words.contains("Question 8") && !words.contains("Question 4") && !words.contains("Question 9"));
        talk.moved(&json!({"home_runs":true}), &[], &Place::parse("/"));
        assert!(talk.list_screen().words().contains("Question 9"));
    }

    #[test]
    fn earlier_turns_merge_with_live_pages_and_refresh_by_run_after_a_disconnect() {
        let (mut talk, start) = open(PRODUCTS);
        let mut current = json!({"scope":"products", "run":"RUN-10", "text":"Current", "state":"queued"});
        talk.answered(&start, Ok(json!({"turns":[current],"more":true})));
        talk.in_sight(false);
        assert!(!talk.unseen());
        let earlier = read_tag(talk.press("history:products:earlier"), PRODUCTS, "before", "10");
        assert!(talk.press("history:products:earlier").is_empty());
        talk.dropped();
        let live = talk.heard(&StreamEvent {event:"hello".into(),data:"{}".into()});
        let newest = read_tag(live, PRODUCTS, "limit", "30");
        let old = json!({"scope":"products", "run":"RUN-3", "text":"Previous", "state":"answered", "message":"OK"});
        talk.answered(&earlier, Ok(json!({"turns":[old],"more":false})));
        current["state"] = json!("working");
        talk.answered(&newest, Ok(json!({"turns":[current],"more":true})));
        talk.in_sight(true);
        let screen = talk.list_screen();
        assert!(screen.more.is_none());
        let words = screen.words();
        assert!(words.find("Working · Current").unwrap() < words.find("Answered · Previous").unwrap(), "{words}");
        let single = read_tag(talk.press("history:products:RUN-10"), PRODUCTS, "run", "RUN-10");
        current["state"] = json!("failed");
        current["message"] = json!("Check Agent profiles and try again.");
        current["creation"] = json!({"words":"Invalid"});
        talk.answered(&single, Ok(json!({"turns":[current]})));
        talk.in_sight(false);
        assert!(talk.unseen());
        let failed = talk.exchange_screen("home:products:RUN-10").words();
        assert!(failed.contains("Failed") && failed.contains("Check Agent profiles"), "{failed}");
        assert!(!failed.contains("Review"));
        assert!(talk.press("review:products:RUN-10").is_empty());
    }
}
