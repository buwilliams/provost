//! All Variations belong to the Product. Switching is a read, distinct
//! from enabling work, deployment and changing the main role.
use super::{Ask, Bit, Cx, Effect, Field, Item, Page, Press, Screen, Tab, bold, muted, t};
use crate::client::Refusal;
use crate::input::TextBox;
use crate::json::J;
use crate::parts::lines::{Lines, acts_of, dev_words};
use crate::place::{Place, with_query};
use serde_json::{Value, json};

/// What differs from the base line: commits of its own, the documents named, the things linked. One line each.
fn differs(column: &Value) -> Vec<Vec<Bit>> {
    let differs = column.at("differs");
    if differs.is_null() {
        return vec![vec![muted("–")]];
    }
    let commits = match differs.whole("commits") {
        None => Some("Commits of its own: not known yet".to_owned()),
        Some(0) => None,
        Some(1) => Some("1 commit of its own".to_owned()),
        Some(more) => Some(format!("{more} commits of its own")),
    };
    let documents: Vec<&str> = differs.list("documents").iter().filter_map(Value::as_str).collect();
    let things = differs.list("things");
    if commits.is_none() && documents.is_empty() && things.is_empty() {
        return vec![vec![muted("Nothing yet.")]];
    }
    let mut lines: Vec<Vec<Bit>> = Vec::new();
    if let Some(commits) = commits {
        lines.push(vec![t(commits)]);
    }
    if !documents.is_empty() {
        lines.push(vec![t(format!("Documents: {}", documents.join(", ")))]);
    }
    if !things.is_empty() {
        let n = column.at("line").i("n");
        let mut bits: Vec<Bit> = Vec::new();
        for (at, thing) in things.iter().enumerate() {
            if at > 0 {
                bits.push(t(", "));
            }
            bits.push(
                Press::go(thing.s("id"), thing.s("href"))
                    .title(thing.s("name"))
                    .key(format!("var:thing:{n}:{}", thing.s("id")))
                    .into(),
            );
        }
        lines.push(bits);
    }
    lines
}

#[derive(Default)]
pub struct Variations {
    dev: Lines,
    name: TextBox,
    deletion: TextBox,
    preview: Option<Value>,
    refusal: Option<String>,
    busy: bool,
}

pub fn page(_: &Place) -> Box<dyn Page> {
    Box::new(Variations {
        name: TextBox::line(),
        deletion: TextBox::line(),
        ..Variations::default()
    })
}

fn title(row: &Value) -> &str {
    if row.b("main") {
        "main"
    } else {
        row.text("letter").unwrap_or("Original")
    }
}

fn choice(cx: &Cx, key: &str, n: i64) -> String {
    with_query(
        cx.frame.at("banner").at("product").s("href"),
        &[("v", Some(n.to_string())), (key, Some(n.to_string()))],
    )
}

fn rows(data: &Value) -> Vec<Value> {
    data.at("compare").list("columns").iter().map(|c| c.at("line").clone()).collect()
}

fn action(label: &str, name: &str, n: i64) -> Item {
    Item::new(label).act(format!("{name}:{n}"))
}

impl Page for Variations {
    fn read(&self, place: &Place) -> Vec<Ask> {
        vec![Ask::of("place").at(place).with("compare", true)]
    }

    fn took(&mut self, cx: &Cx, _first: bool) -> Vec<Effect> {
        self.dev.took(acts_of(cx, false).as_ref(), &rows(cx.data))
    }

    fn screen(&self, cx: &Cx, sub: &str) -> Option<Screen> {
        let columns = cx.data.at("compare").list("columns");
        let locked = cx.frame.at("banner").at("record").b("read_only");
        let selected = cx.frame.i("line");
        let line = |n| columns.iter().map(|col| col.at("line")).find(|line| line.i("n") == n);
        let current = line(selected)?;
        let screen = if sub.is_empty() {
            let mut items = Vec::new();
            if !locked {
                items.push(Item::new("Create Variation").sub("create"));
            }
            for col in columns {
                let row = col.at("line");
                let n = row.i("n");
                let state = if row.s("state") == "live" { "Enabled" } else { "Paused" };
                let active = if n == selected { " · selected" } else { "" };
                let own = if row.b("main") {
                    row.text("letter").map(|s| format!(" · {s}")).unwrap_or_default()
                } else {
                    String::new()
                };
                items.push(
                    Item::new(format!("{}{own}", title(row)))
                        .note(format!("{state}{active} · {} running", row.i("running")))
                        .sub(format!("copy:{n}")),
                );
            }
            Screen::items("Variations", items).say(format!("Working in {}. All copies share this Product’s budget.", title(current)))
        } else if sub == "create" {
            Screen::form(
                "Create Variation",
                vec![Field::new("Name", "name")],
                vec![Item::new("Create and switch").act("create").off(self.busy)],
            )
            .say(format!("Copy the saved Contract from {}. Work starts paused.", title(current)))
        } else if sub.starts_with("lines:") {
            return self.dev.screen(cx, sub, &rows(cx.data));
        } else {
            let (what, n) = sub.split_once(':')?;
            let n = n.parse::<i64>().ok()?;
            let row = line(n)?;
            match what {
                "copy" => {
                    let mut items = Vec::new();
                    if n != selected {
                        items.push(Item::new("Switch").go(choice(cx, "switch", n)));
                        items.push(Item::new("Compare").go(choice(cx, "compare", n)));
                    }
                    let live = row.s("state") == "live";
                    if !locked {
                        items.push(Item::new(if live { "Pause work" } else { "Resume work" }).sub(format!("work:{n}")));
                        if !row.b("main") {
                            items.push(action("Make main", "preview", n).off(self.busy));
                            if !live && n != selected {
                                items.push(Item::new("Delete").sub(format!("delete:{n}")));
                            }
                        }
                        let dev = row.at("dev");
                        if dev.b("his") && live {
                            match dev.s("state") {
                                "not_on_dev" => items.push(action("Put on DEV", "lines:askput", n)),
                                "on_dev" | "behind" => {
                                    items.push(action("See on DEV", "lines:see", n));
                                    items.push(Item::new("Take off DEV").sub(format!("off:{n}")));
                                }
                                _ => {}
                            }
                        }
                    }
                    let mut lines = vec![vec![bold(format!(
                        "{} · {}",
                        if live { "Enabled" } else { "Paused" },
                        dev_words(row, cx.zone)
                    ))]];
                    if n != selected {
                        lines.push(vec![bold(format!("Differences from {}", title(current)))]);
                        lines.extend(differs(columns.iter().find(|col| col.at("line").i("n") == n)?));
                    }
                    Screen::text(title(row), lines).with_items(items)
                }
                "work" if row.s("state") == "live" => Screen::confirm(
                    "Pause work",
                    format!("Pause {} and stop its {} running agents?", title(row), row.i("running")),
                    Press::act("Pause work", format!("pause:{n}")),
                ),
                "work" => {
                    let col = columns.iter().find(|c| c.at("line").i("n") == n)?;
                    let impact = format!(
                        "Enable {}? {} ready Tasks and {} eligible Features before Product limits. Agents can start paid work against the shared Product budget.",
                        title(row),
                        col.i("ready_tasks"),
                        col.i("eligible_features")
                    );
                    Screen::confirm("Resume work", impact, Press::act("Resume work", format!("resume:{n}")))
                }
                "off" => Screen::confirm(
                    "Take off DEV",
                    format!("Stop the DEV deployment of {}?", title(row)),
                    Press::act("Take off DEV", format!("lines:off:{n}")),
                ),
                "delete" => {
                    let typed = row.text("letter").map(str::to_string).unwrap_or_else(|| n.to_string());
                    Screen::form(
                        "Delete Variation",
                        vec![Field::new("Confirm name", "delete")],
                        vec![action("Delete Variation", "delete", n).off(self.busy)],
                    )
                    .say(format!("Delete this saved copy and its branch. Type {typed} to confirm."))
                }
                "main" => {
                    let preview = self.preview.as_ref().filter(|p| p.at("line").i("n") == n)?;
                    let mut lines = vec![
                        vec![bold(format!("Make {} main?", title(row)))],
                        vec![t(format!(
                            "The previous main stays available. {} other copies, {} running agents. Work states, DEV and Git are unchanged.",
                            preview.list("others").len(),
                            preview.i("running")
                        ))],
                        vec![t(format!("Missing commits: {}.", preview.i("landings_not_in_it")))],
                        vec![bold("Differences")],
                    ];
                    lines.extend(preview.list("changes").iter().filter_map(Value::as_str).map(|s| vec![t(s)]));
                    Screen::text("Make main", lines)
                        .with_items(vec![
                            action("Make main", "main", n).off(self.busy),
                            Item::new("No").press(Press::back("")),
                        ])
                        .tab(Tab::No)
                }
                _ => return None,
            }
        };
        Some(screen.refused(self.refusal.as_ref().or(self.dev.error.as_ref())))
    }

    fn press(&mut self, act: &str, cx: &Cx) -> Vec<Effect> {
        let Some(acts) = acts_of(cx, false) else { return vec![] };
        if acts.locked || self.busy {
            return vec![];
        }
        if let Some(effects) = self.dev.press(act, Some(&acts)) {
            return effects;
        }
        let product = acts.product;
        let line = cx.frame.i("line");
        let (what, n) = act
            .split_once(':')
            .map_or((act, 0), |(k, n)| (k, n.parse::<i64>().unwrap_or_default()));
        let (name, body) = match what {
            "create" => (
                "make",
                json!({"product":product,"line":line,"kind":"variation","name":self.name.text()}),
            ),
            "pause" => ("drop", json!({"product":product,"variation":n})),
            "resume" => ("change", json!({"product":product,"variation":n,"state":"live"})),
            "preview" => ("main", json!({"product":product,"variation":n,"preview":true})),
            "main" => {
                let Some(preview) = self.preview.as_ref().filter(|p| p.at("line").i("n") == n) else {
                    return vec![];
                };
                ("main", json!({"product":product,"variation":n,"revision":preview.i("revision")}))
            }
            "delete" => ("delete", json!({"product":product,"variation":n,"name":self.deletion.text()})),
            _ => return vec![],
        };
        self.busy = true;
        self.refusal = None;
        vec![Effect::Change {
            tag: act.to_owned(),
            name: name.into(),
            body,
        }]
    }

    fn answered(&mut self, tag: &str, answer: Result<Value, Refusal>, cx: &Cx) -> Vec<Effect> {
        if let Some(effects) = self.dev.answered(tag, &answer) {
            return effects;
        }
        self.busy = false;
        match answer {
            Err(e) => {
                self.refusal = Some(e.message);
                if tag.starts_with("main:") {
                    self.preview = None;
                    return vec![Effect::Back];
                }
                vec![]
            }
            Ok(data) if tag.starts_with("preview:") => {
                let n = data.at("line").i("n");
                self.preview = Some(data);
                vec![Effect::Sub(format!("main:{n}"))]
            }
            Ok(data) if tag == "create" => {
                self.name.clear();
                vec![
                    Effect::Back,
                    Effect::Again,
                    Effect::Go(choice(cx, "switch", data.at("thing").i("n"))),
                ]
            }
            Ok(_) => {
                self.preview = None;
                self.deletion.clear();
                vec![Effect::Back, Effect::Back, Effect::Again]
            }
        }
    }

    fn text(&mut self, id: &str) -> Option<&mut TextBox> {
        match id {
            "name" => Some(&mut self.name),
            "delete" => Some(&mut self.deletion),
            _ => None,
        }
    }
}
