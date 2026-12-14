//! The live stream: a page changes when a fact changes, without a reload. The page gives its own read to do
//! again; this file only decides when. The rules are `hud/src/live.ts`: the page's read again when an event is
//! about what is in view; after a drop, the new `hello` compared with what is held and `since` asked. Product
//! Overview also refreshes its Git observations on a timer in `App::tick`.

use crate::app::Msg;
use crate::client::{Client, StreamEvent};
use crate::json::J;
use serde_json::Value;
use std::collections::HashMap;
use std::sync::mpsc::Sender;
use std::sync::Arc;
use std::time::Duration;

/// The page's read is done again at most this often.
pub const SPACING: Duration = Duration::from_millis(250);
/// A stream that dropped is opened again after this long.
pub const REOPEN: Duration = Duration::from_secs(3);

/// What is in view, asked afresh at every event.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct LiveView {
    /// The Product in view; none where no one Product is.
    pub product: Option<String>,
    /// True at the glance: a change to any Product is drawn.
    pub every: bool,
    /// True where a Product made or deleted, or a token changed, is drawn (the glance, the tokens page).
    pub products: bool,
    /// True where run rows of the Product in view are drawn.
    pub runs: bool,
    /// True where machines are drawn.
    pub machines: bool,
    /// True where the open terminals are drawn.
    pub terminals: bool,
}

/// What an event asks of the frame.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Want {
    /// Do the page's own read again (at most once every 250 ms).
    Again,
    /// Ask `since` for this Product after this change, and read again only if something moved.
    Since { product: String, after: i64 },
    /// The stream is live.
    Live,
}

/// What is held between events: the newest change number of each Product, and whether the stream dropped.
#[derive(Clone, Debug, Default)]
pub struct Rules {
    newest: HashMap<String, i64>,
    dropped: bool,
    /// The newer program a `hello` said waits for the next start, as last heard.
    update: Option<String>,
}

impl Rules {
    /// The stream dropped: the next `hello` is compared with what is held.
    pub fn dropped(&mut self) {
        self.dropped = true;
    }

    fn in_view(view: &LiveView, product: &str) -> bool {
        view.every || view.product.as_deref() == Some(product)
    }

    fn catch_up(&mut self, hello: &Value, view: &LiveView) -> Vec<Want> {
        let products: Vec<(String, i64)> = hello.at("products").as_object().map(|all| all.iter().filter_map(|(product, n)| Some((product.clone(), n.as_i64()?))).collect()).unwrap_or_default();
        let moved: Vec<&(String, i64)> = products.iter().filter(|(product, n)| self.newest.get(product) != Some(n)).collect();
        let gone: Vec<String> = self.newest.keys().filter(|held| !products.iter().any(|(product, _)| product == *held)).cloned().collect();
        let any = !moved.is_empty() || !gone.is_empty();
        let viewed_moved = view.product.as_ref().is_some_and(|viewed| moved.iter().any(|(product, _)| product == viewed));
        let held = view.product.as_ref().and_then(|viewed| self.newest.get(viewed).copied());
        for product in &gone {
            self.newest.remove(product);
        }
        for (product, n) in &products {
            self.newest.insert(product.clone(), *n);
        }
        if (view.every || view.products) && any {
            return vec![Want::Again];
        }
        match (&view.product, viewed_moved, held) {
            (Some(product), true, Some(after)) => vec![Want::Since { product: product.clone(), after }],
            (Some(_), true, None) => vec![Want::Again],
            _ => Vec::new(),
        }
    }

    /// One event of the stream, and what it asks.
    pub fn heard(&mut self, event: &StreamEvent, view: &LiveView) -> Vec<Want> {
        let Ok(data) = serde_json::from_str::<Value>(&event.data) else {
            // An event that cannot be read may have been a change: treat it as one and read again.
            return vec![Want::Again];
        };
        match event.event.as_str() {
            "hello" => {
                let mut wants = if self.dropped {
                    self.catch_up(&data, view)
                } else {
                    for (product, n) in data.at("products").as_object().into_iter().flatten() {
                        if let Some(n) = n.as_i64() {
                            self.newest.insert(product.clone(), n);
                        }
                    }
                    Vec::new()
                };
                self.dropped = false;
                // A newer program is ready, and this stream opened after the news of it: the frame is read
                // again, once, so that the line is drawn with no key pressed.
                let update = data.at("update").as_str().map(str::to_owned);
                if update.is_some() && update != self.update && !wants.contains(&Want::Again) {
                    wants.push(Want::Again);
                }
                self.update = update.or(self.update.take());
                wants.push(Want::Live);
                wants
            }
            "change" => {
                let product = data.s("product");
                let n = data.i("n");
                if self.newest.get(product).is_none_or(|held| n > *held) {
                    self.newest.insert(product.to_owned(), n);
                }
                if Rules::in_view(view, product) { vec![Want::Again] } else { Vec::new() }
            }
            "record" if Rules::in_view(view, data.s("product")) => vec![Want::Again],
            "products" if view.products => vec![Want::Again],
            "run" if data.b("moved") && view.runs && view.product.as_deref() == Some(data.s("product")) => vec![Want::Again],
            "machines" if view.machines => vec![Want::Again],
            "terminals" if view.terminals => vec![Want::Again],
            _ => Vec::new(),
        }
    }

    /// What `since` answered: true where the page's read is done again.
    pub fn since_moved(answer: &Result<Value, crate::client::Refusal>) -> bool {
        match answer {
            Ok(since) => since.b("gap") || !since.list("changes").is_empty(),
            // What was missed could not be learned, so everything is read again; that read reports its own failure.
            Err(_) => true,
        }
    }
}

/// One thread reads `/stream` and hands each event to the frame's loop; when the stream ends it says so, waits,
/// and opens it again. It ends when the frame has gone, or when the kernel says he is not signed in (the frame
/// starts it again once he is).
pub fn start(client: Arc<Client>, to: Sender<Msg>) {
    let spawned = std::thread::Builder::new().name("live".to_owned()).spawn(move || {
        loop {
            let ended = client.stream("/stream", |event| event.event.is_empty() || to.send(Msg::Stream(event)).is_ok());
            let refused = ended.err();
            let signed_out = refused.as_ref().is_some_and(crate::client::Refusal::not_signed_in);
            if to.send(Msg::Dropped { signed_out }).is_err() || signed_out {
                return;
            }
            std::thread::sleep(REOPEN);
        }
    });
    // With no thread to read it there is no stream: the frame says "not live" and the pages still read.
    drop(spawned);
}

#[cfg(test)]
mod tests {
    use super::*;

    fn event(name: &str, data: Value) -> StreamEvent {
        StreamEvent { event: name.to_owned(), data: data.to_string() }
    }

    fn at_lantern() -> LiveView {
        LiveView { product: Some("lantern".to_owned()), runs: true, ..LiveView::default() }
    }

    #[test]
    fn the_page_is_read_again_only_for_what_is_in_view() {
        let mut rules = Rules::default();
        let hello = event("hello", serde_json::json!({ "provost": "made-up", "products": { "lantern": 7, "quill": 2 } }));
        assert_eq!(rules.heard(&hello, &at_lantern()), [Want::Live]);
        let change = |product: &str, n: i64| event("change", serde_json::json!({ "product": product, "n": n, "line": 1, "command": "say", "things": [] }));
        assert_eq!(rules.heard(&change("lantern", 8), &at_lantern()), [Want::Again]);
        assert_eq!(rules.heard(&change("quill", 3), &at_lantern()), []);
        let glance = LiveView { every: true, products: true, ..LiveView::default() };
        assert_eq!(rules.heard(&change("quill", 4), &glance), [Want::Again]);
        let run = |moved: bool| event("run", serde_json::json!({ "product": "lantern", "run": "RUN-1", "seq": 4, "moved": moved }));
        assert_eq!(rules.heard(&run(true), &at_lantern()), [Want::Again]);
        assert_eq!(rules.heard(&run(false), &at_lantern()), []);
        assert_eq!(rules.heard(&run(true), &LiveView { product: Some("lantern".to_owned()), ..LiveView::default() }), []);
        assert_eq!(rules.heard(&event("products", serde_json::json!({})), &glance), [Want::Again]);
        assert_eq!(rules.heard(&event("products", serde_json::json!({})), &at_lantern()), []);
        assert_eq!(rules.heard(&StreamEvent { event: "change".to_owned(), data: "not json".to_owned() }, &at_lantern()), [Want::Again]);
    }

    #[test]
    fn a_hello_that_names_a_newer_program_reads_the_frame_again_once() {
        let mut rules = Rules::default();
        let glance = LiveView { every: true, products: true, ..LiveView::default() };
        let hello = |update: Option<&str>| {
            let mut data = serde_json::json!({ "provost": "made-up", "products": { "lantern": 7 } });
            if let Some(version) = update {
                data["update"] = serde_json::json!(version);
            }
            event("hello", data)
        };
        assert_eq!(rules.heard(&hello(None), &glance), [Want::Live]);
        // The stream opened after the news that 0.2.0 is ready: the frame is read again, on any page.
        let mut rules = Rules::default();
        assert_eq!(rules.heard(&hello(Some("0.2.0")), &glance), [Want::Again, Want::Live]);
        assert_eq!(rules.heard(&hello(Some("0.2.0")), &at_lantern()), [Want::Live], "said once");
        rules.dropped();
        assert_eq!(rules.heard(&hello(Some("0.2.0")), &glance), [Want::Live]);
    }

    #[test]
    fn after_a_drop_the_new_hello_is_compared_and_since_is_asked() {
        let mut rules = Rules::default();
        let hello = |lantern: i64| event("hello", serde_json::json!({ "provost": "made-up", "products": { "lantern": lantern } }));
        rules.heard(&hello(7), &at_lantern());
        rules.dropped();
        // Nothing moved while it was away: nothing is read.
        assert_eq!(rules.heard(&hello(7), &at_lantern()), [Want::Live]);
        rules.dropped();
        assert_eq!(rules.heard(&hello(9), &at_lantern()), [Want::Since { product: "lantern".to_owned(), after: 7 }, Want::Live]);
        rules.dropped();
        let glance = LiveView { every: true, products: true, ..LiveView::default() };
        assert_eq!(rules.heard(&hello(11), &glance), [Want::Again, Want::Live]);
        assert!(Rules::since_moved(&Ok(serde_json::json!({ "change": 9, "gap": false, "changes": [{ "n": 8 }] }))));
        assert!(!Rules::since_moved(&Ok(serde_json::json!({ "change": 9, "gap": false, "changes": [] }))));
    }
}
