//! Conversations before a Product is selected. A capable kernel owns the queue and
//! history. Only a person opening a proposal reaches a Save or Start action.

mod history;

use super::*;

const KEEP: usize = 10;
const PROFILES: &str = "profiles";
const PRODUCTS: &str = "products";

#[derive(Default)]
struct Chat {
    runs: history::Runs,
    // Older kernels ask the terminal to carry the previous ten exchanges.

    history: Vec<Value>,
    proposal: Option<Value>,
}

pub(super) struct Conversations {
    profiles: Chat,
    products: Chat,
    other_words: TextBox,
    other_file: Option<(String, String)>,
    pending: Option<Value>,
    watching: Option<&'static str>,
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

    pub(super) fn review_home(&self, scope: &str) -> Vec<Effect> {
        if let Some((scope, run)) = scope.split_once(':') {
            return self.review_run(scope, run);
        }
        if (scope == PROFILES) != self.profiles_open() {
            return Vec::new();
        }
        let Some(proposal) = &self.chat(scope).proposal else { return Vec::new() };
        vec![Effect::Back, Effect::ReviewHome(proposal.clone())]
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
            items.push(review_item(proposal, scope));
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
    } else if scope == PRODUCTS && reply.at("creation").is_object() {
        Some(json!({"creation":reply.at("creation")}))
    } else {
        None
    }
}

fn review_item(proposal: &Value, route: &str) -> Item {
    let label = if proposal.has("profile") {
        "Review profile"
    } else if proposal.at("creation").b("bring") {
        "Review import"
    } else {
        "Review new Product"
    };
    Item::new(label).act(format!("{ACTS}review:{route}"))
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
        assert!(talk.exchange_screen("home:products").words().contains("Review new Product"));
        assert_eq!(talk.press("review:products"), [Effect::Back, Effect::ReviewHome(proposal)]);
        let mut page = products::page(&Place::parse("/"));
        let data = json!({"page":{"profiles":[{"id":"quick","name":"Quick"}]}});
        with_cx(page.as_mut(), "/", &data, |page, cx| {
            for (bring, label) in [(true, "Review import"), (false, "Review new Product")] {
                submit(&mut talk, "Plan", json!({"message":"Ready","creation":{"words":"A notebook","bring":bring}}));
                assert!(talk.exchange_screen("home:products").words().contains(label));
                assert!(page.screen(cx, "make").is_none());
                let effects = talk.press("review:products");
                let [Effect::Back, Effect::ReviewHome(draft)] = effects.as_slice() else { panic!() };
                assert_eq!(page.answered("home:review", Ok(draft.clone()), cx), [Effect::Sub("make".into())]);
                assert_eq!(page.text("make:words").unwrap().text(), "A notebook");
                assert!(page.screen(cx, "make").unwrap().words().contains(if bring { "Bring it in" } else { "Start it" }));
                page.press("make:cancel", cx);
            }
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
