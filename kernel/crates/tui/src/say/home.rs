//! Installation conversations. New Products arrive paused. Imports and profile
//! changes still require review. Older answers can have an uncreated Product.

mod history;

use super::*;

const KEEP: usize = 10;
const PROFILES: &str = "profiles";
const PRODUCTS: &str = "products";

#[derive(Default)]
struct Chat {
    runs: history::Runs,
    // Browsing a session never changes the queued requests or their pagination.
    filtered: Option<history::Runs>,
    // Older kernels ask the terminal to carry the previous ten exchanges.

    history: Vec<Value>,
    proposal: Option<Value>,
}

enum Creation {
    Saving,
    Failed(String),
    Created(Value),
}

pub(super) struct Conversations {
    profiles: Chat,
    products: Chat,
    other_words: TextBox,
    other_file: Option<(String, String)>,
    pending: Option<Value>,
    watching: Option<&'static str>,
    // Only older Product drafts need a separate make request.
    creations: HashMap<String, Creation>,
    legacy_turn: u64,
}

impl Default for Conversations {
    fn default() -> Self {
        Self {
            profiles: Chat::default(),
            products: Chat::default(),
            other_words: TextBox::lines(BOX_ROWS),
            other_file: None,
            pending: None,
            watching: None,
            creations: HashMap::new(),
            legacy_turn: 0,
        }
    }
}

impl Talk {
    pub(super) fn profiles_open(&self) -> bool {
        matches!(self.topic, Some(AgentContext::Profiles(_)))
    }

    pub(crate) fn set_context(&mut self, topic: Option<AgentContext>) {
        if self.profiles_open() != matches!(topic, Some(AgentContext::Profiles(_))) {
            // An unfinished Product specification and its attachment stay out of an
            // unrelated profile conversation, including while the user switches screens.
            std::mem::swap(&mut self.words, &mut self.home.other_words);
            std::mem::swap(&mut self.file, &mut self.home.other_file);
            self.refusal = None;
        }
        self.topic = topic;
    }

    pub(super) fn send_home(&mut self, text: String) -> Vec<Effect> {
        let (scope, mut context) = match &self.topic {
            Some(AgentContext::Profiles(profile)) => {
                let mut context = json!({"scope":PROFILES});
                if let Some(fields) = profile {
                    context["profile"] = fields.clone();
                }
                (PROFILES, context)
            }
            _ => (PRODUCTS, json!({"scope":PRODUCTS})),
        };
        let queued = self.seen.frame.b("home_runs");
        if queued {
            context["queue"] = json!(true);
        } else {
            context["history"] = json!(self.chat(scope).history);
        }
        let mut body = json!({"text":text});
        if let Some((name, contents)) = &self.file {
            if scope != PRODUCTS {
                self.refusal = Some("Files are only available when discussing a Product.".to_owned());
                return Vec::new();
            }
            body["file_name"] = json!(name);
            body["file_text"] = json!(contents);
        }
        self.home.pending = Some(json!({"text":text, "profile":context.get("profile"), "queued":queued}));
        body["home"] = context;
        self.sending = true;
        self.refusal = None;
        vec![Effect::Change { tag: format!("{TAG}home:{scope}"), name: "say".to_owned(), body }]
    }

    pub(super) fn home_answered(&mut self, scope: &str, answer: Result<Value, Refusal>) -> Vec<Effect> {
        self.sending = false;
        let Some(request) = self.home.pending.take() else { return Vec::new() };
        let here = (scope == PROFILES) == self.profiles_open();
        let reply = match answer {
            Ok(reply) => reply,
            Err(error) => {
                if here { self.refusal = Some(error.message); }
                return Vec::new();
            }
        };
        if !request.b("queued") && scope == PRODUCTS {
            self.home.creations.remove(&format!("legacy-{}", self.home.legacy_turn));
            self.home.legacy_turn += 1;
        }
        let chat = self.chat_mut(scope);
        let route = if request.b("queued") {
            let turn = reply.at("turn");
            if !chat.runs.keep(scope, turn) {
                if here { self.refusal = Some("No Run was returned. Check chat history before sending again.".to_owned()); }
                return Vec::new();
            }
            format!("{SUBS}:home:{scope}:{}", turn.s("run"))
        } else {
            chat.history.push(json!({"text":request["text"], "message":reply.s("message")}));
            if chat.history.len() > KEEP {
                chat.history.remove(0);
            }
            chat.proposal = proposal(scope, request.at("profile"), &reply);
            format!("{SUBS}:home:{scope}")
        };
        let (words, file) = if here { (&mut self.words, &mut self.file) } else { (&mut self.home.other_words, &mut self.home.other_file) };
        if words.text() == request.s("text") {
            words.clear();
            *file = None;
        }
        if !here || (request.b("queued") && self.home_scope() != Some(scope)) {
            return Vec::new();
        }
        if scope == PROFILES && self.selection() != request.get("profile").filter(|v| v.is_object()) {
            return Vec::new();
        }
        vec![Effect::Sub(route)]
    }

    fn chat(&self, scope: &str) -> &Chat {
        if scope == PROFILES { &self.home.profiles } else { &self.home.products }
    }

    fn chat_mut(&mut self, scope: &str) -> &mut Chat {
        if scope == PROFILES { &mut self.home.profiles } else { &mut self.home.products }
    }

    fn selection(&self) -> Option<&Value> {
        match &self.topic {
            Some(AgentContext::Profiles(profile)) => profile.as_ref(),
            _ => None,
        }
    }

    fn creation_id(&self, route: &str) -> String {
        route.strip_prefix("products:").map(str::to_owned).unwrap_or_else(|| format!("legacy-{}", self.home.legacy_turn))
    }

    /// Match the browser's idempotency key when revisiting a saved draft, even
    /// from a new terminal. Unnumbered replies use the normal per-press key.
    pub(crate) fn creation_key(tag: &str) -> Option<String> {
        let run = tag.strip_prefix("talk:create:")?.strip_prefix("RUN-")?;
        Some(format!("home-create-RUN-{run}"))
    }

    pub(super) fn review_home(&mut self, route: &str) -> Vec<Effect> {
        let draft = if let Some((scope, run)) = route.split_once(':') {
            self.run_proposal(scope, run)
        } else if (route == PROFILES) == self.profiles_open() {
            self.chat(route).proposal.clone()
        } else {
            None
        };
        let Some(draft) = draft else { return Vec::new() };
        if draft.has("created_product") {
            return Vec::new();
        }
        if draft.has("profile") {
            return vec![Effect::Back, Effect::ReviewHome(draft)];
        }
        let creation = draft.at("creation");
        if creation.b("bring") {
            // Escape returns to the exact Run that offered this import.
            return vec![Effect::ReviewHome(draft)];
        }
        let Some(words) = creation.text("words").filter(|s| !s.trim().is_empty()) else { return Vec::new() };
        let id = self.creation_id(route);
        if matches!(self.home.creations.get(&id), Some(Creation::Saving | Creation::Created(_))) {
            return Vec::new();
        }
        self.home.creations.insert(id.clone(), Creation::Saving);
        vec![Effect::Change {
            tag: format!("{TAG}create:{id}"), name: "make".into(),
            body: json!({"kind":"product", "words":words, "paused":true}),
        }]
    }

    pub(super) fn creation_answered(&mut self, id: &str, answer: Result<Value, Refusal>) -> Vec<Effect> {
        let Some(state) = self.home.creations.get_mut(id) else { return Vec::new() };
        if !matches!(state, Creation::Saving) {
            return Vec::new();
        }
        *state = match answer {
            Ok(made) if made.at("product").has("href") => Creation::Created(made["product"].clone()),
            Ok(_) => Creation::Failed("Check Products before trying again. No Product link was returned.".into()),
            Err(error) => Creation::Failed(error.message),
        };
        if self.seen.products_page && matches!(state, Creation::Created(_)) { vec![Effect::Again] } else { Vec::new() }
    }

    fn home_action(&self, proposal: &Value, route: &str) -> Item {
        let action = format!("{ACTS}review:{route}");
        if proposal.has("profile") {
            return Item::new("Review profile").act(action);
        }
        let open = |product: &Value| Item::new("Open Product").note(product.s("name")).go(product.s("href"));
        if proposal.has("created_product") {
            return open(proposal.at("created_product"));
        }
        if proposal.at("creation").b("bring") {
            return Item::new("Review import").act(action);
        }
        let create = Item::new("Create paused").act(action);
        match self.home.creations.get(&self.creation_id(route)) {
            Some(Creation::Saving) => Item::new("Creating Product…"),
            Some(Creation::Created(product)) => open(product),
            Some(Creation::Failed(message)) => create.under(message),
            None => create,
        }
    }

    pub(super) fn home_screen(&self, scope: &str) -> Screen {
        if let Some((scope, run)) = scope.split_once(':') {
            return self.run_screen(scope, run);
        }
        let chat = self.chat(scope);
        let Some((latest, earlier)) = chat.history.split_last() else {
            return Screen::menu(YOU_AND_PROVOST, Vec::new());
        };
        let mut lines = vec![vec![muted("You")]];
        lines.extend(latest.s("text").lines().map(|line| vec![bold(line)]));
        lines.push(vec![muted("Provost Agent")]);
        lines.extend(latest.s("message").lines().map(|line| vec![t(line)]));
        let mut items = Vec::new();
        if let Some(proposal) = &chat.proposal {
            items.push(self.home_action(proposal, scope));
        }
        if !earlier.is_empty() {
            let rows = earlier.iter().rev().flat_map(|turn| [
                ("You".to_owned(), turn.s("text").to_owned()),
                ("Provost Agent".to_owned(), turn.s("message").to_owned()),
            ]).collect();
            items.push(Item::new(EARLIER).detail(rows));
        }
        Screen::text(YOU_AND_PROVOST, lines).with_items(items)
    }
}

fn proposal(scope: &str, selection: &Value, reply: &Value) -> Option<Value> {
    if scope == PROFILES && reply.at("profile").is_object() {
        let mut profile = reply.at("profile").clone();
        // Never let an edit switch to another executable, or an addition become an edit.
        if selection.is_object() {
            profile.as_object_mut()?.remove("id");
            if let Some(id) = selection.text("id") {
                profile["id"] = json!(id);
            }
        }
        Some(json!({"profile":profile}))
    } else if scope == PRODUCTS && reply.at("created_product").has("href") {
        Some(json!({"created_product":reply.at("created_product")}))
    } else if scope == PRODUCTS && reply.at("creation").is_object() {
        Some(json!({"creation":reply.at("creation")}))
    } else {
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::pages::{products, tokens::testing::with_cx};

    fn submit(talk: &mut Talk, words: &str, reply: Value) -> Value {
        talk.words.set(words);
        let effects = talk.send();
        let [Effect::Change { tag, name, body }] = effects.as_slice() else { panic!("{effects:?}") };
        assert_eq!(name, "say");
        assert_eq!(body["text"], words);
        assert!(!body.has("product") && !body.has("delivery") && !body.has("thrashing"));
        let scope = body["home"].s("scope");
        assert_eq!(talk.answered(tag, Ok(reply)), [Effect::Sub(format!("{SUBS}:home:{scope}"))]);
        body.clone()
    }

    #[test]
    fn product_questions_and_proposals_are_distinct_and_the_last_ten_turns_travel_together() {
        let mut talk = Talk::default();
        talk.moved(&json!({}), &[], &Place::parse("/"));
        talk.file = Some(("brief.md".into(), "Plan offline reading".into()));
        let sent = submit(&mut talk, "What can I do?", json!({"message":"Ask me about planning."}));
        assert_eq!(sent["home"], json!({"scope":"products","history":[]}));
        assert_eq!(sent["file_name"], "brief.md");
        assert_eq!(sent["file_text"], "Plan offline reading");
        let screen = talk.exchange_screen("home:products");
        assert!(screen.words().contains("Ask me about planning.") && !screen.words().contains("Review"));
        assert!(talk.press("review:products").is_empty());
        for n in 0..12 {
            let sent = submit(&mut talk, &format!("Question {n}"), json!({"message":"Answer"}));
            assert!(!sent.has("file_name"));
            assert!(sent["home"].list("history").len() <= KEEP);
        }
        let proposal = json!({"creation":{"words":"A notebook","bring":false}});
        let sent = submit(&mut talk, "Make it", json!({"message":"Your plan is ready.","creation":proposal["creation"]}));
        let history = sent["home"].list("history");
        assert_eq!(history.len(), KEEP);
        assert_eq!(history.first().unwrap(), &json!({"text":"Question 2","message":"Answer"}));
        assert!(talk.exchange_screen("home:products").words().contains("Create paused"));
        let create = talk.press("review:products");
        let [Effect::Change { name, tag, body }] = create.as_slice() else { panic!() };
        assert_eq!(name, "make");
        assert_eq!(body, &json!({"kind":"product","words":"A notebook","paused":true}));
        assert!(Talk::creation_key(tag).is_none());
        assert!(talk.press("review:products").is_empty());
        talk.answered(tag, Ok(json!({"product":{"name":"A notebook","href":"/p/notebook"}})));
        assert!(talk.exchange_screen("home:products").words().contains("Open Product"));
        assert!(talk.press("review:products").is_empty());
        let mut page = products::page(&Place::parse("/"));
        let data = json!({"page":{"profiles":[{"id":"quick","name":"Quick"}]}});
        with_cx(page.as_mut(), "/", &data, |page, cx| {
            submit(&mut talk, "Import", json!({"message":"Ready","creation":{"words":"A notebook","bring":true}}));
            assert!(talk.exchange_screen("home:products").words().contains("Review import"));
            assert!(page.screen(cx, "make").is_none());
            let effects = talk.press("review:products");
            let [Effect::ReviewHome(draft)] = effects.as_slice() else { panic!() };
            assert_eq!(page.answered("home:review", Ok(draft.clone()), cx), [Effect::Sub("make".into())]);
            assert_eq!(page.text("make:words").unwrap().text(), "A notebook");
            assert!(page.screen(cx, "make").unwrap().words().contains("Bring it in"));
            page.press("make:cancel", cx);
        });
    }

    #[test]
    fn profile_turns_do_not_share_product_words_attachments_or_history() {
        let mut talk = Talk::default();
        talk.moved(&json!({}), &[], &Place::parse("/"));
        submit(&mut talk, "Plan a notebook", json!({"message":"Tell me more."}));
        talk.words.set("Unsent Product notes");
        talk.file = Some(("notes.txt".into(), "A spec".into()));
        talk.moved(&json!({}), &[], &Place::parse("/agents"));
        talk.set_context(Some(AgentContext::Profiles(None)));
        talk.mine = Some(vec![]);
        assert!(talk.cannot_speak().is_none() && talk.words.is_empty());
        let sent = submit(&mut talk, "Which model?", json!({"message":"Use the default."}));
        assert_eq!(sent["home"], json!({"scope":"profiles","history":[]}));
        assert!(!sent.has("file_text"));
        assert!(talk.press("review:profiles").is_empty());
        let selected = json!({"id":"first","name":"Daily","command":"claude"});
        talk.set_context(Some(AgentContext::Profiles(Some(selected.clone()))));
        let sent = submit(&mut talk, "Use codex", json!({"message":"Review my changes.","profile":{"id":"second","name":"Daily","command":"codex"}}));
        assert_eq!(sent["home"], json!({"scope":"profiles","profile":selected,"history":[{"text":"Which model?","message":"Use the default."}]}));
        assert!(talk.exchange_screen("home:profiles").words().contains("Review profile"));
        assert_eq!(talk.press("review:profiles"), [Effect::Back, Effect::ReviewHome(json!({
            "profile":{"id":"first","name":"Daily","command":"codex"}
        }))]);
        talk.set_context(None);
        assert_eq!(talk.words.text(), "Unsent Product notes");
        assert_eq!(talk.file.unwrap().0, "notes.txt");
    }
}
