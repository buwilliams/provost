//! His words to Provost, what was answered, and what stands: the store's
//! side of speaking. No model is here and no process: a turn of judgement is
//! a run the runner starts, and it reports through the same commands.
//!
//! His words are written first, exactly as he gave them, before any turn
//! sees them. A turn of Provost is a run whose row names the words it
//! answers (`Run::at`, of the kind `say`); everything that run changes is
//! written with its own token, so it is found again by the run, shown beside
//! the reply, and put back by "take it back".

use crate::acts::{self, word, TEXT_MAX};
use crate::draft::Draft;
use crate::frame::{At, Seen, ThingLink};
use crate::list::{command, Who as MayCall};
use crate::path::Front;
use crate::refusal::{Code, Refusal};
use provost_model::{
    kind, kind_of_id, Ask, AskState, Entry, EntryChange, Id, Intervention, Ms, Offer, Pointed, Reply,
    ReplyBy, Run, RunKind, RunState, Say, SayFrom, Standing, StandingDoc, StandingKind, StandingState, StandingWords, ThingRef,
};
use provost_store::ProductStore;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::collections::{BTreeMap, BTreeSet};

/// His words are kept whole; this bounds one message, not what he may say.
pub const SAY_MAX: usize = 200_000;
/// A reply is short plain sentences.
const REPLY_MAX: usize = 20_000;
/// One part of what he pointed at on a DEV screen.
const POINTED_MAX: usize = 2_000;
const OFFERS_MAX: usize = 5;
const LABEL_MAX: usize = 80;
/// A thing made from his words alone is named by their first line, cut to this.
pub const NAME_FROM_WORDS_MAX: usize = 80;

/// What the program says where no turn could be started on words of his.
const NOT_STARTED: &str = "Provost's turn could not be started";
/// What the program said, before item 246, to words past a spent budget.
/// Those words are not given a turn unasked now that one would start: each
/// would spend his money with no word of his. He says them again if he
/// still wants them answered.
pub const REFUSED_FOR_THE_BUDGET: &str = "a turn of Provost costs money";

/// The kinds a level, a place or a placement may name.
const PLACES: [&str; 5] = [kind::OUTCOME, kind::RELEASE, kind::FEATURE, kind::TASK, kind::ASK];
/// The kinds "take it back" puts back or sets aside.
const PUT_BACK: [&str; 7] = [kind::PRODUCT, kind::OUTCOME, kind::RELEASE, kind::FEATURE, kind::TASK, kind::ASK, kind::STANDING];

// ---- what a read gives ----

/// Where Provost's turn on his words stands.
#[derive(Debug, Clone, Serialize)]
pub struct TurnOut {
    /// none (the program answered itself), waiting, working, answered or failed.
    pub state: &'static str,
    pub run: Option<Id>,
    pub href: Option<String>,
}

/// One row Provost changed on his words.
#[derive(Debug, Clone, Serialize)]
pub struct DidRow {
    pub change: u64,
    pub command: String,
    pub thing: Option<ThingLink>,
    pub field: Option<String>,
    pub from: Option<String>,
    pub to: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
pub struct ReplyRow {
    pub id: Id,
    pub at_ms: Ms,
    pub by: ReplyBy,
    pub text: String,
    pub will: Option<String>,
    pub intervention: Intervention,
    pub placed: Option<ThingLink>,
    pub did: Vec<DidRow>,
    pub offers: Vec<Offer>,
    pub can_take_back: bool,
}

#[derive(Debug, Clone, Serialize)]
pub struct SayRow {
    pub id: Id,
    /// The screen that gave a Product-level message its more specific meaning.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub focus: Option<String>,
    pub line: u32,
    pub text: String,
    pub said_ms: Ms,
    pub from: SayFrom,
    pub level: ThingLink,
    pub at: Option<ThingLink>,
    pub ask: Option<Id>,
    pub pointed: Option<Pointed>,
    pub outside: bool,
    pub taken_back_ms: Option<Ms>,
    pub turn: TurnOut,
    pub replies: Vec<ReplyRow>,
    /// The file he gave with these words, kept whole as a document.
    pub file: Option<GivenFile>,
}

/// A file he gave with words of his: the document it is kept as.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct GivenFile {
    /// The document's name: `given/<the words' id>/<the file's name>`.
    pub name: String,
    pub bytes: u64,
    pub revision: u64,
}

/// The folder of documents a file he gave with words is kept in.
pub fn given_folder(say: &str) -> String {
    format!("given/{say}/")
}

/// A file's own name, as he gave it: one plain name, no folder in it.
pub fn check_file_name(name: &str) -> Result<(), Refusal> {
    let plain = !name.trim().is_empty() && name.chars().count() <= 120 && !name.contains(['/', '\\']) && !name.starts_with('.') && !name.chars().any(char::is_control);
    if !plain {
        return Err(Refusal::invalid("file_name", "a file's name is one plain name of at most 120 characters, with no folder in it"));
    }
    Ok(())
}

/// The file he gave with words, if he gave one: read from the documents of the line.
pub fn given_file(store: &ProductStore, line: u32, say: &str) -> Result<Option<GivenFile>, Refusal> {
    let folder = given_folder(say);
    let doc = store.record().copy().docs(line)?.into_iter().find(|doc| doc.name.starts_with(&folder));
    Ok(doc.map(|doc| GivenFile { name: doc.name, bytes: doc.bytes, revision: doc.revision }))
}

#[derive(Debug, Clone, Serialize)]
pub struct StandingRow {
    pub id: Id,
    pub kind: StandingKind,
    pub text: String,
    pub state: StandingState,
    pub thing: ThingLink,
    pub ask_kind: Option<String>,
    pub words: Option<StandingWords>,
    pub made_ms: Ms,
    pub changed_ms: Option<Ms>,
    pub doc: Option<StandingDoc>,
}

/// A thing named in a read, with where to find it. A thing that no longer
/// stands on the line is still named, by its id, and leads to the Product.
pub fn thing_link(seen: &Seen, thing: &ThingRef) -> ThingLink {
    if thing.kind == kind::DESTINATIONS {
        return ThingLink { kind: thing.kind.clone(), id: "Delivery".into(), name: String::new(), href: format!("/p/{}?tab=delivery", seen.rows.product.id) };
    }
    let (name, href) = if thing.kind == kind::ASK {
        let question = seen.rows.asks.iter().find(|ask| ask.id == thing.id).map(|ask| ask.question.clone());
        (question, Some(seen.page_href(&format!("needs/{}", thing.id))))
    } else {
        let name = seen.name_of(&thing.kind, &thing.id);
        let href = name.as_ref().and_then(|_| seen.href(&thing.kind, &thing.id));
        (name, href)
    };
    ThingLink {
        kind: thing.kind.clone(),
        id: thing.id.clone(),
        name: name.unwrap_or_else(|| thing.id.clone()),
        href: href.unwrap_or_else(|| seen.product_href()),
    }
}

pub fn standing_row(seen: &Seen, row: &Standing) -> StandingRow {
    StandingRow {
        id: row.id.clone(),
        kind: row.kind,
        text: row.text.clone(),
        state: row.state,
        thing: thing_link(seen, &row.thing),
        ask_kind: row.ask_kind.clone(),
        words: row.words.clone(),
        made_ms: row.made_ms,
        changed_ms: row.changed_ms,
        doc: row.doc.clone(),
    }
}

/// The words a run is the turn for, where it is one of Provost's
/// conversation turns: its row names them as the thing it is at.
pub fn say_of_turn(run: &Run) -> Option<&str> {
    run.at.as_ref().filter(|at| at.kind == kind::SAY).map(|at| at.id.as_str())
}

/// Whether a run is one of Provost's conversation turns. Only such a run
/// may `reply` and `stand`.
pub fn is_conversation_turn(run: &Run) -> bool {
    run.kind == RunKind::Conversation && say_of_turn(run).is_some()
}

/// The run of the turn on these words: a run whose row is at them. The
/// words name it too (`Say::turn`), a moment after the row is made; where
/// more than one run is at the same words, the one the words name.
/// A message steering an existing Run links to it for history only. It
/// cannot claim or take back the changes the Run made on another request.
fn turn_of(say: &Say, runs: &[Run]) -> Option<Id> {
    let mut at_these = runs.iter().filter(|run| run.kind == RunKind::Conversation && say_of_turn(run) == Some(say.id.as_str()));
    let named = at_these.clone().find(|run| say.turn.as_deref() == Some(run.id.as_str()));
    named.or_else(|| at_these.next_back()).map(|run| run.id.clone())
}

/// The place in view for a thing, as the frame takes it.
pub fn at_of(thing: Option<&ThingRef>) -> At {
    match thing {
        Some(thing) if thing.kind == kind::OUTCOME => At::Outcome(thing.id.clone()),
        Some(thing) if thing.kind == kind::RELEASE => At::Release(thing.id.clone()),
        Some(thing) if thing.kind == kind::FEATURE => At::Feature(thing.id.clone()),
        Some(thing) if thing.kind == kind::TASK => At::Task { id: thing.id.clone(), feature: None },
        _ => At::Product,
    }
}

/// A thing named in a read's input, as the line shows it now.
pub fn seen_ref(seen: &Seen, id: &str, field: &str) -> Result<ThingRef, Refusal> {
    if id == seen.rows.product.id {
        return Ok(ThingRef { kind: kind::PRODUCT.to_owned(), id: id.to_owned() });
    }
    let thing_kind = kind_of_id(id).filter(|known| PLACES.contains(known)).ok_or_else(|| not_a_place(field, id))?;
    let stands = if thing_kind == kind::ASK { seen.rows.asks.iter().any(|ask| ask.id == id) } else { seen.name_of(thing_kind, id).is_some() };
    if !stands {
        return Err(Refusal::not_found(id));
    }
    Ok(ThingRef { kind: thing_kind.to_owned(), id: id.to_owned() })
}

fn not_a_place(field: &str, id: &str) -> Refusal {
    Refusal::invalid(field, format!("\"{id}\" is not the Product, an Outcome, a Release, a Feature, a Task or an ask"))
}

/// A thing named in a change's input, as the draft shows it.
pub fn draft_ref(draft: &Draft, id: &str, field: &str) -> Result<ThingRef, Refusal> {
    if id == acts::the_product(draft)?.id {
        return Ok(ThingRef { kind: kind::PRODUCT.to_owned(), id: id.to_owned() });
    }
    let thing_kind = kind_of_id(id).filter(|known| PLACES.contains(known)).ok_or_else(|| not_a_place(field, id))?;
    if draft.get::<Value>(thing_kind, id)?.is_none() {
        return Err(Refusal::not_found(id));
    }
    Ok(ThingRef { kind: thing_kind.to_owned(), id: id.to_owned() })
}

/// Every word of his on a line, oldest first.
pub fn says(store: &ProductStore, line: u32) -> Result<Vec<Say>, Refusal> {
    Ok(store.record().copy().things::<Say>(kind::SAY, line)?.into_iter().map(|stored| stored.value).collect())
}

/// What is needed to show words of his with their replies: the replies of
/// the line, and every entry the turns on those words wrote.
pub struct Talk<'a> {
    seen: &'a Seen,
    replies: Vec<Reply>,
    entries: Vec<Entry>,
    /// The turns that changed a thing nobody has changed since: what "take it back" could still put back.
    can_put_back: BTreeSet<Id>,
    /// The files he gave with words, by the words' id.
    files: BTreeMap<Id, GivenFile>,
}

impl<'a> Talk<'a> {
    pub fn of(store: &ProductStore, seen: &'a Seen, says: &[Say]) -> Result<Talk<'a>, Refusal> {
        let copy = store.record().copy();
        let wanted: BTreeSet<&str> = says.iter().map(|say| say.id.as_str()).collect();
        let replies: Vec<Reply> =
            copy.things::<Reply>(kind::REPLY, seen.line)?.into_iter().map(|stored| stored.value).filter(|reply| wanted.contains(reply.say.as_str())).collect();
        let turns: Vec<Id> = says.iter().filter_map(|say| turn_of(say, &seen.runs)).collect();
        let turn_ids: Vec<&str> = turns.iter().map(String::as_str).collect();
        let entries = copy.entries_of_runs(&turn_ids)?;
        // The same test "take it back" makes: a thing is put back only where the turn's change is still its last.
        let mut can_put_back = BTreeSet::new();
        for turn in &turns {
            let own: Vec<Entry> = entries.iter().filter(|entry| entry.who.run.as_deref() == Some(turn.as_str())).cloned().collect();
            for touch in touches(&own, seen.line) {
                if touch.untouched_since(copy, seen.line)? {
                    can_put_back.insert(turn.clone());
                    break;
                }
            }
        }
        let mut files = BTreeMap::new();
        for doc in copy.docs(seen.line)?.into_iter().filter(|doc| doc.name.starts_with("given/")) {
            if let Some(say) = doc.name.split('/').nth(1).filter(|say| wanted.contains(say)) {
                files.insert(say.to_owned(), GivenFile { name: doc.name.clone(), bytes: doc.bytes, revision: doc.revision });
            }
        }
        Ok(Talk { seen, replies, entries, can_put_back, files })
    }

    /// What the turn changed, row by row, in the order it changed them.
    fn did(&self, turn: &str) -> Vec<DidRow> {
        let mut did = Vec::new();
        for entry in self.entries.iter().filter(|entry| entry.who.run.as_deref() == Some(turn)) {
            // One receipt per saved destination. Leave addresses and long
            // verification instructions in Delivery itself.
            if entry.command == "destination save" && !entry.things.is_empty() {
                let name = entry.answer.get("destination").and_then(|row| row.get("name")).and_then(|v| v.as_str());
                did.push(DidRow {
                    change: entry.n, command: entry.command.clone(),
                    thing: self.link_of(kind::DESTINATIONS, kind::DESTINATIONS),
                    field: Some("destination".into()), from: None, to: name.map(str::to_owned),
                });
            }
            for change in entry.changed.iter().filter(|change| PUT_BACK.contains(&change.kind.as_str())) {
                did.push(DidRow {
                    change: entry.n,
                    command: entry.command.clone(),
                    thing: self.link_of(&change.kind, &change.id),
                    field: Some(change.field.clone()),
                    from: change.from.clone(),
                    to: change.to.clone(),
                });
            }
            // A thing the turn made carries no changed field: it is named as made.
            for thing in entry.things.iter().filter(|thing| thing.rev == 1 && !thing.gone && PUT_BACK.contains(&thing.kind.as_str())) {
                if entry.changed.iter().any(|change| change.kind == thing.kind && change.id == thing.id) {
                    continue;
                }
                let stands = thing.kind == kind::STANDING;
                did.push(DidRow {
                    change: entry.n,
                    command: entry.command.clone(),
                    thing: self.link_of(&thing.kind, &thing.id),
                    field: stands.then(|| "stands".to_owned()),
                    from: None,
                    to: thing.state.get("text").and_then(|text| text.as_str()).filter(|_| stands).map(str::to_owned),
                });
            }
        }
        did
    }

    /// The thing a changed row is shown at; what stands is shown at the thing it stands at.
    fn link_of(&self, thing_kind: &str, id: &str) -> Option<ThingLink> {
        if thing_kind == kind::STANDING {
            return self.seen.rows.stands.iter().find(|row| row.id == id).map(|row| thing_link(self.seen, &row.thing));
        }
        Some(thing_link(self.seen, &ThingRef { kind: thing_kind.to_owned(), id: id.to_owned() }))
    }

    pub fn row(&self, say: &Say) -> SayRow {
        let seen = self.seen;
        let replies: Vec<&Reply> = self.replies.iter().filter(|reply| reply.say == say.id).collect();
        let turn = turn_of(say, &seen.runs);
        let run = turn.as_ref().or(say.turn.as_ref()).and_then(|id| seen.runs.iter().find(|run| run.id == *id));
        let answered = replies.iter().any(|reply| reply.by == ReplyBy::Provost);
        let state = match (answered, run) {
            (true, _) => "answered",
            (false, None) => "none",
            (false, Some(run)) => match run.state {
                // A steering message shares the Run's result without a separate reply.
                RunState::Finished if turn.is_none() => "answered",
                RunState::Finished | RunState::Stopped | RunState::Failed => "failed",
                RunState::Waiting | RunState::Paused => "waiting",
                RunState::Running => "working",
            },
        };
        let did = turn.as_deref().map(|turn| self.did(turn)).unwrap_or_default();
        // What the turn changed is shown beside its own reply; beside the last reply where it never said one.
        let carries = replies.iter().rposition(|reply| reply.by == ReplyBy::Provost).or(replies.len().checked_sub(1));
        let replies = replies
            .iter()
            .enumerate()
            .map(|(index, reply)| {
                let did = if carries == Some(index) { did.clone() } else { Vec::new() };
                ReplyRow {
                    id: reply.id.clone(),
                    at_ms: reply.at_ms,
                    by: reply.by,
                    text: reply.text.clone(),
                    will: reply.will.clone(),
                    intervention: reply.intervention,
                    placed: reply.placed.as_ref().map(|placed| thing_link(seen, placed)),
                    can_take_back: say.taken_back_ms.is_none() && !did.is_empty() && turn.as_ref().is_some_and(|turn| self.can_put_back.contains(turn)),
                    did,
                    // An offer that answers an ask is gone once that ask is answered: there is nothing left to press.
                    offers: reply.offers.iter().filter(|offer| {
                        if offer.command != "delete" { return true; }
                        say.taken_back_ms.is_none() && reply.line == seen.line && offer.input.get("thing").and_then(|v| v.as_str())
                            .is_some_and(|id| kind_of_id(id).is_some_and(|k| seen.link(k, id).is_some()))
                    }).filter(|offer| offer.input.get("ask").and_then(|ask| ask.as_str()).is_none_or(|ask| seen.rows.asks.iter().any(|known| known.id == ask && matches!(known.state, AskState::Open | AskState::Parked)))).cloned().collect(),
                }
            })
            .collect();
        SayRow {
            id: say.id.clone(),
            focus: if say.delivery.is_some() {
                Some("Delivery".into())
            } else if say.thrashing {
                Some("Repeated work".into())
            } else {
                say.view_run.clone()
            },
            line: say.line,
            text: say.text.clone(),
            said_ms: say.said_ms,
            from: say.from,
            level: thing_link(seen, &say.level),
            at: say.at.as_ref().map(|at| thing_link(seen, at)),
            ask: say.ask.clone(),
            pointed: say.pointed.clone(),
            outside: say.outside,
            taken_back_ms: say.taken_back_ms,
            turn: TurnOut { state, href: run.map(|r| format!("/p/{}/run/{}", seen.rows.product.id, r.id)), run: run.map(|r| r.id.clone()) },
            replies,
            file: self.files.get(&say.id).cloned(),
        }
    }
}

/// The words that are about a thing: it is their level or the place he
/// said them at, or Provost placed them there or changed it on them, so at
/// a Task his correction made he sees the words that made it.
pub fn says_about(store: &ProductStore, seen: &Seen, says: Vec<Say>, thing: &ThingRef) -> Result<Vec<Say>, Refusal> {
    let copy = store.record().copy();
    let placed: BTreeSet<Id> = copy.things::<Reply>(kind::REPLY, seen.line)?.into_iter().filter(|reply| reply.value.placed.as_ref() == Some(thing)).map(|reply| reply.value.say).collect();
    let turns: Vec<(Id, Id)> = says.iter().filter_map(|say| Some((turn_of(say, &seen.runs)?, say.id.clone()))).collect();
    let turn_ids: Vec<&str> = turns.iter().map(|(turn, _)| turn.as_str()).collect();
    let mut changed: BTreeSet<&str> = BTreeSet::new();
    for entry in copy.entries_of_runs(&turn_ids)? {
        if entry.things.iter().any(|touched| touched.kind == thing.kind && touched.id == thing.id) {
            changed.extend(turns.iter().filter(|(turn, _)| entry.who.run.as_deref() == Some(turn.as_str())).map(|(_, say)| say.as_str()));
        }
    }
    let about = |say: &Say| say.level == *thing || say.at.as_ref() == Some(thing) || placed.contains(&say.id) || changed.contains(say.id.as_str());
    Ok(says.iter().filter(|say| about(say)).cloned().collect())
}

/// Words of his as a read shows them, each with its replies.
pub fn say_rows(store: &ProductStore, seen: &Seen, says: &[Say]) -> Result<Vec<SayRow>, Refusal> {
    let talk = Talk::of(store, seen, says)?;
    Ok(says.iter().map(|say| talk.row(say)).collect())
}

// ---- his words, kept ----

/// What `say` takes.
#[derive(Debug, Clone, Deserialize)]
pub struct SayInput {
    pub text: String,
    #[serde(default)]
    pub about: Option<Id>,
    #[serde(default)]
    pub at: Option<Id>,
    #[serde(default)]
    pub ask: Option<Id>,
    #[serde(default)]
    pub pointed: Option<Pointed>,
    #[serde(default)]
    pub delivery: Option<provost_model::DeliveryContext>,
    #[serde(default)]
    pub thrashing: bool,
    #[serde(default)]
    pub view_run: Option<Id>,
    #[serde(default)]
    pub outside: bool,
}

/// His words are words: at least one that is not blank, and no more than a message holds.
pub fn check_words(field: &str, text: &str) -> Result<(), Refusal> {
    if text.trim().is_empty() {
        return Err(Refusal::invalid(field, "there are no words here to keep"));
    }
    if text.chars().count() > SAY_MAX {
        return Err(Refusal::invalid(field, format!("one message is at most {SAY_MAX} characters; say the rest in a second one")));
    }
    Ok(())
}

fn check_pointed(pointed: &Pointed) -> Result<(), Refusal> {
    let parts = [Some(&pointed.screen), pointed.mark.as_ref(), pointed.label.as_ref(), pointed.text.as_ref(), pointed.path.as_ref()];
    if pointed.screen.trim().is_empty() {
        return Err(Refusal::invalid("pointed", "what he pointed at names its screen"));
    }
    if parts.iter().flatten().any(|part| part.chars().count() > POINTED_MAX) {
        return Err(Refusal::invalid("pointed", format!("each part of what he pointed at is at most {POINTED_MAX} characters")));
    }
    Ok(())
}

/// Keeps his words exactly as given, with the level and the place. Nothing
/// else is done here: no turn is started and no reply is made.
pub fn keep(draft: &mut Draft, input: SayInput, from: SayFrom) -> Result<Say, Refusal> {
    check_words("text", &input.text)?;
    let product = acts::the_product(draft)?.id;
    let level = draft_ref(draft, input.about.as_deref().unwrap_or(&product), "about")?;
    let at = match &input.at {
        Some(at) => draft_ref(draft, at, "at")?,
        None => level.clone(),
    };
    if let Some(ask) = &input.ask {
        if kind_of_id(ask) != Some(kind::ASK) {
            return Err(Refusal::invalid("ask", format!("\"{ask}\" is not an ask's id: one is like ASK-7")));
        }
        draft.need::<Ask>(kind::ASK, ask)?;
    }
    if let Some(pointed) = &input.pointed {
        check_pointed(pointed)?;
    }
    let id = draft.next_id(kind::SAY)?;
    let say = Say {
        id: id.clone(),
        line: draft.line,
        text: input.text,
        said_ms: draft.when_ms,
        from,
        level,
        at: Some(at),
        ask: input.ask,
        pointed: input.pointed,
        outside: input.outside,
        taken_back_ms: None,
        turn: None,
        release_on_start: false,
        delivery: input.delivery,
        thrashing: input.thrashing,
        view_run: input.view_run,
    };
    draft.put(kind::SAY, &id, &say)?;
    Ok(say)
}

/// The program's own reply to words of his: no turn of judgement said it.
pub fn reply_by_program(draft: &mut Draft, say: &str, text: String) -> Result<Reply, Refusal> {
    reply_by_program_offering(draft, say, text, Vec::new())
}

/// The program's own reply, with what is his alone offered for him to press.
pub fn reply_by_program_offering(draft: &mut Draft, say: &str, text: String, offers: Vec<Offer>) -> Result<Reply, Refusal> {
    let id = draft.next_id(kind::REPLY)?;
    let reply = Reply {
        id: id.clone(),
        line: draft.line,
        say: say.to_owned(),
        at_ms: draft.when_ms,
        by: ReplyBy::Program,
        text,
        will: None,
        intervention: Intervention::None,
        placed: None,
        hand_on: false,
        offers,
        run: None,
    };
    draft.put(kind::REPLY, &id, &reply)?;
    Ok(reply)
}

/// The name of a thing made from his words alone: their first line that is
/// not blank, cut to a name's length.
pub fn name_from_words(words: &str) -> Option<String> {
    let first = words.lines().map(str::trim).find(|line| !line.is_empty())?;
    Some(first.chars().take(NAME_FROM_WORDS_MAX).collect::<String>().trim_end().to_owned())
}

/// His words that made a thing, kept as words at that thing, with the
/// program's reply. A new Release may still need its dates and budget read.
pub fn keep_made(draft: &mut Draft, words: &str, thing: ThingRef, name: &str) -> Result<Id, Refusal> {
    let mut said = keep(draft, SayInput { text: words.to_owned(), about: Some(thing.id.clone()), at: None, ask: None, pointed: None, delivery: None, thrashing: false, view_run: None, outside: false }, SayFrom::Hud)?;
    if thing.kind == kind::RELEASE && needs_release_turn(&draft.need(kind::RELEASE, &thing.id)?) {
        said.release_on_start = true;
        draft.put(kind::SAY, &said.id, &said)?;
    }
    reply_by_program(draft, &said.id, format!("Made {} {name}. Your words are kept with it.", thing.id))?;
    Ok(said.id)
}

fn needs_release_turn(release: &provost_model::Release) -> bool {
    release.state == provost_model::ReleaseState::Open && release.starts.is_none() && release.due.is_none() && release.cap_cents.is_none()
}

// ---- a turn's reply ----

/// What `reply` takes.
#[derive(Debug, Clone, Deserialize)]
pub struct ReplyInput {
    pub text: String,
    #[serde(default)]
    pub will: Option<String>,
    #[serde(default)]
    pub intervention: Option<String>,
    #[serde(default)]
    pub placed: Option<Id>,
    #[serde(default)]
    pub hand_on: bool,
    #[serde(default)]
    pub offers: Option<Value>,
    #[serde(default)]
    pub outside: bool,
}

/// The only commands a reply may put behind a button. A button's label is
/// the turn's own words, so nothing that deletes, opens a door (a token, a
/// terminal, the window), changes a limit, halts, or speaks for him is ever
/// one press away: those he does himself, on their own pages.
const OFFERED: [&str; 6] = ["decide", "park", "resume", "pause", "give", "dev"];

#[derive(Deserialize)]
struct OfferInput {
    label: String,
    command: String,
    input: Value,
}

/// What a turn offers him to press. A turn decides nothing that is his
/// alone: it may only offer it, and only commands that are his.
fn offers(draft: &Draft, given: Option<Value>) -> Result<Vec<Offer>, Refusal> {
    let Some(given) = given else { return Ok(Vec::new()) };
    let given: Vec<OfferInput> = serde_json::from_value(given)
        .map_err(|error| Refusal::invalid("offers", format!("offers are a list of {{ label, command, input }}: {error}")))?;
    if given.len() > OFFERS_MAX {
        return Err(Refusal::invalid("offers", format!("a reply offers at most {OFFERS_MAX} things")));
    }
    let mut offers = Vec::new();
    for offer in given {
        let label = offer.label.trim();
        if label.is_empty() || label.chars().count() > LABEL_MAX {
            return Err(Refusal::invalid("offers", format!("an offer's label is 1 to {LABEL_MAX} characters")));
        }
        // Delete is never a one-press command. Bind a preview to this Product and line,
        // even if a client were to dispatch the offer input verbatim.
        if offer.command == "delete" {
            let invalid = || Refusal::invalid("offers", "A deletion review names one Outcome, Release, Feature or Task on this line. Supply only thing and optionally this Product.");
            let fields = offer.input.as_object().ok_or_else(invalid)?;
            let product = acts::the_product(draft)?.id;
            if fields.keys().any(|k| !matches!(k.as_str(), "thing" | "product"))
                || fields.get("product").is_some_and(|p| p.as_str() != Some(product.as_str())) {
                return Err(invalid());
            }
            let id = fields.get("thing").and_then(Value::as_str).ok_or_else(invalid)?;
            let target = draft_ref(draft, id, "offers").map_err(|_| invalid())?;
            if !matches!(target.kind.as_str(), kind::OUTCOME | kind::RELEASE | kind::FEATURE | kind::TASK) {
                return Err(invalid());
            }
            offers.push(Offer {
                label: format!("Delete {id}…"),
                command: "delete".into(),
                input: serde_json::from_value(json!({"product":product,"line":draft.line,"thing":id,"preview":true})).map_err(Refusal::internal)?,
                spends: false,
            });
            continue;
        }
        let Some(spec) = command(&offer.command).filter(|spec| spec.who == MayCall::Owner && spec.built && OFFERED.contains(&spec.name)) else {
            return Err(Refusal::invalid("offers", format!("\"{}\" is not offered as a button; a reply may offer only: {} or a record deletion preview. Anything else that is his alone he does himself, on its own page", offer.command, OFFERED.join(", "))));
        };
        let Value::Object(fields) = &offer.input else {
            return Err(Refusal::invalid("offers", format!("the input of the offer \"{label}\" is a JSON object, one value for each field")));
        };
        if spec.name == "give" && fields.get("what").and_then(Value::as_str) == Some("secret") {
            return Err(Refusal::invalid("offers", "a secret is never offered as a button: he gives it in its own box"));
        }
        // Words alone deploy nothing: the offer of `dev` only opens the confirm, where he picks the form and sees the price.
        if spec.name == "dev" && (fields.keys().any(|name| !["product", "variation"].contains(&name.as_str())) || !fields.contains_key("variation")) {
            return Err(Refusal::invalid("offers", "an offer of \"dev\" names the Product and the variation, and nothing else: the form is his to pick where the price is shown, and taking one off DEV is his own press"));
        }
        if let Some(unknown) = fields.keys().find(|name| spec.field(name).is_none()) {
            return Err(Refusal::invalid("offers", format!("\"{}\" takes no \"{unknown}\"", spec.name)));
        }
        offers.push(Offer {
            label: label.to_owned(),
            command: spec.name.to_owned(),
            input: serde_json::from_value(offer.input).map_err(Refusal::internal)?,
            spends: spec.kind == crate::list::CommandKind::Spends,
        });
    }
    Ok(offers)
}

/// The run that is speaking, where it is a conversation turn still at work,
/// with the words it answers.
pub(crate) fn speaking_turn(draft: &Draft, run: Option<&str>, command: &str) -> Result<(Run, Say), Refusal> {
    let not_a_turn = || Refusal::not_allowed(format!("\"{command}\" is said by a turn of Provost on words of his, with the token the kernel made for that turn"));
    let run = crate::runs::find_run(draft, run.ok_or_else(not_a_turn)?)?;
    let say = say_of_turn(&run).filter(|_| is_conversation_turn(&run)).ok_or_else(not_a_turn)?.to_owned();
    if run.ended() {
        return Err(Refusal::stale(format!("{} has ended", run.id), json!(run)));
    }
    let say = draft.need::<Say>(kind::SAY, &say)?;
    Ok((run, say))
}

/// A turn's one reply to the words it was started for.
pub fn reply(draft: &mut Draft, run: Option<&str>, input: ReplyInput) -> Result<Reply, Refusal> {
    let (run, mut say) = speaking_turn(draft, run, "reply")?;
    if let Some(first) = draft.all::<Reply>(kind::REPLY)?.into_iter().find(|reply| reply.run.as_deref() == Some(run.id.as_str())) {
        return Err(Refusal::stale(format!("{} has replied already ({}); a turn replies once", run.id, first.id), json!(first)));
    }
    if input.text.trim().is_empty() {
        return Err(Refusal::invalid("text", "a reply says something"));
    }
    if input.text.chars().count() > REPLY_MAX {
        return Err(Refusal::invalid("text", format!("a reply is at most {REPLY_MAX} characters: short plain sentences")));
    }
    let will = input.will.map(|will| will.trim().to_owned()).filter(|will| !will.is_empty());
    if will.as_ref().is_some_and(|will| will.chars().count() > acts::NAME_MAX) {
        return Err(Refusal::invalid("will", format!("what Provost will do is one line, at most {} characters", acts::NAME_MAX)));
    }
    let intervention: Intervention = match &input.intervention {
        None => Intervention::None,
        Some(named) => serde_json::from_value(json!(named))
            .map_err(|_| Refusal::invalid("intervention", "one of correction, change, redirection, standing, answer, outside, question, none"))?,
    };
    let placed = match &input.placed {
        Some(id) => Some(draft_ref(draft, id, "placed")?),
        None => None,
    };
    let offers = offers(draft, input.offers)?;
    if input.outside && !say.outside {
        draft.changed(kind::SAY, &say.id, "outside", Some("false".to_owned()), Some("true".to_owned()));
        say.outside = true;
        draft.put(kind::SAY, &say.id.clone(), &say)?;
    }
    let id = draft.next_id(kind::REPLY)?;
    let reply = Reply {
        id: id.clone(),
        line: draft.line,
        say: say.id,
        at_ms: draft.when_ms,
        by: ReplyBy::Provost,
        text: input.text,
        will,
        intervention,
        placed,
        hand_on: input.hand_on,
        offers,
        run: Some(run.id),
    };
    draft.put(kind::REPLY, &id, &reply)?;
    Ok(reply)
}

// ---- what stands ----

/// Something to stand.
pub struct NewStanding {
    pub kind: StandingKind,
    pub text: String,
    pub thing: ThingRef,
    pub ask_kind: Option<String>,
    pub words: Option<StandingWords>,
}

fn standing_text(text: &str) -> Result<String, Refusal> {
    let text = text.trim();
    if text.is_empty() {
        return Err(Refusal::invalid("text", "what stands is said in words"));
    }
    if text.chars().count() > TEXT_MAX {
        return Err(Refusal::invalid("text", format!("what stands is at most {TEXT_MAX} characters")));
    }
    Ok(text.to_owned())
}

fn standing_kind(named: Option<&str>) -> Result<StandingKind, Refusal> {
    match named {
        None => Ok(StandingKind::How),
        Some(named) => serde_json::from_value(json!(named)).map_err(|_| Refusal::invalid("kind", "what stands is of the kind how, product or answer")),
    }
}

fn need_standing(draft: &Draft, id: &str) -> Result<Standing, Refusal> {
    if kind_of_id(id) != Some(kind::STANDING) {
        return Err(Refusal::invalid("id", format!("\"{id}\" is not the id of something that stands: one is like STD-7")));
    }
    draft.need(kind::STANDING, id)
}

/// Makes a row that stands. A thing in the tree, or the Product itself, is
/// where it stands; an ask is not a place for one.
pub fn make_standing(draft: &mut Draft, new: NewStanding) -> Result<Standing, Refusal> {
    if new.thing.kind == kind::ASK {
        return Err(Refusal::invalid("thing", "what stands, stands at the Product, an Outcome, a Release, a Feature or a Task"));
    }
    let ask_kind = new.ask_kind.map(|ask_kind| ask_kind.trim().to_owned()).filter(|ask_kind| !ask_kind.is_empty());
    if ask_kind.as_ref().is_some_and(|ask_kind| ask_kind.chars().count() > acts::NAME_MAX) {
        return Err(Refusal::invalid("ask_kind", format!("a kind of ask is at most {} characters", acts::NAME_MAX)));
    }
    let id = draft.next_id(kind::STANDING)?;
    let row = Standing {
        id: id.clone(),
        line: draft.line,
        kind: new.kind,
        text: standing_text(&new.text)?,
        state: StandingState::Stands,
        thing: new.thing,
        ask_kind,
        words: new.words,
        made_ms: draft.when_ms,
        changed_ms: None,
        doc: None,
        replaced_by: None,
    };
    draft.put(kind::STANDING, &id, &row)?;
    Ok(row)
}

fn lift(draft: &mut Draft, mut row: Standing, replaced_by: Option<Id>) -> Result<Standing, Refusal> {
    if row.state == StandingState::Lifted {
        return Err(Refusal::stale(format!("{} is lifted already", row.id), json!(row)));
    }
    draft.changed(kind::STANDING, &row.id, "state", Some(word(&row.state)), Some(word(&StandingState::Lifted)));
    row.state = StandingState::Lifted;
    row.changed_ms = Some(draft.when_ms);
    row.replaced_by = replaced_by;
    draft.put(kind::STANDING, &row.id.clone(), &row)?;
    Ok(row)
}

/// What `stand` takes.
#[derive(Debug, Clone, Deserialize)]
pub struct StandInput {
    pub text: String,
    pub kind: String,
    #[serde(default)]
    pub thing: Option<Id>,
    #[serde(default)]
    pub ask_kind: Option<String>,
    #[serde(default)]
    pub replaces: Option<Id>,
}

/// A turn makes words of his stand, pointing at the words that made them.
/// A new word about the same matter replaces the old row only where the
/// turn names it: the old one is lifted and points at the new.
pub fn stand(draft: &mut Draft, run: Option<&str>, input: StandInput) -> Result<Standing, Refusal> {
    let (_, say) = speaking_turn(draft, run, "stand")?;
    let replaced = match &input.replaces {
        Some(id) => Some(need_standing(draft, id)?),
        None => None,
    };
    let product = acts::the_product(draft)?.id;
    let thing = draft_ref(draft, input.thing.as_deref().unwrap_or(&product), "thing")?;
    let made = make_standing(
        draft,
        NewStanding {
            kind: standing_kind(Some(&input.kind))?,
            text: input.text,
            thing,
            ask_kind: input.ask_kind,
            words: Some(StandingWords { say: Some(say.id), text: say.text, said_ms: say.said_ms }),
        },
    )?;
    if let Some(replaced) = replaced {
        lift(draft, replaced, Some(made.id.clone()))?;
    }
    Ok(made)
}

/// What `standing` takes: his own hand on what stands.
#[derive(Debug, Clone, Deserialize)]
pub struct StandingInput {
    #[serde(default)]
    pub id: Option<Id>,
    #[serde(default)]
    pub text: Option<String>,
    #[serde(default)]
    pub lift: bool,
    #[serde(default)]
    pub thing: Option<Id>,
    #[serde(default)]
    pub kind: Option<String>,
}

/// He changes the words of something that stands, lifts it, or makes one.
pub fn standing(draft: &mut Draft, input: StandingInput) -> Result<Standing, Refusal> {
    let Some(id) = &input.id else {
        if input.lift {
            return Err(Refusal::invalid("id", "which one is lifted? \"id\" is missing"));
        }
        let Some(text) = input.text else {
            return Err(Refusal::invalid("text", "something new that stands is said in words"));
        };
        let product = acts::the_product(draft)?.id;
        let thing = draft_ref(draft, input.thing.as_deref().unwrap_or(&product), "thing")?;
        let words = Some(StandingWords { say: None, text: text.clone(), said_ms: draft.when_ms });
        return make_standing(draft, NewStanding { kind: standing_kind(input.kind.as_deref())?, text, thing, ask_kind: None, words });
    };
    let mut row = need_standing(draft, id)?;
    if let Some(field) = [("thing", input.thing.is_some()), ("kind", input.kind.is_some())].iter().find(|(_, given)| *given).map(|(field, _)| *field) {
        return Err(Refusal::invalid(field, format!("what stands keeps its \"{field}\"; lift it and say a new one")));
    }
    match (input.text, input.lift) {
        (Some(_), true) => Err(Refusal::invalid("lift", "either its words change or it is lifted, not both")),
        (None, false) => Err(Refusal::invalid("text", "its new words, or \"lift\": one of the two")),
        (None, true) => lift(draft, row, None),
        (Some(text), false) => {
            if row.state == StandingState::Lifted {
                return Err(Refusal::stale(format!("{} is lifted; say a new one", row.id), json!(row)));
            }
            let text = standing_text(&text)?;
            if text == row.text {
                return Err(Refusal::new(Code::Invalid, format!("nothing of {} would change", row.id)).with(json!({ "field": "text" })));
            }
            // The earlier words stay in history, as this entry's change.
            draft.changed(kind::STANDING, &row.id, "text", Some(row.text.clone()), Some(text.clone()));
            if row.state == StandingState::InSpec {
                // New words are not what the document holds: they stand as words again.
                draft.changed(kind::STANDING, &row.id, "state", Some(word(&row.state)), Some(word(&StandingState::Stands)));
                row.state = StandingState::Stands;
                row.doc = None;
            }
            row.text = text;
            row.changed_ms = Some(draft.when_ms);
            draft.put(kind::STANDING, &row.id.clone(), &row)?;
            Ok(row)
        }
    }
}

/// The ids of standing rows and of words of his that a cause names.
fn named_in(cause: &str) -> BTreeSet<&str> {
    cause
        .split(|letter: char| !(letter.is_ascii_alphanumeric() || letter == '-'))
        .filter(|part| matches!(kind_of_id(part), Some(kind::STANDING | kind::SAY)))
        .collect()
}

/// An agent's change of what is his (a date, a cap, the vision, the way of
/// working): let through only for a turn of Provost, never a worker, and
/// only where the cause names words of his that are there: words he said and
/// has not taken back, a row that stands, or an ask he decided himself.
/// He needs no cause; a load is checked by its own rule.
pub fn his_words_cause(draft: &Draft, cause: Option<&str>, what: &str) -> Result<(), Refusal> {
    if !draft.by_agent {
        return Ok(());
    }
    let turn = match &draft.by_run {
        Some(run) => matches!(crate::runs::find_run(draft, run)?.kind, RunKind::Conversation | RunKind::Coordinating),
        None => false,
    };
    if !turn {
        return Err(Refusal::not_allowed(format!("{what} is his: only a turn of Provost changes it, on words of his; a worker never does. Raise an ask if the work needs it changed")));
    }
    let cause = cause.unwrap_or_default();
    let mut named = cause.split(|letter: char| !(letter.is_ascii_alphanumeric() || letter == '-'));
    let his = |id: &str| -> Result<bool, Refusal> {
        Ok(match kind_of_id(id) {
            Some(kind::SAY) => draft.get::<Say>(kind::SAY, id)?.is_some_and(|say| say.taken_back_ms.is_none()),
            Some(kind::STANDING) => draft.get::<Standing>(kind::STANDING, id)?.is_some_and(|row| row.state != StandingState::Lifted),
            Some(kind::ASK) => draft.get::<Ask>(kind::ASK, id)?.is_some_and(|ask| ask.state == AskState::Decided && ask.settled_by.is_none() && !ask.ran_on_default),
            _ => false,
        })
    };
    let found = named.try_fold(false, |found, part| Ok::<bool, Refusal>(found || his(part)?))?;
    if found {
        Ok(())
    } else {
        Err(Refusal::invalid("cause", format!("{what} is his: name the words of his this comes from in the cause, such as SAY-12, a row that stands (STD-3) or an ask he decided (ASK-4); none that is there was named")))
    }
}

/// A document was written with a cause that names words of his about the
/// product: the document is the rule from here, and the row keeps the
/// pointer. A word about how to work is never copied into a spec, so its
/// row is left as it stands.
pub fn written_into(draft: &mut Draft, cause: Option<&str>, doc: &str, revision: u64) -> Result<(), Refusal> {
    let named = named_in(cause.unwrap_or_default());
    if named.is_empty() {
        return Ok(());
    }
    for mut row in draft.all::<Standing>(kind::STANDING)? {
        let names_it = named.contains(row.id.as_str()) || row.words.as_ref().and_then(|words| words.say.as_deref()).is_some_and(|say| named.contains(say));
        if !names_it || row.kind != StandingKind::Product || row.state != StandingState::Stands || !is_doc_of(draft, &row.thing, doc)? {
            continue;
        }
        draft.changed(kind::STANDING, &row.id, "state", Some(word(&row.state)), Some(word(&StandingState::InSpec)));
        row.state = StandingState::InSpec;
        row.doc = Some(StandingDoc { name: doc.to_owned(), revision });
        row.changed_ms = Some(draft.when_ms);
        draft.put(kind::STANDING, &row.id.clone(), &row)?;
    }
    Ok(())
}

/// Whether a document is the one a thing's rule would be written into: the
/// thing's own document; the vision for the Product; for a Task, which has
/// no document, the document of a Feature it serves. A write to any other
/// document does not take a row out of the agent packages, whatever its cause names.
fn is_doc_of(draft: &Draft, thing: &ThingRef, doc: &str) -> Result<bool, Refusal> {
    let own = |folder: &str, id: &str| doc == format!("{folder}/{id}.md");
    Ok(match thing.kind.as_str() {
        kind::PRODUCT => doc == "vision.md",
        kind::OUTCOME => own("outcomes", &thing.id),
        kind::RELEASE => own("releases", &thing.id),
        kind::FEATURE => own("features", &thing.id),
        kind::TASK => draft.get::<provost_model::Task>(kind::TASK, &thing.id)?.is_some_and(|task| task.features.iter().any(|feature| own("features", feature))),
        _ => false,
    })
}

/// Whether a row still goes in the agent packages. What stands, does. A word about
/// the product that is in a Feature's or a Task's document has left them:
/// a worker's agent package holds that document whole. One written into a document
/// above the Feature stays until he has vetted that change, because a
/// worker's agent package only names those documents; `vetted` answers whether he has.
pub fn still_handed(row: &Standing, vetted: &dyn Fn(&StandingDoc) -> bool) -> bool {
    match row.state {
        StandingState::Stands => true,
        StandingState::Lifted => false,
        StandingState::InSpec => {
            let above_the_feature = [kind::PRODUCT, kind::OUTCOME, kind::RELEASE].contains(&row.thing.kind.as_str());
            above_the_feature && !row.doc.as_ref().is_some_and(vetted)
        }
    }
}

// ---- take it back ----

/// A thing left as it is by "take it back", and why.
#[derive(Debug, Clone, Serialize)]
pub struct Left {
    pub thing: Option<ThingLink>,
    pub why: String,
}

/// What a turn did to one thing: where it first and last touched it.
struct Touch {
    kind: String,
    id: Id,
    first_n: u64,
    first_rev: u64,
    last_rev: u64,
    writes: u32,
    changes: Vec<EntryChange>,
}

impl Touch {
    fn untouched_since(&self, copy: &provost_store::Copy, line: u32) -> Result<bool, Refusal> {
        if self.kind == kind::DESTINATIONS {
            // Destinations are stored together across all lines. An intervening
            // edit, promotion or report must never be rolled back with a turn.
            let recent = copy.history(Some(kind::DESTINATIONS), None, self.writes)?;
            return Ok(recent.last().is_some_and(|entry| entry.n == self.first_n));
        }
        Ok(copy.thing_raw(&self.kind, &self.id, line)?.is_some_and(|now| now.rev == self.last_rev))
    }
}

fn touches(entries: &[Entry], line: u32) -> Vec<Touch> {
    let mut touches: Vec<Touch> = Vec::new();
    for entry in entries.iter().filter(|entry| entry.line == line) {
        for thing in entry.things.iter().filter(|thing| PUT_BACK.contains(&thing.kind.as_str())
            || (thing.kind == kind::DESTINATIONS && entry.command == "destination save")) {
            let changes = entry.changed.iter().filter(|change| change.kind == thing.kind && change.id == thing.id).cloned();
            match touches.iter_mut().find(|touch| touch.kind == thing.kind && touch.id == thing.id) {
                Some(touch) => {
                    touch.writes += 1;
                    touch.last_rev = thing.rev;
                    touch.changes.extend(changes);
                }
                None => touches.push(Touch {
                    kind: thing.kind.clone(),
                    id: thing.id.clone(),
                    first_n: entry.n,
                    first_rev: thing.rev,
                    last_rev: thing.rev,
                    writes: 1,
                    changes: changes.collect(),
                }),
            }
        }
    }
    touches
}

/// Sets aside a thing the turn made, by the thing's own way: a thing of the
/// tree is dropped, an ask lapses, a standing row is lifted.
fn set_aside(draft: &mut Draft, touch: &Touch) -> Result<&'static str, Refusal> {
    match touch.kind.as_str() {
        kind::ASK => {
            let mut ask: Ask = draft.need(kind::ASK, &touch.id)?;
            if !matches!(ask.state, AskState::Open | AskState::Parked) {
                return Err(Refusal::stale(format!("{} is {} already", ask.id, word(&ask.state)), json!(ask)));
            }
            draft.changed(kind::ASK, &ask.id, "state", Some(word(&ask.state)), Some(word(&AskState::Lapsed)));
            ask.state = AskState::Lapsed;
            draft.put(kind::ASK, &ask.id.clone(), &ask)?;
            Ok("lapsed")
        }
        kind::STANDING => {
            let row = need_standing(draft, &touch.id)?;
            lift(draft, row, None)?;
            Ok("lifted")
        }
        _ => {
            acts::drop_thing(draft, &touch.id, None)?;
            Ok("dropped")
        }
    }
}

/// Puts back the rows Provost changed on words of his, as one change. A
/// thing changed since by anyone else is left and named with why; a thing
/// the turn made is set aside. Work the agents already did is not undone.
/// The words are marked taken back where anything was put back.
pub fn take_back(draft: &mut Draft, seen: &Seen, say_id: &str) -> Result<Value, Refusal> {
    if kind_of_id(say_id) != Some(kind::SAY) {
        return Err(Refusal::invalid("say", format!("\"{say_id}\" is not the id of words of his: one is like SAY-7")));
    }
    let mut say: Say = draft.need(kind::SAY, say_id)?;
    if say.taken_back_ms.is_some() {
        return Err(Refusal::stale(format!("what was done on {say_id} is taken back already"), json!(say)));
    }
    let nothing = || Refusal::invalid("say", format!("nothing was changed on {say_id}, so there is nothing to take back"));
    let turn = turn_of(&say, &draft.all::<Run>(kind::RUN)?).ok_or_else(nothing)?;
    // Everything is read first: the Product as it stands, and as it stood before the turn first changed anything.
    struct Found {
        touch: Touch,
        link: Option<ThingLink>,
        /// Nobody has changed it since the turn last did.
        untouched_since: bool,
        /// Its state before the turn first changed it, where the turn did not make it.
        was: Option<Value>,
    }
    let (found, change) = {
        let record = draft.store().record();
        let touches = touches(&record.copy().entries_of_runs(&[turn.as_str()])?, draft.line);
        let Some(earliest) = touches.iter().map(|touch| touch.first_n).min() else {
            return Err(nothing());
        };
        let before = record.as_at(earliest - 1)?;
        let mut found = Vec::new();
        for touch in touches {
            let link = if touch.kind == kind::STANDING {
                seen.rows.stands.iter().find(|row| row.id == touch.id).map(|row| thing_link(seen, &row.thing))
            } else {
                Some(thing_link(seen, &ThingRef { kind: touch.kind.clone(), id: touch.id.clone() }))
            };
            let untouched_since = touch.untouched_since(record.copy(), draft.line)?;
            let was = match before.thing_raw(&touch.kind, &touch.id, draft.line)?.filter(|was| was.rev + 1 == touch.first_rev) {
                Some(was) => Some(serde_json::from_str(&was.json).map_err(Refusal::internal)?),
                None => None,
            };
            found.push(Found { untouched_since, touch, link, was });
        }
        // This change's own number: the Product is held until it is written.
        (found, record.copy().next("change")?)
    };
    let did = |link: &Option<ThingLink>, field: Option<&str>, from: Option<String>, to: Option<String>| DidRow {
        change,
        command: "take back".to_owned(),
        thing: link.clone(),
        field: field.map(str::to_owned),
        from,
        to,
    };
    let mut put_back: Vec<DidRow> = Vec::new();
    let mut left: Vec<Left> = Vec::new();
    // Newest first, so that what was made last is set aside first.
    for Found { touch, link, untouched_since, was } in found.into_iter().rev() {
        if !untouched_since {
            left.push(Left { thing: link, why: format!("{} has been changed since Provost changed it, so it is left as it is", touch.id) });
            continue;
        }
        if touch.kind == kind::DESTINATIONS {
            crate::destinations::restore_before(draft, touch.first_n)?;
            put_back.push(did(&link, None, None, None));
            continue;
        }
        if touch.first_rev == 1 {
            match set_aside(draft, &touch) {
                Ok(how) => put_back.push(did(&link, Some("state"), None, Some(how.to_owned()))),
                Err(refusal) => left.push(Left { thing: link, why: refusal.message }),
            }
            continue;
        }
        let Some(was) = was else {
            left.push(Left { thing: link, why: format!("{} was changed by someone else while Provost's turn was at work, so it is left as it is", touch.id) });
            continue;
        };
        draft.put_json(&touch.kind, &touch.id, was)?;
        if touch.changes.is_empty() {
            put_back.push(did(&link, None, None, None));
        }
        for undone in touch.changes.iter().rev() {
            draft.changed(&touch.kind, &touch.id, &undone.field, undone.to.clone(), undone.from.clone());
            put_back.push(did(&link, Some(&undone.field), undone.to.clone(), undone.from.clone()));
        }
    }
    if !put_back.is_empty() {
        say.taken_back_ms = Some(draft.when_ms);
        draft.put(kind::SAY, say_id, &say)?;
    }
    Ok(json!({ "kind": kind::SAY, "id": say_id, "put_back": put_back, "left": left }))
}

// ---- the front door's part ----

impl Front {
    /// Asks the runner to start a turn of Provost on words of his. Answers the turn's run.
    fn start_turn(&self, product: &str, line: u32, say: &str) -> Result<Id, Refusal> {
        let runner = self.runner().ok_or_else(|| Refusal::internal("no runner is set here"))?;
        runner.turn_on_words(product, line, say)
    }

    /// The program's own reply to words of his, as one change: for words no
    /// turn could be started on, and for a turn that ended without replying.
    pub fn program_reply(&self, product: &str, line: u32, say: &str, text: String) -> Result<Value, Refusal> {
        self.program_reply_offering(product, line, say, text, Vec::new())
    }

    /// The same, with what is his alone offered for him to press.
    pub fn program_reply_offering(&self, product: &str, line: u32, say: &str, text: String, offers: Vec<Offer>) -> Result<Value, Refusal> {
        let spec = command("reply").ok_or_else(|| Refusal::internal("the command \"reply\" is not in the list"))?;
        let key = format!("program-reply-{say}-{}", uuid::Uuid::new_v4());
        self.kernel_change(product, line, spec, key, |draft| {
            let reply = reply_by_program_offering(draft, say, text, offers)?;
            Ok(json!({ "kind": kind::REPLY, "id": reply.id, "thing": reply }))
        })
    }

    /// After his words are written: a turn of Provost is started on them,
    /// and the words name its run; or, where none can be started, the
    /// program says so in a reply. Words already answered, or already with
    /// a turn (a key sent twice), are left as they are.
    pub(crate) fn answer_words(&self, product: &str, line: u32, say_id: &str) -> Result<(), Refusal> {
        self.turn_for_words(product, line, say_id, false)
    }

    /// His words that made a Release may give its dates and its budget: a
    /// turn of Provost is started on them, though the program has said
    /// "Made" already, so that what was made carries what he said. Where no
    /// turn can be started nothing more is said: the words are kept with it.
    pub(crate) fn turn_on_words_that_made(&self, product: &str, line: u32, say_id: &str) -> Result<(), Refusal> {
        self.turn_for_words(product, line, say_id, true)
    }

    /// Words of his that were left with no turn of Provost: kept just as
    /// the kernel stopped, or said while no turn could be started (the work
    /// was halted) and answered only by the program saying
    /// so. Each is given its turn now, oldest first. Called at a start, and
    /// when he resumes the work. Words an earlier build refused for a spent
    /// budget are left as they are (`REFUSED_FOR_THE_BUDGET`).
    pub fn answer_words_left(&self, product: &str, line: u32) -> Result<(), Refusal> {
        self.answer_waiting(product, line, None)
    }

    /// A scoped Start must not retry unrelated messages.
    pub(crate) fn answer_waiting(&self, product: &str, line: u32, release: Option<&str>) -> Result<(), Refusal> {
        let left: Vec<Id> = self.read(product, |store| {
            let replies: Vec<Reply> = store.record().copy().things::<Reply>(kind::REPLY, line)?.into_iter().map(|stored| stored.value).collect();
            let waits = |say: &Say| {
                if say.release_on_start {
                    return say.line == line && release.is_none_or(|id| say.level.id == id);
                }
                if release.is_some() { return false; }
                let mut its = replies.iter().filter(|reply| reply.say == say.id).peekable();
                its.peek().is_none() || its.all(|reply| reply.by == ReplyBy::Program && reply.text.contains(NOT_STARTED) && !reply.text.contains(REFUSED_FOR_THE_BUDGET))
            };
            Ok(says(store, line)?.into_iter().filter(|say| say.turn.is_none() && say.taken_back_ms.is_none() && waits(say)).map(|say| say.id).collect())
        })?;
        for say in left {
            self.turn_for_words(product, line, &say, true)?;
        }
        Ok(())
    }

    /// `again`: the words were answered by the program only, saying no turn
    /// could be started; a turn is tried once more, and where it still
    /// cannot be started nothing more is said.
    fn turn_for_words(&self, product: &str, line: u32, say_id: &str, again: bool) -> Result<(), Refusal> {
        let Some((say, level, answered)) = self.read(product, |store| {
            let copy = store.record().copy();
            let say = copy.thing::<Say>(kind::SAY, say_id, line)?.ok_or_else(|| Refusal::not_found(say_id))?.value;
            let seen = Seen::now(self, store, line)?;
            if say.release_on_start && (seen.rows.work_paused(&say.level.id, seen.now_ms)
                || !seen.rows.release(&say.level.id).is_some_and(needs_release_turn)) {
                return Ok(None);
            }
            let answered = say.turn.is_some() || copy.things::<Reply>(kind::REPLY, line)?.iter().any(|reply| reply.value.say == say_id);
            let level = thing_link(&seen, &say.level).name;
            Ok(Some((say, level, answered)))
        })? else { return Ok(()) };
        if say.turn.is_some() || (answered && !again) {
            return Ok(());
        }
        match self.start_turn(product, line, &say.id) {
            Ok(run) => {
                if say_of_turn(&self.run(product, &run)?) != Some(say_id) {
                    return Err(Refusal::internal(format!("the runner answered {run} as the turn on {say_id}, and that run's row is not at those words")));
                }
                let spec = command("say").ok_or_else(|| Refusal::internal("the command \"say\" is not in the list"))?;
                self.kernel_change(product, line, spec, format!("turn-of-{say_id}-{run}"), |draft| {
                    let mut say: Say = draft.need(kind::SAY, say_id)?;
                    draft.changed(kind::SAY, say_id, "turn", None, Some(run.clone()));
                    say.turn = Some(run.clone());
                    say.release_on_start = false;
                    Ok(json!({ "kind": kind::SAY, "id": say_id, "thing": draft.put(kind::SAY, say_id, &say)? }))
                })?;
            }
            Err(_) if again && answered => {}
            Err(refused) => {
                let why = refused.message.trim_end_matches('.').to_owned();
                // Where the work is halted, what would let a turn start is his alone: it is offered, not done.
                let halted = refused.detail.as_ref().is_some_and(|detail| detail["reason"] == "halted");
                let offers = match command("resume").filter(|_| halted) {
                    Some(resume) => {
                        let input = serde_json::from_value(json!({ "product": product })).map_err(Refusal::internal)?;
                        vec![Offer { label: "Resume the work".to_owned(), command: resume.name.to_owned(), input, spends: resume.kind == crate::list::CommandKind::Spends }]
                    }
                    None => Vec::new(),
                };
                self.program_reply_offering(product, line, say_id, format!("Kept at {level}. {NOT_STARTED}: {why}."), offers)?;
            }
        }
        Ok(())
    }

    /// When he last said, answered or took back something that the line's
    /// work is owed: a reply that hands his words on, a row a turn of
    /// Provost changed on his words, something taken back, an ask he
    /// decided. It is read from the rows, so a wake the kernel held only in
    /// memory when it stopped is found again at the start.
    pub fn his_news_ms(&self, product: &str, line: u32) -> Result<Option<Ms>, Refusal> {
        self.read(product, |store| {
            let copy = store.record().copy();
            let turns: Vec<Id> =
                copy.product_wide::<Run>(kind::RUN)?.into_iter().map(|stored| stored.value).filter(|run| run.line == line && is_conversation_turn(run)).map(|run| run.id).collect();
            let turns: Vec<&str> = turns.iter().map(String::as_str).collect();
            let changed = copy.entries_of_runs(&turns)?.into_iter().filter(|entry| entry.command != "reply").map(|entry| entry.at_ms);
            let handed_on = copy.things::<Reply>(kind::REPLY, line)?.into_iter().filter(|reply| reply.value.hand_on).map(|reply| reply.value.at_ms);
            let taken_back = says(store, line)?.into_iter().filter_map(|say| say.taken_back_ms);
            let decided = copy.rows(line)?.asks.into_iter().filter(|ask| ask.state == AskState::Decided && !ask.ran_on_default).filter_map(|ask| ask.decided_ms);
            Ok(changed.chain(handed_on).chain(taken_back).chain(decided).max())
        })
    }

    /// Words of his as a read shows them now, with their replies.
    pub fn say_row(&self, product: &str, line: u32, say_id: &str) -> Result<SayRow, Refusal> {
        self.read(product, |store| {
            let say = store.record().copy().thing::<Say>(kind::SAY, say_id, line)?.ok_or_else(|| Refusal::not_found(say_id))?.value;
            let seen = Seen::now(self, store, line)?;
            Ok(Talk::of(store, &seen, std::slice::from_ref(&say))?.row(&say))
        })
    }
}
