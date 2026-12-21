//! Fetch record links only while someone is searching. Read one Product at a
//! time, starting with the current line. Navigation and PTY input never wait.
use super::*;

pub(super) struct Index {
    fetched: Instant,
    pub commands: Vec<(String, Command)>,
}

impl App {
    pub(super) fn product_roots(&self) -> Vec<(String, String)> {
        let mut roots = Vec::new();
        if let Some(product) = &self.place.product {
            let name = self.desk.products.iter().find(|p| &p.id == product).map(|p| &p.name).unwrap_or(product);
            roots.push((name.clone(), self.home()));
        }
        roots.extend(
            self.desk.products.iter().filter(|p| self.place.product.as_ref() != Some(&p.id)).map(|p| (p.name.clone(), p.href.clone())),
        );
        roots
    }

    pub(super) fn index_next(&mut self) {
        if self.desk.indexing.is_some()
            || self.desk.live_only
            || self.desk.themes
            || self.desk.palette.as_deref().is_none_or(|s| s.trim().is_empty())
        {
            return;
        }
        let Some((_, href)) = self
            .product_roots()
            .into_iter()
            .find(|(_, href)| self.desk.index.get(href).is_none_or(|i| i.fetched.elapsed() >= Duration::from_secs(60)))
        else {
            return;
        };
        let place = Place::parse(&href);
        let ticket = Client::fresh_key();
        self.desk.indexing = Some(ticket.clone());
        self.spawn(move |client| {
            let data = App::read_all(client, &[Ask::of("place").at(&place)]).unwrap_or_default();
            let tasks = if data.has("page") {
                App::read_all(client, &[Ask::of("needs").at(&place).with("tasks", true)]).unwrap_or_default()
            } else {
                Value::Null
            };
            Msg::Search { ticket, href, data, tasks }
        });
    }

    pub(in crate::app) fn index_result(&mut self, ticket: String, href: String, data: &Value, tasks: &Value) {
        if self.desk.indexing.as_ref() != Some(&ticket) {
            return;
        }
        self.desk.indexing = None;
        let mut commands = Vec::new();
        let page = data.at("page");
        let readonly = data.at("frame").at("banner").at("record").b("read_only");
        let mut review = |name: &str, link: &str, row: &Value| {
            if !readonly && let Some(control) = row.get("control") {
                let (verb, action) = if control.b("paused") { ("Start", "work:resume") } else { ("Pause", "work:pause") };
                commands.push((format!("{verb} {name}"), Command::Review(link.into(), action)));
            }
        };
        review(page.at("thing").s("name"), &href, page);
        let mut records = Vec::new();
        for row in ["outcomes", "releases", "features", "runs"].iter().flat_map(|kind| page.list(kind)).chain(tasks.list("assignments")) {
            if let (Some(id), Some(link)) = (row.text("id").or_else(|| row.text("key")), row.text("href")) {
                let name = row.text("name").or_else(|| row.text("title")).or_else(|| row.text("action")).unwrap_or_default();
                let title = format!("{id} {}", cut(&name.replace(char::is_control, " "), 100));
                review(&title, link, row);
                records.push((title, Command::Visit(link.into())));
            }
        }
        records.extend(commands);
        self.desk.index.insert(href, Index { fetched: Instant::now(), commands: records });
        self.index_next();
    }

    // A cached action is only a request for the target's own confirmation.
    // Never send a change based on cached state or on another record's keys.
    pub(super) fn review_action(&mut self) {
        let Some((href, action)) = self.desk.review.take() else { return };
        if self.address() != href {
            return;
        }
        let review = self.with_page(|page, cx| page.screen(cx, "")).flatten().and_then(|screen| {
            screen.acts.into_iter().find(|act| !act.press.off && act.confirm.is_some() && act.press.act == Act::Page(action.into()))
        });
        if let Some(act) = review {
            self.open_sub(SUB_CONFIRM, Kept::Confirm { words: act.confirm.unwrap(), press: act.press }, &act.short);
        } else {
            self.said = Some("That action is no longer available.".into());
        }
    }
}
