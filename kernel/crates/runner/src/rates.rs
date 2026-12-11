//! The rates by which tokens are turned into an estimate of cost, for an
//! agent tool that reports tokens and no dollars (Codex, Antigravity). One file, dated:
//! the vendor's published rate on the day it was read. It is not his bill.
//! Signed in on a plan he is billed nothing by the token, and the figure is
//! what the same tokens would cost at the published rate. Budgets and his
//! limits stop on it (item 196); a page shows it as "about".
//!
//! To bring it up to date: read the page named in `SOURCE`, change the
//! rows and `READ_ON`, and nothing else.

use provost_front::model::Cents;

/// The day the rates below were read, and where.
pub const READ_ON: &str = "2026-12-10";
pub const SOURCE: &str = "https://developers.openai.com/api/docs/pricing";

/// One model's published rate, in dollars for a million tokens: the standard rate for a request of
/// ordinary length (the page has dearer rates for a long context and for priority, and cheaper ones for
/// batch work; none of them is used).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Rate {
    pub model: &'static str,
    /// Input read new.
    pub input: f64,
    /// Input read from the cache.
    pub cached_input: f64,
    /// Input written to the cache (the page's 30-minute rate).
    pub cache_write: f64,
    /// Output, the model's reasoning included.
    pub output: f64,
}

/// OpenAI's models as Codex may be set to them, read from `SOURCE` on `READ_ON`.
pub const OPENAI: &[Rate] = &[
    Rate { model: "gpt-6.2-astra", input: 8.00, cached_input: 0.40, cache_write: 10.00, output: 40.00 },
    Rate { model: "gpt-6.2-sol", input: 2.00, cached_input: 0.10, cache_write: 2.50, output: 10.00 },
    Rate { model: "gpt-6-astra", input: 10.00, cached_input: 1.00, cache_write: 12.50, output: 50.00 },
];

/// The model whose rate Codex's tokens are counted at. Codex's stream does not name the model a session
/// ran on (`codex exec --json`, 0.174.0), so this rate stands for sessions without a model override. Where his Codex is
/// set to another model, the estimate is off by the difference of the two rates until this names it.
pub const CODEX_COUNTED_AS: &str = "gpt-6.2-astra";

/// Where Google's rates below were read, on `READ_ON`.
pub const GOOGLE_SOURCE: &str = "https://ai.google.dev/gemini-api/docs/pricing";

/// Google's models as Antigravity may be set to them, read from `GOOGLE_SOURCE` on `READ_ON`: the paid
/// tier's standard rate of the Gemini Developer API. A model's name here is the first part of
/// Antigravity's own names for it, which end in the reasoning effort (`gemini-4-hydrogen-high`). The page
/// prices no writing to the cache by the token and Antigravity says no such tokens: that figure is the
/// input's, and is never used. A model Antigravity can run that is not here (another vendor's among
/// them) has no rate: a session on it has a cost that is not known.
pub const GOOGLE: &[Rate] = &[
    Rate { model: "gemini-4-hydrogen", input: 1.50, cached_input: 0.075, cache_write: 1.50, output: 7.50 },
    Rate { model: "gemini-4-carbon", input: 4.00, cached_input: 0.20, cache_write: 4.00, output: 20.00 },
    Rate { model: "gemini-4-neon", input: 3.00, cached_input: 0.15, cache_write: 3.00, output: 15.00 },
];

/// The model an Antigravity session is counted as where its stream names none: the stream names the
/// model only where one was set on the command line, and Provost sets none. `None`: such a session's
/// cost is not known.
pub const ANTIGRAVITY_COUNTED_AS: Option<&str> = Some("gemini-4-hydrogen");

/// The tokens one start of a tool said it used, under the names Codex gives them (`turn.completed`).
/// `input` is all the input, what was read from the cache and what was written to it included;
/// `output` is all the output, the reasoning included.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Tokens {
    pub input: u64,
    pub cached_input: u64,
    pub cache_write: u64,
    pub output: u64,
}

/// A model's rate, by its name.
pub fn of(model: &str) -> Option<&'static Rate> {
    OPENAI.iter().find(|rate| rate.model == model)
}

/// The rate Codex's tokens are counted at.
pub fn codex() -> &'static Rate {
    of(CODEX_COUNTED_AS).unwrap_or(&OPENAI[0])
}

/// The rate an Antigravity session's tokens are counted at, by the model its stream named (`None`: it
/// named none). `None`: no published rate is held for it, and its cost is not known.
pub fn antigravity(model: Option<&str>) -> Option<&'static Rate> {
    let model = model.or(ANTIGRAVITY_COUNTED_AS)?;
    GOOGLE.iter().filter(|rate| model == rate.model || model.strip_prefix(rate.model).is_some_and(|rest| rest.starts_with('-'))).max_by_key(|rate| rate.model.len())
}

/// What tokens would cost at a rate, in whole cents, rounded to the nearest.
pub fn cents(rate: &Rate, tokens: &Tokens) -> Cents {
    let new = tokens.input.saturating_sub(tokens.cached_input).saturating_sub(tokens.cache_write);
    let dollars = (new as f64 * rate.input + tokens.cached_input as f64 * rate.cached_input + tokens.cache_write as f64 * rate.cache_write + tokens.output as f64 * rate.output) / 1_000_000.0;
    crate::stream::cents_of(dollars)
}

/// How many tokens a sum buys at a rate's price for input read new. A rough bound, and unproven: most
/// of a session's tokens are input, output is dearer and input from the cache far cheaper. Used only
/// for the tool's own token budget (`adaptor`, behind its switch, which is off).
pub fn tokens_for(rate: &Rate, cents: Cents) -> u64 {
    ((cents.max(0) as f64 / 100.0) / rate.input * 1_000_000.0).floor() as u64
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tokens_are_counted_at_the_published_rate_each_kind_at_its_own() {
        let rate = Rate { model: "made-up", input: 8.00, cached_input: 0.40, cache_write: 10.00, output: 40.00 };
        // A million of each kind: the input read new is what is left of the whole input.
        let tokens = Tokens { input: 3_000_000, cached_input: 1_000_000, cache_write: 1_000_000, output: 1_000_000 };
        assert_eq!(cents(&rate, &tokens), 800 + 40 + 1_000 + 4_000);
        // Rounded to the nearest cent; nothing used is nothing; a cached count above the whole input takes nothing below zero.
        assert_eq!(cents(&rate, &Tokens { input: 20_000, cached_input: 10_000, cache_write: 0, output: 1_000 }), 12);
        assert_eq!(cents(&rate, &Tokens::default()), 0);
        assert_eq!(cents(&rate, &Tokens { input: 10, cached_input: 1_000_000, cache_write: 0, output: 0 }), 40);
        assert_eq!(tokens_for(&rate, 800), 1_000_000);
    }

    #[test]
    fn the_file_is_dated_and_the_model_codex_is_counted_as_has_a_rate() {
        assert_eq!(READ_ON.len(), 10);
        assert_eq!(codex().model, CODEX_COUNTED_AS);
        assert!(OPENAI.iter().all(|rate| rate.cached_input < rate.input && rate.input < rate.output));
        assert!(GOOGLE.iter().all(|rate| rate.cached_input < rate.input && rate.input < rate.output));
    }

    #[test]
    fn antigravitys_rate_is_the_named_models_by_the_first_part_of_its_name_and_none_where_no_rate_is_held() {
        // The tool's own names end in the reasoning effort; the rate is the model's.
        assert_eq!(antigravity(Some("gemini-4-hydrogen-xhigh")).map(|rate| rate.model), Some("gemini-4-hydrogen"));
        assert_eq!(antigravity(Some("gemini-4-carbon")).map(|rate| rate.model), Some("gemini-4-carbon"));
        // A model with no rate held, another vendor's among them, and a name that only begins alike: not known.
        assert_eq!((antigravity(Some("gemini-3.8-flash-high")), antigravity(Some("made-up-sonnet")), antigravity(Some("gemini-4-hydrogenous"))), (None, None, None));
        // The stream named none: the one model such a session is counted as.
        assert_eq!(antigravity(None).map(|rate| rate.model), ANTIGRAVITY_COUNTED_AS);
    }
}
