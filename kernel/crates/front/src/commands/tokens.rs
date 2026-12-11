//! `tokens`: the tokens he has made, struck ones too. No secret is here:
//! a token's secret is shown once, when it is made.

use crate::list::{CommandKind, CommandSpec, Who};
use crate::path::{Call, Front};
use crate::refusal::Refusal;
use provost_store::TokenRow;
use serde::Serialize;
use serde_json::Value;

inventory::submit! {
    CommandSpec {
        name: "tokens",
        who: Who::Owner,
        kind: CommandKind::Reads,
        built: true,
        fields: &[],
        about: "The tokens he has made.",
        run,
    }
}

/// A line of work a token can be made for.
#[derive(Serialize)]
struct LineChoice {
    n: u32,
    main: bool,
    /// A variation's letter; none for a line that never was one.
    letter: Option<String>,
    /// The thing a variation is of; none for the Product's own.
    of: Option<provost_model::ThingRef>,
    /// His words that started a variation.
    words: Option<String>,
}

/// One open Product's live lines of work: the main line first, then its variations by number.
#[derive(Serialize)]
struct ProductLines {
    product: String,
    name: String,
    lines: Vec<LineChoice>,
}

#[derive(Serialize)]
struct Tokens {
    tokens: Vec<TokenRow>,
    /// What a token can be made for: each open Product with its live lines.
    lines: Vec<ProductLines>,
    /// The setup links made since the password was first set, newest first:
    /// each is a way to a new password, made on the kernel's own machine.
    setup_links: Vec<SetupLinkRow>,
}

#[derive(Serialize)]
struct SetupLinkRow {
    made_ms: provost_model::Ms,
    /// When it was used to set a new password; none where it was not.
    used_ms: Option<provost_model::Ms>,
    /// Until when it can still be used; none once it was used or is too old.
    good_until_ms: Option<provost_model::Ms>,
}

fn run(front: &Front, _call: &Call) -> Result<Value, Refusal> {
    // Read and let go before any Product is held: the two are never held together.
    let tokens = front.own().tokens()?;
    let now_ms = front.now_ms();
    let setup_links = front
        .own()
        .setup_links_since_password()?
        .into_iter()
        .map(|link| {
            let until = link.made_ms + crate::who::SETUP_CODE_GOOD_MS;
            SetupLinkRow { made_ms: link.made_ms, used_ms: link.used_ms, good_until_ms: Some(until).filter(|until| link.used_ms.is_none() && *until > now_ms) }
        })
        .collect();
    let mut lines = Vec::new();
    for id in front.product_ids() {
        let found = front.read(&id, |store| {
            let copy = store.record().copy();
            let name = copy.product_wide::<provost_model::Product>(provost_model::kind::PRODUCT)?.into_iter().next().map(|stored| stored.value.name).unwrap_or_default();
            let mut live: Vec<provost_model::Line> =
                copy.product_wide::<provost_model::Line>(provost_model::kind::LINE)?.into_iter().map(|stored| stored.value).filter(|line| line.state == provost_model::LineState::Live).collect();
            live.sort_by_key(|line| (!line.main, line.n));
            Ok(ProductLines { product: id.clone(), name, lines: live.into_iter().map(|line| LineChoice { n: line.n, main: line.main, letter: line.letter, of: line.of, words: line.words }).collect() })
        });
        // A Product that cannot be read now is left out of the choice; its own page says why.
        if let Ok(found) = found {
            lines.push(found);
        }
    }
    serde_json::to_value(Tokens { tokens, lines, setup_links }).map_err(Refusal::internal)
}
