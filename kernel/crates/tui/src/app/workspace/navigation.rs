//! The rail chooses a context. Only an explicit view or an attached terminal
//! opens a tab. All writes stay on the page that owns the read and revision.
use super::*;

fn record(name: RouteName) -> bool {
    matches!(
        name,
        RouteName::Product | RouteName::Outcome | RouteName::Release | RouteName::Feature | RouteName::Task
    )
}

pub(in crate::app) fn ensure_spec(place: &Place, data: &mut Value) {
    let page = data.at("page");
    if !page.has("thing") || page.at("doc").has("name") {
        return;
    }
    let name = match place.name {
        RouteName::Product => "spec.md".into(),
        RouteName::Outcome | RouteName::Release | RouteName::Feature | RouteName::Task => {
            let Some(id) = place.thing.as_deref() else { return };
            format!("{}s/{id}/spec.md", place.name.as_str())
        }
        _ => return,
    };
    data["page"]["doc"] = serde_json::json!({"name":name,"revision":0});
}

fn launch() -> Item {
    Item::new("Start agent session").act("frame:view:start")
}

impl Desk {
    pub(in crate::app) fn remember_product(&mut self, frame: &Value) {
        let banner = frame.at("banner");
        let Some(id) = banner.at("product").text("id") else { return };
        let Some(line) = frame.at("line").as_u64() else { return };
        let view = frame.at("in_view");
        if view.is_null() || view.b("main") {
            self.mains.insert(id.into(), line);
        }
        self.names
            .insert((id.into(), line), view.text("letter").unwrap_or("Original").into());
    }

    pub(super) fn scope_name(&self, place: &Place, compare: bool) -> String {
        let Some(id) = place.product.as_ref() else {
            return "Provost".into();
        };
        let mut target = self
            .products
            .iter()
            .find(|p| &p.id == id)
            .map_or_else(|| id.clone(), |p| p.name.clone());
        if let Some(n) = place.line {
            let main = self.mains.get(id) == Some(&n);
            if !main || compare {
                target.push_str(" › ");
                if main {
                    target.push_str("main");
                } else {
                    target.push_str(
                        &self
                            .names
                            .get(&(id.clone(), n))
                            .cloned()
                            .unwrap_or_else(|| format!("Variation {n}")),
                    );
                }
            }
        }
        if let Some(thing) = &place.thing {
            target.push_str(" › ");
            target.push_str(thing);
        }
        target
    }
}

impl App {
    pub(super) fn target_name(&self) -> String {
        self.desk.scope_name(&self.session_place(), false)
    }

    pub(super) fn pinned(&self, href: &str) -> String {
        let place = Place::parse(href);
        let Some(id) = &place.product else { return href.to_string() };
        let line = place.line.or_else(|| {
            if self.place.product == place.product {
                self.session_place().line
            } else {
                self.desk.mains.get(id).copied()
            }
        });
        with_query(href, &[("v", line.map(|v| v.to_string()))])
    }

    pub(in crate::app) fn workspace_screen(&self, mut screen: Screen, sub: &str) -> Screen {
        let Some(shown) = self.shown.as_ref() else { return screen };
        let page = shown.data.at("page");
        if self.desk.embedded
            && shown.place.name == RouteName::Products
            && sub == "needs"
            && let Body::List(rows) = &mut screen.body
        {
            let pending = self.desk.pending();
            rows.retain(|row|!matches!(row,Row::Item(item) if matches!(item.press.as_ref().map(|p|&p.act),Some(Act::Go(href)) if Place::parse(href).name==RouteName::Need)));
            for (_, _, label, href) in pending {
                rows.push(Row::Item(Item::new(label).go(href)));
            }
            rows.push(Row::Section("Earlier decisions".into()));
            for product in &self.desk.products {
                for v in &product.needs {
                    let href = with_query(&page_under(&product.href, "needs"), &[("v", Some(v.i("line").to_string()))]);
                    let title = self.desk.scope_name(&Place::parse(&href), false);
                    rows.push(Row::Item(Item::new(title).go(href)));
                }
            }
        }
        if self.desk.embedded && sub == "doc" {
            screen.name = "Specification".into();
            if let Body::Text { lines, items, .. } = &mut screen.body {
                let thing = page.at("thing");
                let mut section = |heading: &str, text: &str| {
                    lines.push(vec![]);
                    lines.push(vec![crate::menu::bold(heading)]);
                    lines.extend(text.lines().map(|line| vec![t(line)]));
                };
                match shown.place.name {
                    RouteName::Feature => {
                        section("Tasks", "");
                        for task in page.list("tasks") {
                            let name = format!(
                                "{} {}",
                                task.s("id"),
                                task.text("name").or_else(|| task.text("title")).unwrap_or_else(|| task.s("text"))
                            );
                            section(&name, task.s("state"));
                            if items.len() < 5
                                && let Some(href) = task.text("href")
                            {
                                items.push(Item::new(name).go(href));
                            }
                        }
                        section("Verification", thing.s("check"));
                        for check in page.list("checks") {
                            section(check.s("name"), check.s("status"));
                        }
                        items.extend([
                            Item::new("All Tasks").sub("tasks"),
                            Item::new("Verification").sub("checks"),
                            Item::new("Attempts").sub("passes"),
                        ]);
                    }
                    RouteName::Outcome => {
                        section("Intent", thing.s("intent"));
                        section("Acceptance", page.at("acceptance").s("name"));
                        items.extend([
                            Item::new("Acceptance and evidence").sub("evidence"),
                            Item::new("Features").sub("features"),
                        ]);
                    }
                    RouteName::Release => {
                        section(
                            "Readiness",
                            &format!("{} – {} · {}", thing.s("starts"), thing.s("due"), thing.s("state")),
                        );
                        items.extend([Item::new("Features").sub("features"), Item::new("Dates and budget").sub("given")]);
                    }
                    RouteName::Task => {
                        section("Result", thing.s("result"));
                        items.extend([
                            Item::new("Requirements and result").sub("owed"),
                            Item::new("Related Features").sub("features"),
                        ]);
                    }
                    RouteName::Product => {
                        section("Work", page.at("work").s("overview"));
                        items.extend([
                            Item::new("Product settings").go(page_under(&shown.place.address, "configure")),
                            Item::new("Work details").go(page_under(&shown.place.address, "leaving")),
                        ]);
                    }
                    _ => {}
                }
            }
            return screen;
        }
        if !self.desk.enabled {
            return screen;
        }
        if sub == "provost" {
            screen.pinned.0 = Some(launch());
            return screen;
        }
        let product = shown.place.name == RouteName::Product;
        let collection = product && matches!(sub, "outcomes" | "features" | "releases");
        if (!sub.is_empty() && !collection)
            || !record(shown.place.name)
            || !page.has("thing")
            || shown.place.q("sources").is_some()
            || shown.place.q("tab").is_some()
            || !shown.place.hash.is_empty()
        {
            return screen;
        }
        let banner = shown.frame.at("banner");
        let owner = banner.at("product").s("name");
        let back = match self.stack.below() {
            Some(level) if matches!(level.sub.as_str(), "outcomes" | "features" | "releases") => {
                // A search can jump from one Product's list into another.
                let parent = Place::parse(&level.address);
                let name = self.desk.products.iter().find(|p| Some(&p.id) == parent.product.as_ref())
                    .map_or_else(|| parent.product.as_deref().unwrap_or(owner), |p| p.name.as_str());
                format!("{} in {name}", level.name)
            }
            Some(level) if level.address != "/" || !level.sub.is_empty() => level.name.clone(),
            _ => "All Products".into(),
        };
        if !collection {
            let mut items = Vec::new();
            if product {
                for (name, sub) in [("Outcomes", "outcomes"), ("Releases", "releases"), ("Features", "features")] {
                    let mut item = Item::new(format!("{name} ›")).sub(sub);
                    if let Some(row) = draw::items_of(&screen).iter().find(|i| plain(&i.label) == name) {
                        item.note = row.note.clone();
                    }
                    items.push(item);
                }
            }
            for (label, key) in [
                ("Specification", "spec"),
                ("Sources", "sources"),
                ("Activity", "activity"),
                ("Runs", "runs"),
            ] {
                items.push(Item::new(label).act(format!("frame:view:{key}")));
            }
            if product {
                items.push(Item::new("Delivery").act("frame:view:delivery"));
            }
            let thing = page.at("thing");
            let name = thing.text("name").or_else(|| thing.text("title")).unwrap_or(&screen.name);
            let mut rail = Screen::items(name, items);
            rail.refusal = screen.refusal;
            rail.acts = screen.acts.into_iter().filter(|a| a.short != "Tasks").collect();
            screen = rail;
        }
        let kind = words::name_of(shown.place.name);
        let mut detail = match &shown.place.thing {
            _ if collection => owner.to_owned(),
            Some(id) if id != &screen.name => format!("{kind} · {id}"),
            _ => kind.into(),
        };
        let variation = words::variation_in_view(&shown.frame).map(|line| line.text("letter").unwrap_or("Original"));
        if let Some(name) = variation {
            detail.push_str(&format!(" · {name}"));
        }
        screen.rail = Some(crate::menu::RailContext { back, detail });
        screen.pinned.0 = Some(launch());

        // These figures always belong to the Product, including on a Release
        // with its own dates or on a different Variation of the same record.
        let shared = self
            .desk
            .products
            .iter()
            .find(|p| Some(&p.id) == shown.place.product.as_ref())
            .map_or(banner, |p| &p.banner);
        let figure = shared.at("velocity");
        let standing = crate::words::format::standing_words(figure.s("standing"));
        let velocity = match crate::words::format::rail_velocity(figure) {
            Some(value) if !standing.is_empty() => format!("{value} {standing}"),
            Some(value) => value,
            None => "Not yet measured".into(),
        };
        let pace = shared
            .at("pace")
            .at("last")
            .number("minutes")
            .map(crate::words::format::minutes)
            .unwrap_or_else(|| "Not yet measured".into());
        if let Body::List(rows) = &mut screen.body {
            rows.extend([
                Row::Section("PRODUCT-WIDE".into()),
                Row::Item(Item::new("Velocity").note(velocity).act("frame:view:velocity")),
                Row::Item(Item::new("Pace").note(pace).act("frame:view:pace")),
                Row::Item(Item::new("Variations").note(variation.unwrap_or_default()).act("frame:view:variations")),
            ]);
        }
        screen
    }

    pub(in crate::app) fn open_view(&mut self, name: &str) {
        if name == "start" {
            self.desk.tabs.focused = false;
            self.enter_session(None, true);
            return;
        }
        let at = self.session_place();
        let scope = self.pinned(at.path());
        let product = self.pinned(&self.home());
        let (title, href, sub) = match name {
            "spec" => ("Specification", scope.clone(), "doc"),
            "sources" => (
                "Sources",
                with_query(
                    &scope,
                    &[if at.thing.is_some() {
                        ("sources", Some("here".into()))
                    } else {
                        ("tab", Some("sources".into()))
                    }],
                ),
                "",
            ),
            "activity" => ("Activity", with_query(&page_under(&product, "changed"), &[("thing", at.thing)]), ""),
            "runs" if at.thing.is_some() => ("Runs", scope.clone(), "runs"),
            "runs" => ("Runs", with_query(&product, &[("tab", Some("runs".into()))]), ""),
            "delivery" => ("Delivery", with_query(&product, &[("tab", Some("delivery".into()))]), ""),
            "velocity" => ("Velocity", page_under(&product, "measures"), "velocity"),
            "pace" => ("Pace", page_under(&product, "measures"), "pace"),
            "variations" => ("Variations", page_under(&product, "variations"), ""),
            "summaries" => ("Products", "/".into(), "summaries"),
            "needs" => ("Needs you", "/".into(), "needs"),
            _ => return,
        };
        let scope = match name {
            "summaries" | "needs" => "/".into(),
            "delivery" => product,
            _ => scope,
        };
        self.open_page(title, href, sub, scope);
    }

    pub(in crate::app) fn workspace_link(&mut self, href: &str) -> bool {
        let at = Place::parse(href);
        if matches!(at.name, RouteName::Products | RouteName::NotFound)
            || (record(at.name) && at.q("tab").is_none() && at.q("sources").is_none() && at.hash.is_empty())
        {
            return false;
        }
        let scope = match at.product.as_deref() {
            None => "/".into(),
            Some(product) if at.name == RouteName::Need => self.pinned(&with_query(
                &format!("/p/{}", crate::place::encoded(product)),
                &[("v", at.line.map(|v| v.to_string()))],
            )),
            Some(_) if self.place.product == at.product && (at.line.is_none() || at.line == self.place.line) => {
                self.pinned(self.place.path())
            }
            Some(product) => self.pinned(&with_query(
                &format!("/p/{}", crate::place::encoded(product)),
                &[("v", at.line.map(|v| v.to_string()))],
            )),
        };
        let title = match at.q("tab") {
            Some("sources") => "Sources",
            Some("runs") => "Runs",
            Some("delivery") => "Delivery",
            _ if at.q("sources").is_some() => "Sources",
            _ if at.name == RouteName::Changed => "Activity",
            _ if at.name == RouteName::ProfileRuns => "Profile runs",
            _ if at.name == RouteName::Need => at.thing.as_deref().unwrap_or("Needs you"),
            _ => words::name_of(at.name),
        };
        self.open_page(title, self.pinned(href), "", scope);
        true
    }
}
