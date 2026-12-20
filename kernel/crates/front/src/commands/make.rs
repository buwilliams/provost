//! `make`: a Product (new from his words or a spec, brought in from where
//! it is, or restored from a remote that carries its record), an Outcome, a
//! Release, a Feature or a Task; or a variation of the Product, an Outcome
//! or a Feature (`lines`). Only a name is needed; nothing is collected up
//! front. Made from his words alone, a thing is named by their first line,
//! and the words are kept at it as his first words there.

use crate::acts;
use crate::events::Event;
use crate::list::{opt, req, CommandKind, CommandSpec, FieldType, Who, CAUSE, LINE};
use crate::path::{Call, Caller, Front};
use crate::refusal::{Code, Refusal};
use crate::words;
use provost_model::{
    kind, BringFrom, Entry, EntryThing, Extra, Intervention, Line, MakeInput, Product, Raw, Reply, ReplyBy, Say, SayFrom, ThingRef, BRING_ID, MAIN_LINE,
};
use provost_store::git::BranchMade;
use provost_store::product::{remote_carries_record, remove_unlisted};
use provost_store::{ProductRow, ProductStore, StoreError};
use serde::Serialize;
use serde_json::{json, Value};

inventory::submit! {
    CommandSpec {
        name: "make",
        who: Who::AgentOrOwner,
        kind: CommandKind::Changes,
        built: true,
        fields: &[
            req("kind", FieldType::Text, "product, outcome, release, feature, task or variation"),
            opt("name", FieldType::Text, "its name; a thing made from his words may leave it out (their first line; for a Product brought in, the last part of where it is)"),
            opt("words", FieldType::Text, "his alone, typed by him on the HUD: his words that make it, kept exactly at the new thing; for a new Product, his words or the spec he pasted. An agent names its `cause` instead"),
            opt("discover", FieldType::Bool, "open a blank Product or study an imported repository without planning work"),
            opt("bring_in", FieldType::Bool, "a new Product: bring in one that exists; where it is is taken from his words, or named as remote"),
            opt("product", FieldType::Id, "the Product it is made in; none for a new Product"),
            opt("text", FieldType::Text, "what it is, in a few words"),
            opt("remote", FieldType::Text, "a new Product's remote: a git address or path; none: a repository of Provost's stands in and it is on this machine only"),
            opt("main_branch", FieldType::Text, "the working branch, separate from the trusted destination main. Defaults to provost-work for a spec, provost-main-line for an import with a default branch, main for a name-only record"),
            opt("paused", FieldType::Bool, "Start paused for planning. Holds autonomous work until the owner chooses Start."),
            opt("halted", FieldType::Bool, "a Product started from his words or brought in: it is made halted. Its study and the run that formalizes it run; no work starts and no line is woken until he resumes it"),
            opt("agent_profile", FieldType::Id, "a new Product: copy this Agent profile's settings. A restored Product keeps its own settings"),
            opt("agent", FieldType::Text, "a new Product: the coding agent its sessions run on, by its name in Provost's list; with none, Provost's default"),
            opt("billing", FieldType::Text, "Product billing for new sessions: subscription or metered (pay as you go)"),
            opt("agent_model", FieldType::Text, "the Product's model name for new sessions, set by the owner"),
            opt("agent_command", FieldType::Text, "a new Product: the command that coding agent is started by, a program's name or its path; with none, the tool's own"),
            opt("take_over", FieldType::Bool, "a Product whose remote already carries a record held by another Provost: take it over"),
            opt("outcome", FieldType::Id, "a Feature or Task's Outcome"),
            opt("release", FieldType::Id, "a Feature or Task's Release"),
            opt("starts", FieldType::Day, "the day a Release starts"),
            opt("due", FieldType::Day, "the day a Release is due"),
            opt("cap_cents", FieldType::Number, "a Release's cap, in whole cents"),
            opt("features", FieldType::Json, "the Features a Task serves: a list of ids"),
            opt("loop", FieldType::Id, "the loop a Task belongs to"),
            opt("role", FieldType::Text, "a Task's role"),
            opt("of", FieldType::Id, "a variation: the Outcome or the Feature it is of; none: the Product"),
            LINE,
            CAUSE,
        ],
        about: "Makes a Product, an Outcome, a Release, a Feature or a Task; or starts a variation of the Product, an Outcome or a Feature from his words.",
        run,
    }
}

fn run(front: &Front, call: &Call) -> Result<Value, Refusal> {
    const PRODUCTS_OWN: [&str; 11] = ["discover", "billing", "remote", "main_branch", "take_over", "bring_in", "halted", "agent_model", "agent", "agent_command", "agent_profile"];
    if call.flag("paused") {
        if call.caller != Caller::Owner && !front.his_by_turn(&call.caller, crate::command("pause").unwrap()) {
            return Err(Refusal::not_allowed("Only the owner may pause work."));
        }
        if call.flag("halted") || !matches!(call.text("kind"), Some("product" | "outcome" | "release" | "feature")) {
            return Err(Refusal::invalid("paused", "Start paused applies to a Product, Outcome, Release or Feature. Choose either paused or halted."));
        }
    }
    match call.text("kind") {
        Some("product") => make_product(front, call),
        Some("variation") => crate::lines::make(front, call),
        Some("outcome" | "release" | "feature" | "task") => {
            if let Some(field) = PRODUCTS_OWN.iter().find(|field| call.input.contains_key(**field)) {
                return Err(Refusal::invalid(field, format!("only a new Product takes \"{field}\"")));
            }
            if call.input.contains_key("of") {
                return Err(Refusal::invalid("of", "only a variation is \"of\" a thing"));
            }
            let his_words = his_words(call)?;
            let mut fields = call.input.clone();
            fields.remove("words");
            fields.remove("paused");
            if !fields.contains_key("name") {
                // Made from his words alone: their first line is its name.
                let name = his_words.and_then(words::name_from_words).ok_or_else(|| Refusal::invalid("name", "a name is needed, or his words to take it from"))?;
                fields.insert("name".to_owned(), json!(name));
            }
            let input: MakeInput = serde_json::from_value(Value::Object(fields)).map_err(|error| crate::path::bad_shape(&error))?;
            let answer = front.change(call, |draft| {
                // A Release's dates and its cap are his, made as much as changed: a worker's token sets none.
                if call.text("kind") == Some("release") && (input.starts.is_some() || input.due.is_some() || input.cap_cents.is_some()) {
                    words::his_words_cause(draft, call.text("cause"), "a date or a cap")?;
                }
                let mut answer = acts::make(draft, input)?;
                if call.flag("paused") {
                    crate::planning::set(draft, answer["id"].as_str().ok_or_else(|| Refusal::internal("A new item needs an id"))?, true)?;
                    answer["paused"] = json!(true);
                }
                let said = match (his_words, answer["kind"].as_str(), answer["id"].as_str(), answer["thing"]["name"].as_str()) {
                    (Some(his_words), Some(thing_kind), Some(id), Some(name)) => {
                        Some(words::keep_made(draft, his_words, ThingRef { kind: thing_kind.to_owned(), id: id.to_owned() }, name)?)
                    }
                    _ => None,
                };
                answer["say"] = json!(said);
                Ok(answer)
            })?;
            // "+ New Release" invites its budget and its dates in his words: where it was made with
            // none, a turn of Provost reads his words and sets what they give.
            let bare = ["starts", "due", "cap_cents"].iter().all(|field| answer["thing"][field].is_null());
            if let (Some("release"), Some(say), true) = (call.text("kind"), answer["say"].as_str(), bare) {
                front.turn_on_words_that_made(call.product()?, call.line(), say)?;
            }
            // His words that made it reach the work with the thing itself: a Feature or a Task made wakes the
            // line where it owes work, and the session's agent package carries his words since the last one.
            Ok(answer)
        }
        Some(other) => Err(Refusal::invalid("kind", format!("\"{other}\" is not a kind to make: product, outcome, release, feature, task or variation"))),
        None => Err(Refusal::invalid("kind", "which kind of thing?")),
    }
}

/// His words that make the thing, where the call carries them. They are his:
/// an agent's token never speaks for him.
fn his_words(call: &Call) -> Result<Option<&str>, Refusal> {
    let Some(his_words) = call.text("words") else { return Ok(None) };
    if call.caller.is_agent() {
        return Err(Refusal::not_allowed("\"words\" are his own words, typed by him on the HUD; an agent names its cause instead: `--cause <the id of his words, such as SAY-12, or why>`"));
    }
    words::check_words("words", his_words)?;
    Ok(Some(his_words))
}

/// A Product's id, from its name: "Lantern 2" is "lantern-2".
pub(super) fn slug(name: &str) -> String {
    let mut slug = String::new();
    for letter in name.chars().flat_map(char::to_lowercase) {
        if letter.is_ascii_lowercase() || letter.is_ascii_digit() {
            slug.push(letter);
        } else if !slug.is_empty() && !slug.ends_with('-') {
            slug.push('-');
        }
    }
    slug.truncate(40);
    slug.trim_end_matches('-').to_owned()
}

fn raw<T: Serialize>(value: &T) -> Result<Raw, Refusal> {
    serde_json::to_value(value).and_then(serde_json::from_value).map_err(Refusal::internal)
}

fn product_json(id: &str, name: &str) -> Value {
    json!({ "id": id, "name": name, "href": format!("/p/{id}") })
}

/// Names a Product may not take: its folder under `work/` would be one of Provost's own.
const NOT_A_PRODUCTS: [&str; 5] = ["streams", "runs", "claude", "agent", "runner-heartbeat"];

/// A new Product from his words or a spec, a Product brought in from where
/// it is, or one restored from a remote that carries its record. His alone.
/// One box of words is all that is asked: the name is taken from them, and
/// for a Product brought in, so is the place.
pub(super) fn make_product(front: &Front, call: &Call) -> Result<Value, Refusal> {
    make_product_with_brief(front, call, None)
}

/// The Agent can supply a name and a brief. Only the owner can choose to
/// start work, change the agent, or import a repository. Keep the original
/// request in the conversation, separate from the generated specification.
pub(super) fn from_chat(front: &Front, name: &str, request: &str, brief: &str, key: String) -> Result<Value, Refusal> {
    let input = json!({"kind":"product", "name":name, "words":request, "paused":true});
    let call = Call {
        caller: Caller::Owner,
        spec: crate::command("make").unwrap(),
        input: input.as_object().unwrap().clone(),
        key: Some(key),
        happened_ms: None,
        now_ms: front.now_ms(),
        signed_in_ms: None,
        main_line: MAIN_LINE,
    };
    make_product_with_brief(front, &call, Some(brief))
}

fn make_product_with_brief(front: &Front, call: &Call, brief: Option<&str>) -> Result<Value, Refusal> {
    if call.caller.is_agent() {
        return Err(Refusal::not_allowed("a Product is made by him, on the HUD, never with a token"));
    }
    if call.input.contains_key("product") {
        return Err(Refusal::invalid("product", "a new Product is in no other Product"));
    }
    if let Some(field) = ["of", "line"].into_iter().find(|field| call.input.contains_key(*field)) {
        return Err(Refusal::invalid(field, format!("a new Product takes no \"{field}\"")));
    }
    let key = call.key.as_deref().ok_or_else(|| Refusal::new(Code::KeyMissing, "a change must carry a key"))?;
    let _one_at_a_time = front.making();
    if let Some(first) = front.home_answer(key) {
        return Ok(first);
    }
    acts::texted(&call.text("text").map(str::to_owned))?;
    if call.text("words").is_some_and(|words| words.trim().is_empty()) {
        return Err(Refusal::invalid_because("words", "empty", "there are no words here: say what it is, or where it is and what you want"));
    }
    let his_words = his_words(call)?;
    let bring_in = call.flag("bring_in");
    let given = call.text("remote").map(str::trim).filter(|remote| !remote.is_empty());
    // Where it is: named outright, or, for a Product brought in, the first word of his that is a path or a git address.
    let discover = call.flag("discover");
    if discover && (his_words.is_some() || bring_in != given.is_some() || call.flag("halted")) {
        return Err(Refusal::invalid("discover", "Open a blank Product or provide a repository with bring_in and remote."));
    }
    let place = match (given, bring_in, his_words) {
        (Some(remote), _, _) => Some(remote.to_owned()),
        (None, true, None) => return Err(Refusal::invalid_because("words", "empty", "say where it is and what you want of it")),
        (None, true, Some(his_words)) => Some(crate::bring::place_in(his_words).ok_or_else(|| {
            Refusal::invalid_because("words", "no_place", "No place was found in your words. Say where it is: a path on this machine, or a git address.")
        })?),
        (None, false, _) => None,
    };
    let remote = match (&place, given) {
        (Some(place), _) if discover => Some(crate::bring::place_for_git(place)),
        (Some(place), None) => Some(crate::bring::place_for_git(place)),
        (place, _) => place.clone(),
    };
    let named = call.text("name").map(str::trim).filter(|name| !name.is_empty()).map(str::to_owned);
    // The creation lock covers both choosing a free name and registering it.
    let named = if discover && !bring_in && named.is_none() {
        let mut name = "Untitled Product".to_owned();
        for n in 2.. {
            let id = slug(&name);
            if front.own().product(&id)?.is_none() && !front.home().repo(&id).exists() && !front.home().work().join(&id).exists() {
                break;
            }
            name = format!("Untitled Product {n}");
        }
        Some(name)
    } else { named };
    let name = named
        .or_else(|| place.as_deref().filter(|_| bring_in).and_then(crate::bring::name_of_place))
        .or_else(|| his_words.and_then(crate::bring::product_name_from_words))
        .ok_or_else(|| Refusal::invalid("name", "a Product needs a name: give one, or words to take it from"))?;
    acts::named(&name)?;
    let answer = match &remote {
        Some(remote) if remote_carries_record(remote)? => {
            // A Product that is restored has its record already: nothing of it is studied, and its halt is the one its record holds.
            if let Some(field) = BRINGS_OWN.into_iter().find(|field| call.input.contains_key(*field)) {
                return Err(Refusal::invalid_because(field, "restored", format!("that place carries a Product's record already, so it is restored and not brought in: it takes no \"{field}\"")));
            }
            // A profile is a default for new Products only. A restore ignores
            // the form's selection and preserves the whole recorded choice.
            if let Some(field) = ["billing", "agent", "agent_command", "agent_model"].into_iter().find(|field| call.input.contains_key(*field)) {
                return Err(Refusal::invalid_because(field, "restored", format!("that place carries a Product's record already, so it is restored with the coding agent its record names: it takes no \"{field}\"; change it on Configure once it is here")));
            }
            if call.flag("paused") {
                return Err(Refusal::invalid("paused", "This repository already has a Product record. Restoring it preserves its recorded pauses. No work was started."));
            }
            let mut answer = restore(front, call, remote)?;
            answer["bring"] = Value::Null;
            answer
        }
        _ => {
            // One place is one Product here: brought in twice, the two would write one record on its remote.
            if let Some(remote) = &remote {
                let same = |known: &str| known.trim_end_matches('/') == remote.trim_end_matches('/');
                if let Some(there) = front.own().products()?.into_iter().find(|row| row.remote.as_deref().is_some_and(same)) {
                    let message = format!("That place is here already, as the Product {} ({}). Open that one; one place is brought in once.", there.name, there.id);
                    return Err(Refusal::invalid_because("words", "already_here", message).with(json!({ "field": "words", "reason": "already_here", "product": there.id })));
                }
            }
            make_new(front, call, &name, New { remote: remote.as_deref(), place, bring_in, his_words, brief }, key)?
        }
    };
    front.keep_home_answer(key, &answer);
    front.events().send(Event::Products);
    Ok(answer)
}

/// What only a Product started from his words or brought in takes: being made halted.
const BRINGS_OWN: [&str; 1] = ["halted"];

/// The branch a Product brought in is worked on where he names none: a new one beside the repository's own
/// main (item 195), which takes the work when a Release reaches quality (item 179). His name for it is
/// "provost/main-line" (item 225). It is written with a hyphen, because the same remote holds Provost's own
/// branch `provost`, and git keeps no branch `provost/<anything>` beside a branch `provost`.
pub const WORK_BRANCH: &str = "provost-main-line";

/// What a new Product is made from.
struct New<'a> {
    /// Its remote, as git is given it; none: a repository of Provost's stands in.
    remote: Option<&'a str>,
    /// Where it is, as he said it.
    place: Option<String>,
    bring_in: bool,
    his_words: Option<&'a str>,
    /// A specification prepared by the Agent in a Products conversation.
    brief: Option<&'a str>,
}

fn make_new(front: &Front, call: &Call, name: &str, new: New, key: &str) -> Result<Value, Refusal> {
    let New { remote, place, bring_in, his_words, brief } = new;
    let id = slug(name);
    if id.is_empty() {
        return Err(Refusal::invalid("name", "a Product's name needs a letter or a digit (a to z, 0 to 9) to make its id from"));
    }
    if NOT_A_PRODUCTS.contains(&id.as_str()) {
        return Err(Refusal::invalid("name", format!("\"{id}\" is a folder of Provost's own; give this Product another name")));
    }
    let dir = front.home().repo(&id);
    if front.own().product(&id)?.is_some() {
        return Err(Refusal::invalid("name", format!("a Product with the id \"{id}\" is here already; give this one another name")));
    }
    let work = front.home().work().join(&id);
    // A name can come from an Agent. Never infer that an unregistered path
    // belongs to us or discard its contents just because the name matches.
    for path in [&dir, &work] {
        match std::fs::symlink_metadata(path) {
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => (),
            _ => return Err(Refusal::invalid("name", format!("The path for \"{id}\" is unavailable. Give this Product another name."))),
        }
    }
    // The branch the repository of a Product brought in itself names as its main one.
    let theirs = match remote {
        Some(remote) if bring_in => provost_store::git::default_branch(remote)?,
        _ => None,
    };
    let main_branch = match (call.text("main_branch").map(str::trim).filter(|branch| !branch.is_empty()), &theirs) {
        (Some(branch), _) => branch.to_owned(),
        // With none named, a Product brought in works on a work branch of its own, never on the repository's own main.
        (None, Some(_)) => WORK_BRANCH.to_owned(),
        // A new spec gets a working branch before its first agent starts.
        // A name-only record can still describe an existing direct-main project.
        (None, None) if his_words.is_some() || call.flag("discover") => "provost-work".to_owned(),
        (None, None) => "main".to_owned(),
    };
    if main_branch.starts_with('-') || main_branch.contains(char::is_whitespace) {
        return Err(Refusal::invalid("main_branch", "that is not a branch's name"));
    }
    if main_branch == provost_store::git::BRANCH || main_branch.starts_with("variation-") {
        return Err(Refusal::invalid("main_branch", format!("\"{main_branch}\" is a name Provost keeps for itself; give the work another branch")));
    }
    // Whether it is made halted: only where there is such work.
    let from_words_or_place = bring_in || his_words.is_some();
    if let Some(field) = BRINGS_OWN.into_iter().find(|field| call.input.contains_key(*field)).filter(|_| !from_words_or_place) {
        return Err(Refusal::invalid(field, format!("only a Product started from his words or brought in takes \"{field}\"")));
    }
    let halted = call.flag("halted");
    // The coding agent its sessions run on, where he names one as he makes it: the study starts before
    // Configure can be reached. Checked before anything is made.
    let default = if ["agent_profile", "agent", "agent_command", "agent_model"].iter().any(|field| call.input.contains_key(*field)) {
        None
    } else {
        Some(front.installation_agent()?).filter(|agent| agent.profile.is_some())
    };
    let (agent, agent_command, agent_model) = if let Some(id) = call.text("agent_profile") {
        if let Some(field) = ["agent", "agent_command", "agent_model", "billing"].into_iter().find(|field| call.input.contains_key(*field)) {
            return Err(Refusal::invalid(field, format!("Choose an Agent profile or supply \"{field}\" separately.")));
        }
        let profile = super::agents::profile(front, id)?;
        let selected = super::agents::resolve(front, &profile)?;
        (Some(selected.tool.name.to_owned()), Some(selected.program), selected.model)
    } else if let Some(selected) = &default {
        (Some(selected.tool.name.to_owned()), Some(selected.program.clone()), selected.model.clone())
    } else {
        let agent = call.text("agent").map(str::trim).filter(|agent| !agent.is_empty());
        if let Some(agent) = agent {
            crate::tools::known(&front.settings().tools, agent)?;
        }
        let command = call.text("agent_command").map(str::trim).filter(|command| !command.is_empty());
        if command.is_some_and(|command| command.contains(['\n', '\r', '\0'])) {
            return Err(Refusal::invalid("agent_command", "the command a coding agent is started by is one line: a program's name or its path"));
        }
        (agent.map(str::to_owned), command.map(str::to_owned), call.text("agent_model").map(crate::tools::model).transpose()?)
    };
    let product = Product {
        feedback: provost_model::FeedbackPolicy::Analyze,
        id: id.clone(),
        name: name.to_owned(),
        text: call.text("text").map(str::to_owned),
        remote: remote.map(str::to_owned),
        main_branch: main_branch.clone(),
        loop_label: "loop".to_owned(),
        dev_forms: Vec::new(),
        machines: Vec::new(),
        speed_kinds: None,
        cap_cents: None,
        agent,
        billing: call.text("billing").map(crate::tools::billing).transpose()?.unwrap_or(front.settings().billing),
        agent_model,
        agent_command,
    };
    let main_line = Line::first(&main_branch);

    // The row in the list first, then the clone and its entries (section 12): if the kernel
    // goes down between them, the next start finds the row and clears what was half made.
    let row = ProductRow { id: id.clone(), name: name.to_owned(), remote: remote.map(str::to_owned), dir: dir.display().to_string(), made_ms: call.now_ms };
    front.own().add_product(&row)?;
    // Whatever fails from here on, only this machine's folders go: a failed making never touches the remote.
    let unmake = |refusal: Refusal| {
        let mut left = Vec::new();
        if let Err(error) = front.own().remove_product(&id) {
            left.push(format!("its row in the list could not be taken out again: {error}"));
        }
        for folder in [&dir, &work] {
            if let Err(error) = remove_unlisted(folder) {
                left.push(format!("what was half-made could not be cleared away: {error}"));
            }
        }
        match left.is_empty() {
            true => refusal,
            false => Refusal::internal(format!("{}; and {}", refusal.message, left.join("; and "))),
        }
    };
    // From his words with no remote: a bare repository under work/ stands in for it until he attaches one.
    let on_stand_in = remote.is_none() && (his_words.is_some() || call.spec.name == "source");
    let made = match remote {
        Some(remote) => ProductStore::make_new(&dir, Some(remote), front.provost(), front.limits(), call.now_ms),
        None if !on_stand_in => ProductStore::make_new(&dir, None, front.provost(), front.limits(), call.now_ms),
        None => {
            let stand_in = provost_store::git::stand_in(&front.home().work(), &id);
            provost_store::git::make_stand_in(&stand_in, &main_branch)
                .and_then(|()| ProductStore::make_new_on_stand_in(&dir, &stand_in, front.provost(), front.limits(), call.now_ms))
        }
    };
    let mut store = match made {
        Ok(store) => store,
        Err(error) => return Err(unmake(error.into())),
    };
    // A Product brought in: its code is fetched into the kernel's clone, which only reads it.
    // Worked on a branch beside the repository's own main one, that one is left alone from here on;
    // a work branch the repository does not have is made there now, as a name for the commit its
    // main branch is at, so every working copy starts on it and nothing lands anywhere else.
    let talk = store.code_talk().filter(|_| bring_in);
    let apart_from = theirs.clone().filter(|theirs| *theirs != main_branch);
    let mut branch_made_at = None;
    if let Some(talk) = &talk {
        let fetched = (|| -> Result<(), Refusal> {
            if let Some(theirs) = &apart_from {
                talk.fetch_code_first(&[theirs])?;
                match talk.make_branch(theirs, &main_branch)? {
                    BranchMade::Made(commit) => branch_made_at = Some(commit),
                    BranchMade::There(_) => {}
                    BranchMade::NoBase => return Err(Refusal::invalid_because("main_branch", "no_base", format!("the repository has no branch {main_branch}, and none could be made: its own {theirs} could not be fetched"))),
                }
            }
            Ok(talk.fetch_code_first(&[&main_branch])?)
        })();
        if let Err(refusal) = fetched {
            let refusal = undo_branch(talk, &main_branch, branch_made_at.is_some(), refusal);
            drop(store);
            return Err(unmake(refusal));
        }
    }
    // The store wrote change 1: this Provost holds the Product. The Product's own entry is next.
    let thing = |thing_kind: &str, id: &str, state: Raw| EntryThing {
        kind: thing_kind.to_owned(),
        id: id.to_owned(),
        rev: 1,
        gone: false,
        state,
        extra: Extra::default(),
    };
    let from = match (bring_in, his_words) {
        (true, _) => Some(BringFrom::Repository),
        (false, Some(_)) => Some(BringFrom::Spec),
        (false, None) => None,
    };
    // His words that made it are its first words: kept at the Product, with the program's reply.
    // No turn is started on them: studying and formalizing a new Product is work of its own.
    // A folder someone works in, with the main branch checked out: git refuses a push to that branch.
    let checked_out = bring_in
        && place.as_deref().is_some_and(|place| std::path::Path::new(&crate::bring::place_for_git(place)).join(".git").exists())
        && remote.and_then(|remote| provost_store::git::default_branch(remote).ok().flatten()).as_deref() == Some(main_branch.as_str());
    let first_words = his_words.map(|his_words| {
        let at = ThingRef { kind: kind::PRODUCT.to_owned(), id: id.clone() };
        let say = Say {
            id: "SAY-1".to_owned(),
            line: MAIN_LINE,
            text: his_words.to_owned(),
            said_ms: call.now_ms,
            from: SayFrom::Hud,
            level: at.clone(),
            at: Some(at),
            ask: None,
            pointed: None,
            outside: false,
            taken_back_ms: None,
            turn: None,
            release_on_start: false,
            delivery: None,
            thrashing: false,
            view_run: None,
        };
        let text = match from {
            _ if call.flag("paused") => format!("Made {name}, paused for planning. Your instructions are saved. Choose Start when you want agents to begin."),
            Some(BringFrom::Repository) => {
                let mut here = format!("{name} is here. Provost studies it as it stands, changing no code, then puts it into its format; what it makes of it is yours to confirm.");
                if let Some(theirs) = &apart_from {
                    let made = if branch_made_at.is_some() { format!("which Provost made from {theirs} as it is now") } else { "which was there already".to_owned() };
                    here = format!("{here} It is worked on the branch {main_branch}, {made}: every working copy and every landing is on {main_branch}. {theirs} is left as it is. Review checked updates to main from Overview.");
                }
                if halted {
                    here = format!("{here} It is paused from the start, as you asked: it is studied and put into Provost's format, and no work starts until you press Start.");
                }
                if checked_out {
                    format!("{here} It was taken from a folder that has {main_branch} checked out, and git refuses a push to a branch that is checked out: the agents' work cannot land there while it is so. Give it a remote that takes pushes (the ask says how) and the work can land; the folder is left as it is.")
                } else {
                    here
                }
            }
            _ if halted => format!("Made {name}, paused from the start as you asked. Your words are kept as its first document; Provost makes its first Features and Tasks from them, and no work starts until you press Start."),
            _ => format!("Made {name}. Your words are kept as its first document; Provost makes its first Features and Tasks from them."),
        };
        let reply = Reply {
            id: "RPL-1".to_owned(),
            line: MAIN_LINE,
            say: say.id.clone(),
            at_ms: call.now_ms,
            by: ReplyBy::Program,
            text,
            will: None,
            intervention: Intervention::None,
            placed: None,
            hand_on: false,
            offers: Vec::new(),
            run: None,
        };
        (say, reply)
    });
    let said = first_words.as_ref().map(|(say, _)| say.id.clone());
    let bring = from.map(|from| provost_model::Bring {
        study_only: call.flag("discover"),
        apart_from: apart_from.clone(),
        branch_made_at: branch_made_at.clone(),
        ..crate::bring::new_row(from, place.clone(), his_words.unwrap_or_default(), said.clone(), call.now_ms)
    });
    let spec = brief.or(his_words).filter(|_| from == Some(BringFrom::Spec));
    let who = call.caller.who();
    let mut numbers = Vec::new();
    let written = (|| -> Result<Value, Refusal> {
        let n = store.record().copy().next("change")?;
        let mut answer = json!({ "change": n, "product": product_json(&id, name), "restored": false, "say": said });
        if let Some(theirs) = &apart_from {
            // The bring-in's answer says where the work goes: on a branch beside the repository's own main.
            answer["branch"] = json!(main_branch);
            answer["apart_from"] = json!(theirs);
            answer["branch_made"] = json!(branch_made_at.is_some());
        }
        let mut things = vec![thing(kind::PRODUCT, &id, raw(&product)?), thing(kind::LINE, &MAIN_LINE.to_string(), raw(&main_line)?)];
        if call.flag("paused") {
            let pause = provost_model::Pause { from_ms: call.now_ms, ..Default::default() };
            things.push(thing(kind::PAUSE, &crate::draft::pause_id(call.now_ms), raw(&pause)?));
            answer["paused"] = json!(true);
        }
        if let Some((say, reply)) = &first_words {
            things.push(thing(kind::SAY, &say.id, raw(say)?));
            things.push(thing(kind::REPLY, &reply.id, raw(reply)?));
        }
        if let Some(bring) = &bring {
            things.push(thing(kind::BRING, BRING_ID, raw(bring)?));
        }
        if halted {
            // Made halted: held from its first entry, so nothing is woken between its load and his word.
            let hold = crate::bring::hold_from_the_start(call.now_ms);
            things.push(thing(kind::HOLD, &crate::draft::hold_id(hold.from_ms), raw(&hold)?));
        }
        // A new Product with no remote raises no ask and is counted nowhere as needing him ("Collect nothing up
        // front"): its own page says in one quiet line that it is on this machine only, with where to attach one.
        if checked_out {
            // Its first ask: work cannot land where it was taken from. It holds the work, which could only fail there.
            let ask = crate::bring::checked_out_ask("ASK-1", MAIN_LINE, &product, call.now_ms);
            things.push(thing(kind::ASK, &ask.id, raw(&ask)?));
        }
        let entry = Entry {
            n,
            line: MAIN_LINE,
            at_ms: call.now_ms,
            happened_ms: None,
            who: who.clone(),
            command: call.spec.name.to_owned(),
            key: Some(key.to_owned()),
            cause: call.text("cause").map(str::to_owned),
            things,
            changed: Vec::new(),
            answer: raw(&answer)?,
            extra: Extra::default(),
        };
        store.add(&entry)?;
        numbers.push((n, call.spec.name.to_owned(), id.clone()));
        if let Some(spec) = spec {
            // His words or his spec are the new Product's first document.
            let n = store.record().copy().next("change")?;
            let entry = Entry {
                n,
                line: MAIN_LINE,
                at_ms: call.now_ms,
                happened_ms: None,
                who: if brief.is_some() { provost_model::Who::of(provost_model::WhoKind::Provost) } else { who.clone() },
                command: "spec write".to_owned(),
                key: None,
                cause: Some(if brief.is_some() { "Provost Agent specification from SAY-1" } else { "his words that made the Product (SAY-1)" }.to_owned()),
                things: Vec::new(),
                changed: Vec::new(),
                answer: Raw::Null,
                extra: Extra::default(),
            };
            store.write_spec(MAIN_LINE, crate::bring::SPEC_DOC, spec, None, call.now_ms, |_| entry)?;
            numbers.push((n, "spec write".to_owned(), crate::bring::SPEC_DOC.to_owned()));
        }
        Ok(answer)
    })();
    let mut answer = match written {
        Ok(answer) => answer,
        Err(refusal) => {
            let refusal = match &talk {
                Some(talk) => undo_branch(talk, &main_branch, branch_made_at.is_some(), refusal),
                None => refusal,
            };
            drop(store);
            return Err(unmake(refusal));
        }
    };
    answer["record"] = json!(store.record_state());
    front.note_said(&id, &mut store);
    front.hold(&id, store);
    if let Some(profile) = call.text("agent_profile").or_else(|| default.as_ref()?.profile.as_deref()) {
        front.own().select_profile(&id, profile)?;
    }
    answer["bring"] = front.read(&id, |store| {
        let seen = crate::frame::Seen::now(front, store, MAIN_LINE)?;
        serde_json::to_value(crate::bring::shown(front, store, &seen)?).map_err(Refusal::internal)
    })?;
    for (n, command, named) in numbers {
        front.events().send(Event::Change { product: id.clone(), n, line: MAIN_LINE, command, things: vec![named] });
    }
    // The runner follows the rows: a Product to study or to formalize is looked at now.
    if let Some(runner) = front.runner() {
        runner.changed(&id, MAIN_LINE, call.spec.name, &[]);
    }
    Ok(answer)
}

/// A making that failed after Provost made the work branch on the remote:
/// the branch, which holds nothing of anyone's yet, is taken off again.
/// Where that cannot be done, the refusal says the branch is still there.
fn undo_branch(talk: &provost_store::RemoteTalk, branch: &str, made: bool, refusal: Refusal) -> Refusal {
    if !made {
        return refusal;
    }
    match talk.remove_branch(branch) {
        Ok(_) => refusal,
        Err(error) => Refusal::internal(format!("{}; and the branch {branch}, which Provost had made on the remote, could not be taken off again: {error}", refusal.message)),
    }
}

/// Brings the Product a remote carries onto this machine and holds it open.
/// Answers its id and name. It may be here already, open (the same remote
/// named again, in any spelling): then nothing is cloned. Its clone may be
/// gone while its row stands (a lost clone): then it is cloned again into
/// its place. Whatever fails, the remote is never touched.
fn bring_here(front: &Front, call: &Call, remote: &str) -> Result<(String, String), Refusal> {
    let open = front.product_ids();
    if let Some(row) = front.own().products()?.into_iter().find(|row| row.remote.as_deref() == Some(remote) && open.contains(&row.id)) {
        return Ok((row.id, row.name));
    }
    let restore = || ProductStore::restore(remote, &front.home().repos(), front.provost(), front.limits(), call.now_ms);
    let first = match restore() {
        // A folder no row names is what a restore cut short left behind: it is cleared and cloned again.
        Err(StoreError::AlreadyHere(id)) if !open.contains(&id) && front.own().product(&id)?.is_none() => {
            remove_unlisted(&front.home().repo(&id))?;
            restore()
        }
        other => other,
    };
    let (mut store, found) = match first {
        Ok(restored) => restored,
        // The record names a Product whose folder is here.
        Err(StoreError::AlreadyHere(id)) if open.contains(&id) => {
            let name = front.own().product(&id)?.map_or_else(|| id.clone(), |row| row.name);
            return Ok((id, name));
        }
        Err(StoreError::AlreadyHere(id)) => {
            return Err(Refusal::invalid(
                "remote",
                format!("this remote carries the Product {id}, and what this machine holds of it could not be opened. Delete {id} here first, then name its remote again."),
            ));
        }
        Err(error) => return Err(error.into()),
    };
    // The id is the record's own, so a row is matched by it and never by how the remote was spelled.
    if front.own().product(&found.id)?.is_none() {
        let row = ProductRow {
            id: found.id.clone(),
            name: found.name.clone(),
            remote: Some(remote.to_owned()),
            dir: store.dir().display().to_string(),
            made_ms: call.now_ms,
        };
        if let Err(error) = front.own().add_product(&row) {
            return Err(match store.discard_clone() {
                Ok(()) => error.into(),
                Err(second) => Refusal::internal(format!("{error}; and the clone could not be cleared away: {second}")),
            });
        }
    }
    front.unshut(&found.id);
    front.note_said(&found.id, &mut store);
    front.hold(&found.id, store);
    Ok((found.id, found.name))
}

/// The remote already carries Provost's branch: the Product is cloned from
/// it and its database built. Nothing is written unless this Provost holds
/// it already or he says to take it over.
fn restore(front: &Front, call: &Call, remote: &str) -> Result<Value, Refusal> {
    let take_over = call.flag("take_over");
    let (id, name) = bring_here(front, call, remote)?;

    let held = front.held(&id)?;
    let mut store = crate::path::lock(&held);
    let mut runs_lost: Vec<String> = Vec::new();
    if !store.is_holder() {
        if !take_over {
            let holder = store.holder().unwrap_or_default().to_owned();
            drop(store);
            front.events().send(Event::Products);
            return Err(Refusal::new(
                Code::HeldByAnother,
                format!("{name} is held by the Provost \"{holder}\". It is added here to look at, and nothing is written. Take it over to write its record from here."),
            )
            .with(json!({ "holder": holder, "product": product_json(&id, &name) })));
        }
        store.take_over(call.now_ms)?;
        front.note_said(&id, &mut store);
        // The runs the stored facts show as live were on the machine that held it: closed as lost with it.
        drop(store);
        runs_lost = front.runs_lost_at_take_over(&id)?;
        store = crate::path::lock(&held);
    }
    let answer = json!({
        "change": store.record().last_change(),
        "product": product_json(&id, &name),
        "restored": true,
        "say": null,
        "record": store.record_state(),
        "runs_lost": runs_lost,
    });
    drop(store);
    front.events().send(Event::Record { product: id });
    Ok(answer)
}
