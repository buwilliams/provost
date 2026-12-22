//! A view owns its page, input fields, history and revision for its lifetime.
//! The shell alone owns the live stream, keyboard focus and terminal input.
use super::*;

#[derive(Default)]
pub(in crate::app) struct Tabs {
    pub(super) entries: Vec<Entry>,
    serial: usize,
    selected: [Option<usize>; 2],
    group: usize,
    pub(super) split: Option<bool>,
    pub(in crate::app) focused: bool,
    rects: [Rect; 2],
    discard: Option<usize>,
    last_record_view: std::collections::HashMap<String, usize>,
}

pub(super) struct Entry {
    id: usize,
    group: usize,
    key: String,
    title: String,
    scope: String,
    start: &'static str,
    page: Option<Box<App>>,
}

impl Entry {
    fn session(&self) -> Option<&str> {
        self.key.strip_prefix("session:")
    }

    fn draft(&self) -> bool {
        self.page.as_ref().is_some_and(|app| {
            app.field.is_some()
                || app.typing
                || app.desk.editing
                || app.stack.top().sub.contains("edit")
                || app.stack.top().sub.contains("new:")
                || !app.stack.top().sub.is_empty() && app.screen.as_ref().is_some_and(|s| s.form)
        })
    }

    fn view_context(&self) -> Option<(Place, String)> {
        let app = self.page.as_ref()?;
        let at = &app.place;
        if at.name == RouteName::Need {
            let mut place = at.clone();
            let id = place.thing.take()?;
            return Some((place, id));
        }
        if at.product.is_some() {
            if !matches!(self.title.as_str(), "Velocity" | "Pace" | "Variations" | "Delivery") {
                return None;
            }
            let mut place = Place::parse(&self.scope);
            place.thing = None;
            return Some((place, self.title.clone()));
        }
        let view = match self.title.as_str() {
            "Needs you" => "Needs You",
            "Products" | "Agent profiles" | "Agent Runs" | "Profile runs" | "Machines" | "Tokens" | "Shutdown" | "Uploads"
            | "New Product" | "Bring in a Product" => &self.title,
            _ => return None,
        };
        Some((Place::parse("/"), view.into()))
    }

    fn label(&self) -> String {
        let icon = if self.session().is_some() {
            "▣"
        } else {
            match self.title.as_str() {
                "Specification" => "▤",
                "Sources" => "↗",
                "Runs" => "▶",
                "Activity" => "≋",
                _ => "◆",
            }
        };
        let place = Place::parse(&self.scope);
        let record = matches!(self.title.as_str(), "Specification" | "Sources" | "Runs" | "Activity") || self.session().is_some();
        let name = place.thing.as_ref().filter(|_| record).unwrap_or(&self.title);
        let draft = if self.draft() { " •" } else { "" };
        let name = cut(name, 18 - wide(draft));
        format!("{icon} {name}{draft}")
    }
}

impl Tabs {
    // The shell owns one event stream. Refresh visible pages in place while
    // leaving their drafts, pinned lines and saved revisions untouched.
    pub(in crate::app) fn heard(&mut self, event: &StreamEvent) {
        for tab in &mut self.entries {
            if self.selected[tab.group] != Some(tab.id) || tab.draft() {
                continue;
            }
            if let Some(page) = tab.page.as_mut()
                && page.shown.is_some()
            {
                page.take(Msg::Stream(event.clone()));
            }
        }
    }

    pub(in crate::app) fn busy(&self) -> bool {
        self.entries.iter().any(|entry| entry.page.as_ref().is_some_and(|app| app.busy()))
    }

    fn current(&self, group: usize) -> Option<&Entry> {
        self.entries.iter().find(|e| Some(e.id) == self.selected[group])
    }

    fn active(&self) -> Option<&Entry> {
        self.current(self.group)
    }

    fn insert(&mut self, key: String, title: String, scope: String, start: &'static str, page: Option<Box<App>>) -> usize {
        self.serial += 1;
        let id = self.serial;
        self.entries.push(Entry {
            id,
            group: self.group,
            key,
            title,
            scope,
            start,
            page,
        });
        id
    }

    fn activate(&mut self, id: usize) {
        if let Some(entry) = self.entries.iter().find(|entry| entry.id == id) {
            let reset = self.group != entry.group || self.selected[self.group] != Some(id);
            if matches!(entry.title.as_str(), "Specification" | "Sources" | "Activity" | "Runs") {
                self.last_record_view.insert(entry.scope.clone(), id);
            }
            self.group = entry.group;
            self.selected[self.group] = Some(id);
            self.discard = None;
            if reset && let Some(tab) = self.entries.iter_mut().find(|e| e.id == id) {
                let draft = tab.draft();
                if let Some(app) = tab.page.as_mut() {
                    app.desk.confirmation = None;
                    if !draft && !app.busy() && app.shown.as_ref().is_some_and(|s| s.read_at.elapsed() >= Duration::from_secs(2)) {
                        app.read_soon();
                    }
                }
            }
        }
    }

    pub(in crate::app) fn session(&mut self, id: &str, title: String, scope: String) {
        let key = format!("session:{id}");
        let id = self
            .entries
            .iter()
            .find(|e| e.key == key)
            .map(|e| e.id)
            .unwrap_or_else(|| self.insert(key, title, scope, "", None));
        self.activate(id);
        self.focused = false;
    }

    pub(in crate::app) fn clear_selection(&mut self) {
        self.selected[self.group] = None;
        self.focused = false;
    }

    pub(in crate::app) fn has_active(&self) -> bool {
        self.active().is_some()
    }

    pub(in crate::app) fn showing_session(&self) -> bool {
        self.active().is_none_or(|tab| tab.session().is_some())
    }

    pub(in crate::app) fn session_under(&self, mouse: MouseEvent) -> Option<&str> {
        let point = (mouse.column, mouse.row).into();
        let group = self.rects.iter().position(|r| r.contains(point) && mouse.row >= r.y + 2)?;
        self.current(group)?.session()
    }

    fn compact(&mut self, group: usize) {
        if self.entries.iter().any(|e| e.group == group) {
            if self.current(group).is_none() {
                self.selected[group] = self.entries.iter().rev().find(|e| e.group == group).map(|e| e.id);
            }
        } else {
            self.selected[group] = None;
            if self.split.take().is_some() {
                self.selected[0] = self.selected[1 - group];
                self.selected[1] = None;
                for e in &mut self.entries {
                    e.group = 0;
                }
                self.group = 0;
            }
        }
    }

    pub(super) fn reset_layout(&mut self) {
        self.rects = [Rect::default(); 2];
    }

    fn layout(&mut self, area: Rect) {
        self.rects = [Rect::default(); 2];
        match self.split {
            Some(false) if area.width >= 2 * FLOOR_W + 1 && area.height >= FLOOR_H + 2 => {
                let w = (area.width - 1) / 2;
                self.rects = [
                    Rect::new(area.x, area.y, w, area.height),
                    Rect::new(area.x + w + 1, area.y, area.width - w - 1, area.height),
                ];
            }
            Some(true) if area.height >= 2 * (FLOOR_H + 2) + 1 => {
                let h = (area.height - 1) / 2;
                self.rects = [
                    Rect::new(area.x, area.y, area.width, h),
                    Rect::new(area.x, area.y + h + 1, area.width, area.height - h - 1),
                ];
            }
            _ => self.rects[self.group] = area,
        }
    }
}

impl App {
    pub(super) fn open_page(&mut self, title: &str, href: String, sub: &'static str, scope: String) {
        self.sessions.release_focus();
        self.desk.zoom = false;
        self.desk.follow = false;
        self.desk.focus = None;
        self.desk.fallback = false;
        let shared = matches!(title, "Variations" | "Velocity" | "Pace");
        let canonical = if title == "Specification" {
            with_query(&href, &[("f", None)])
        } else {
            href.clone()
        };
        let key = if shared {
            format!("{title}:{}", Place::parse(&href).path())
        } else {
            format!("{title}:{canonical}:{sub}")
        };
        let id = if let Some(tab) = self.desk.tabs.entries.iter_mut().find(|e| e.key == key) {
            if shared && (!tab.draft() || tab.page.as_ref().is_some_and(|app| app.stack.top().sub.is_empty())) {
                tab.scope = scope;
                if let Some(page) = &mut tab.page
                    && !page.busy()
                    && page.field.is_none()
                {
                    if page.address() != href && title == "Variations" {
                        page.go(&href);
                    } else {
                        page.again();
                    }
                }
            }
            tab.id
        } else {
            let mut page = Box::new(App::new(self.client.clone(), self.roles));
            page.way = self.way.clone();
            page.desk.embedded = true;
            if !sub.is_empty() {
                page.desk.section = Some((href.clone(), sub));
            }
            page.go(&href);
            self.desk.tabs.insert(key, title.into(), scope, sub, Some(page))
        };
        self.desk.tabs.activate(id);
        self.desk.tabs.focused = true;
        self.dirty = true;
    }

    pub(in crate::app) fn pump_views(&mut self) -> bool {
        if !self.desk.enabled {
            return false;
        }
        let mut changed = false;
        let mut link = None;
        let mut signed_out = false;
        let mut refresh = false;
        for entry in &mut self.desk.tabs.entries {
            let Some(app) = &mut entry.page else { continue };
            let pending = !app.change_keys.is_empty();
            if app.again_at.is_some_and(|t| Instant::now() >= t) {
                app.again();
            }
            changed |= app.pump();
            refresh |= pending && app.change_keys.is_empty();
            signed_out |= app.at_sign_in();
            self.out.extend(app.take_out());
            if let Some(href) = app.desk.follow_link.take() {
                link = Some((entry.scope.clone(), href));
            }
        }
        if signed_out {
            self.show_sign_in(None);
            return true;
        }
        if let Some((scope, href)) = link {
            self.view_link(&scope, &href);
            changed = true;
        }
        if refresh {
            self.again();
            if self.place.name != RouteName::Products {
                self.spawn(|client| Msg::WorkspaceGlance(client.read("place", &[])));
            }
        }
        self.dirty |= changed;
        changed
    }

    fn view_link(&mut self, scope: &str, href: &str) {
        let target = Place::parse(href);
        let source = Place::parse(scope);
        let href = if target.product.is_some() && target.product == source.product && target.line.is_none() {
            with_query(href, &[("v", source.line.map(|v| v.to_string()))])
        } else {
            href.into()
        };
        if let Some(line) = target.q("compare").and_then(|v| v.parse().ok()) {
            self.switch_copy(scope, line, true);
        } else if let Some(line) = target.q("switch").and_then(|v| v.parse().ok()) {
            self.switch_copy(scope, line, false);
        } else if !self.workspace_link(&href) {
            self.go(&href);
            self.desk.follow = false;
            if target.product.is_some() {
                self.open_page("Specification", href.clone(), "doc", href);
            } else {
                self.desk.tabs.focused = false;
            }
        }
    }

    fn switch_copy(&mut self, scope: &str, line: u64, compare: bool) {
        let href = with_query(scope, &[("v", Some(line.to_string()))]);
        let last = self.desk.tabs.last_record_view.get(&href).copied();
        if compare {
            self.open_page("Specification", scope.into(), "doc", scope.into());
            let first = self.desk.tabs.group;
            self.desk.tabs.split = Some(false);
            self.desk.tabs.group = 1 - first;
            self.open_page("Specification", href.clone(), "doc", href.clone());
            let tabs = &mut self.desk.tabs;
            if tabs.group == first {
                let id = tabs.selected[first];
                if let Some(e) = tabs.entries.iter_mut().find(|e| Some(e.id) == id) {
                    e.group = 1 - first;
                }
                tabs.selected[1 - first] = id;
                tabs.selected[first] = tabs
                    .entries
                    .iter()
                    .find(|e| e.scope == scope && e.title == "Specification")
                    .map(|e| e.id);
                tabs.group = 1 - first;
            }
        } else if let Some(id) = last {
            self.desk.tabs.activate(id);
            self.desk.tabs.focused = true;
        } else {
            self.desk.tabs.clear_selection();
        }
        self.desk.switching = Place::parse(&href).thing;
        self.visit(&href);
        self.desk.follow = !compare && last.is_none();
    }

    pub(super) fn launch_view(&mut self, id: usize) {
        let Some((place, view)) = self
            .desk
            .tabs
            .entries
            .iter()
            .find(|entry| entry.id == id)
            .and_then(Entry::view_context)
        else {
            return;
        };
        self.desk.tabs.activate(id);
        self.enter_at(None, true, place, Some(view));
    }

    pub(super) fn tab_commands(&self, list: &mut Vec<(String, Command)>) {
        let tabs = &self.desk.tabs;
        if let Some(tab) = tabs.active() {
            if let Some((_, view)) = tab.view_context() {
                list.push((format!("Start agent session for this view · {view}"), Command::LaunchView(tab.id)));
            }
            list.extend([
                ("Close tab".into(), Command::Close(tab.id)),
                ("Split right".into(), Command::Split(false)),
                ("Split below".into(), Command::Split(true)),
                ("Move tab left".into(), Command::Reorder(false)),
                ("Move tab right".into(), Command::Reorder(true)),
            ]);
        }
        if tabs.split.is_some() {
            list.extend([
                ("Focus other group".into(), Command::Other),
                ("Move tab to other group".into(), Command::Move),
            ]);
        }
        for entry in &tabs.entries {
            let target = self.desk.scope_name(&Place::parse(&entry.scope), tabs.split.is_some());
            list.push((format!("Focus {} · {target}", entry.title), Command::Tab(entry.id)));
        }
    }

    pub(super) fn select_tab(&mut self, id: usize, follow: bool) {
        self.desk.focus = None;
        self.sessions.release_focus();
        self.desk.tabs.activate(id);
        let Some(tab) = self.desk.tabs.active() else { return };
        if let Some(id) = tab.session() {
            return self.watch_live(id.into());
        }
        let scope = tab.scope.clone();
        self.desk.tabs.focused = true;
        self.desk.zoom = false;
        if follow && self.pinned(self.place.path()) != scope {
            self.visit(&scope);
            self.desk.follow = false;
        }
    }

    pub(super) fn cycle_tab(&mut self, next: bool) {
        let tabs = &self.desk.tabs;
        let ids: Vec<_> = tabs.entries.iter().filter(|e| e.group == tabs.group).map(|e| e.id).collect();
        let count = ids.len();
        if count == 0 {
            return;
        }
        let at = ids.iter().position(|id| Some(*id) == tabs.selected[tabs.group]);
        let pos = if next {
            at.map_or(0, |i| (i + 1) % count)
        } else {
            (at.unwrap_or(0) + count - 1) % count
        };
        self.select_tab(ids[pos], true);
    }

    pub(in crate::app) fn detach_tab(&mut self, id: String) {
        if let Some(entry) = self.desk.tabs.entries.iter().find(|e| e.session() == Some(&id)) {
            self.close_view(entry.id);
        } else {
            self.sessions.close_tab(id);
        }
    }

    pub(super) fn close_view(&mut self, id: usize) {
        let tabs = &mut self.desk.tabs;
        let Some(i) = tabs.entries.iter().position(|e| e.id == id) else {
            return;
        };
        if tabs.entries[i].draft() && tabs.discard != Some(id) {
            tabs.discard = Some(id);
            self.said = Some("Unsaved changes. Close again to discard.".into());
            return;
        }
        let entry = tabs.entries.remove(i);
        tabs.last_record_view.retain(|_, v| *v != id);
        let selected = tabs.selected[entry.group] == Some(id);
        if let Some(id) = entry.session() {
            self.sessions.close_tab(id.to_string());
        }
        tabs.compact(entry.group);
        if selected && let Some(id) = tabs.active().map(|tab| tab.id) {
            self.select_tab(id, true);
        } else if tabs.entries.is_empty() {
            self.sessions.release_focus();
            self.desk.tabs.focused = false;
            self.desk.fallback = true;
            self.restore_matching_terminal();
        }
    }

    pub(super) fn split_view(&mut self, below: bool) {
        let tabs = &mut self.desk.tabs;
        let new = tabs.split.replace(below).is_none();
        if new && tabs.entries.len() > 1 {
            self.move_tab();
        } else if new {
            tabs.group = 1;
            tabs.focused = false;
        }
    }

    pub(super) fn other_group(&mut self) {
        let tabs = &mut self.desk.tabs;
        if tabs.split.is_none() {
            return;
        }
        tabs.group = 1 - tabs.group;
        if let Some(id) = tabs.active().map(|tab| tab.id) {
            self.select_tab(id, true);
        } else {
            // An empty split must never forward input to the previous terminal.
            tabs.focused = false;
            self.desk.focus = None;
            self.sessions.release_focus();
        }
    }

    pub(super) fn move_tab(&mut self) {
        let tabs = &mut self.desk.tabs;
        let group = tabs.group;
        let Some(id) = tabs.selected[group] else { return };
        if let Some(e) = tabs.entries.iter_mut().find(|e| e.id == id) {
            e.group = 1 - group;
            tabs.selected[group] = None;
            tabs.selected[1 - group] = Some(id);
            tabs.group = 1 - group;
            tabs.compact(group);
            self.select_tab(id, true);
        }
    }

    pub(super) fn reorder_tab(&mut self, right: bool) {
        let tabs = &mut self.desk.tabs;
        let Some(i) = tabs.entries.iter().position(|e| Some(e.id) == tabs.selected[tabs.group]) else {
            return;
        };
        let same = |j: &usize| tabs.entries[*j].group == tabs.group;
        let target = if right {
            (i + 1..tabs.entries.len()).find(same)
        } else {
            (0..i).rev().find(same)
        };
        if let Some(j) = target {
            tabs.entries.swap(i, j);
        }
        tabs.focused = tabs.active().is_some_and(|e| e.page.is_some());
    }

    pub(super) fn view_event(&mut self, event: &Event) -> bool {
        if matches!(event, Event::Resize(..)) {
            return false;
        }
        if let Event::Key(key) = event
            && key.kind != KeyEventKind::Release
        {
            if matches!(key.code, KeyCode::F(2..=5) | KeyCode::F(7..=10))
                || (key.modifiers.contains(KeyModifiers::CONTROL)
                    && (key.code == KeyCode::Char('k') || (self.desk.tabs.focused && key.code == KeyCode::Char('p'))))
            {
                return !self.locked() && self.workspace_key(*key);
            }
            if self.desk.tabs.focused && crate::app::sessions::is_leave(*key) {
                self.desk.tabs.focused = false;
                self.desk.hide_rail = false;
                return true;
            }
        }
        let mut group = self.desk.tabs.group;
        if let Event::Mouse(mouse) = event {
            let point = (mouse.column, mouse.row).into();
            if mouse.kind == MouseEventKind::Down(MouseButton::Right) {
                return false;
            }
            let Some(i) = self.desk.tabs.rects.iter().position(|r| r.contains(point)) else {
                return false;
            };
            if let Some((_, command)) = self.desk.hits.iter().find(|(rect, _)| rect.contains(point)) {
                // The empty pane owns its Start button, even when another pane has focus.
                if i != group && matches!(command, Command::New) && mouse.kind == MouseEventKind::Down(MouseButton::Left) {
                    self.other_group();
                }
                return false;
            }
            if i != group && matches!(mouse.kind, MouseEventKind::Down(MouseButton::Left)) {
                self.other_group();
                return true;
            }
            group = i;
            if self.desk.tabs.current(i).is_none_or(|entry| entry.page.is_none()) {
                return false;
            }
            if matches!(mouse.kind, MouseEventKind::Down(MouseButton::Left)) {
                self.desk.focus = None;
                self.desk.tabs.focused = true;
                self.sessions.release_focus();
            }
        } else if !self.desk.tabs.focused || self.sessions.focused {
            return false;
        }
        let Some(tab) = self
            .desk
            .tabs
            .entries
            .iter_mut()
            .find(|e| Some(e.id) == self.desk.tabs.selected[group])
        else {
            return false;
        };
        let Some(app) = &mut tab.page else { return false };
        match event {
            Event::Key(k) if k.kind != KeyEventKind::Release && !app.typing && app.field.is_none() => {
                if k.code == KeyCode::Esc && (app.stack.top().sub == tab.start || app.stack.depth() <= 1) {
                    self.desk.tabs.focused = false;
                    self.desk.hide_rail = false;
                    return true;
                }
                if matches!(k.code, KeyCode::Char('[' | ']') | KeyCode::BackTab) {
                    self.cycle_tab(k.code == KeyCode::Char(']'));
                    return true;
                }
                if k.code == KeyCode::Char('q') {
                    self.leave();
                    return true;
                }
                app.event(event.clone(), false);
            }
            Event::Mouse(mouse) => app.mouse(*mouse),
            _ => app.event(event.clone(), false),
        }
        true
    }
}

// Use the natural width of each label. Keep the active tab in view, then
// use the remaining cells for neighbouring tabs and their close targets.
impl Desk {
    fn tab_strip(&mut self, buf: &mut Buffer, rect: Rect, group: usize, roles: Roles, focused: bool) -> bool {
        let current = self.tabs.selected[group];
        let labels: Vec<_> = self.tabs.entries.iter().filter(|e| e.group == group).map(|e| (e.id, e.label())).collect();
        if labels.is_empty() {
            return false;
        }
        let mut x = rect.x;
        let wanted = |label: &str| wide(label) + 4;
        let mut start = 0;
        let mut used = 0;
        for (id, label) in &labels {
            let width = wanted(label);
            while used > rect.width - width {
                used -= wanted(&labels[start].1);
                start += 1;
            }
            used += width;
            if current.is_none() || current == Some(*id) {
                break;
            }
        }
        for (id, label) in labels.into_iter().skip(start) {
            let width = wanted(&label);
            if width > rect.right() - x {
                break;
            }
            let style = if current == Some(id) {
                if focused { roles.focus() } else { roles.bar().patch(roles.heading()) }
            } else {
                roles.quiet()
            };
            let body = Rect::new(x, rect.y, width - 3, 1);
            buf.set_style(Rect::new(x, rect.y, width, 1), style);
            self.button(buf, body, &format!(" {label}"), style, Command::Tab(id));
            self.button(buf, Rect::new(body.right(), rect.y, 3, 1), " × ", style, Command::Close(id));
            x += width;
        }
        true
    }
}

impl App {
    pub(in crate::app) fn draw_groups(&mut self, buf: &mut Buffer, notice: Option<&str>) -> Option<(u16, u16)> {
        let area = self.desk.workspace;
        self.desk.tabs.layout(area);
        let mut cursor = None;
        let rects = self.desk.tabs.rects;
        let other = rects
            .iter()
            .enumerate()
            .filter(|(_, rect)| !rect.is_empty())
            .filter_map(|(i, _)| self.desk.tabs.current(i)?.session())
            .find(|id| self.sessions.active().is_none_or(|(selected, _)| selected != *id));
        self.sessions.keep_secondary(other);
        let pane_focus = (self.sessions.focused || self.desk.tabs.focused)
            && self.desk.palette.is_none() && self.desk.focus.is_none();
        let comparing = self.desk.tabs.current(0).zip(self.desk.tabs.current(1)).is_some_and(|(a, b)| {
            let (a, b) = (Place::parse(&a.scope), Place::parse(&b.scope));
            a.product.is_some() && a.product == b.product && a.line != b.line
        });
        if !rects[0].is_empty() && !rects[1].is_empty() {
            let divider = if pane_focus { self.roles.heading() } else { self.roles.quiet() };
            if rects[0].x == rects[1].x {
                if !self.desk.body.is_empty() {
                    put(buf, area.x - 1, rects[0].bottom(), "├", 1, self.roles.quiet());
                }
                put(
                    buf,
                    area.x,
                    rects[0].bottom(),
                    &"─".repeat(area.width as usize),
                    area.width,
                    divider,
                );
            } else {
                for y in area.y..area.bottom() {
                    put(buf, rects[0].right(), y, "│", 1, divider);
                }
            }
        }
        for (group, rect) in rects.into_iter().enumerate() {
            if rect.is_empty() {
                continue;
            }
            let active = group == self.desk.tabs.group;
            let mut y = rect.y;
            let mut x = rect.x;
            let roles = self.roles;
            let focused = active && pane_focus;
            let desk = &mut self.desk;
            buf.set_style(Rect::new(x, y, rect.width, 1), roles.panel());
            if group == 0 || rects[0].is_empty() {
                if !desk.body.is_empty() || desk.hide_rail {
                    let label = if desk.hide_rail { " › " } else { " ‹ " };
                    desk.button(buf, Rect::new(x, y, 3, 1), label, roles.quiet(), Command::ToggleRail);
                    x += 3;
                }
                if desk.body.is_empty() {
                    desk.button(buf, Rect::new(x, y, 4, 1), " ^K ", roles.heading(), Command::Palette);
                    x += 4;
                }
            }
            if desk.tabs.split.is_some() && rects[1 - group].is_empty() {
                let name = format!(" {}/2 ", group + 1);
                desk.button(buf, Rect::new(x, y, 5, 1), &name, roles.heading(), Command::Other);
                x += 5;
            }
            let current = desk.tabs.selected[group];
            if desk.tab_strip(buf, Rect::new(x, y, rect.right() - x, 1), group, roles, focused) {
                y += 1;
                x = rect.x;
            }
            let tab = desk.tabs.current(group);
            let session = tab.and_then(|e| e.session().map(str::to_string));
            let mut heading = tab.map(|entry| {
                let place = Place::parse(&entry.scope);
                let target = desk.scope_name(&place, comparing);
                let name = entry
                    .page
                    .as_ref()
                    .and_then(|app| app.shown.as_ref())
                    .and_then(|shown| shown.data.at("page").at("thing").text("name"));
                let record =
                    if place.thing.is_some() && matches!(entry.title.as_str(), "Specification" | "Sources" | "Activity" | "Runs") {
                        name.map(|n| format!(" {n}")).unwrap_or_default()
                    } else {
                        String::new()
                    };
                // Keep the view name in a narrow split. The record ID already
                // identifies the item when its longer name cannot fit.
                let full = format!("{target}{record} › {}", entry.title);
                if !record.is_empty() && wide(&full) >= rect.width {
                    format!("{target} › {}", entry.title)
                } else {
                    full
                }
            });
            if desk.tabs.discard.is_some() && desk.tabs.discard == current {
                heading = Some("Unsaved changes. Close again to discard.".into());
            }
            if active && self.sessions.opening.is_some() {
                put(buf, x, y, " Opening…", rect.right() - x, roles.quiet());
                continue;
            }
            let document = tab.is_some_and(|e| e.page.is_some());
            if active
                && !document
                && let Some(notice) = notice
            {
                heading = Some(notice.into());
            }
            let view = tab.filter(|entry| entry.view_context().is_some()).map(|e| e.id);
            let mut room = rect.right() - x;
            if let Some(id) = view {
                let action = if room >= 64 {
                    " + Start agent session for this view "
                } else {
                    " + Agent "
                };
                room -= wide(action);
                desk.button(
                    buf,
                    Rect::new(x + room, y, wide(action), 1),
                    action,
                    roles.heading(),
                    Command::LaunchView(id),
                );
            }
            if let Some(heading) = heading {
                let style = if focused { roles.heading() } else { roles.quiet() };
                put(buf, x, y, &format!(" {heading}"), room, style);
                y += 1;
            }
            if document {
                let Some(app) = desk
                    .tabs
                    .entries
                    .iter_mut()
                    .find(|e| Some(e.id) == current)
                    .and_then(|e| e.page.as_mut())
                else {
                    continue;
                };
                app.roles = roles;
                app.desk.hits.clear();
                app.live = self.live;
                app.desk.tabs.focused = focused;
                let body = Rect::new(rect.x, y, rect.width, rect.bottom() - y);
                app.desk.body = body;
                let field_width = rect.width.saturating_sub(FIELD_MARK);
                let native = app.draw_menus(body, buf, rect.width, field_width);
                app.dirty = false;
                app.after_draw();
                self.dirty |= app.dirty;
                if focused {
                    cursor = native;
                }
            } else if session.is_some() || (active && desk.tabs.entries.is_empty() && self.sessions.active().is_some()) {
                if y == rect.y {
                    y += 1;
                }
                let content = Rect::new(rect.x, y, rect.width.min(500), (rect.bottom() - y).min(200));
                if active {
                    desk.terminal = content;
                }
                cursor = self.paint_terminal(session.as_deref(), content, buf, active).or(cursor);
            } else {
                let name = self.target_name();
                let center = y + (rect.bottom() - y) / 2;
                let text = cut(&name, rect.width);
                let x = rect.x + (rect.width - wide(&text)) / 2;
                put(buf, x, center - 1, &text, rect.right() - x, roles.heading());
                let label = " + Start agent session ";
                let x = rect.x + (rect.width - wide(label)) / 2;
                self.desk
                    .button(buf, Rect::new(x, center, wide(label), 1), label, roles.bar().patch(roles.heading()), Command::New);
                if active {
                    let text = "Ctrl+] Provost Agent · / Sessions";
                    let x = rect.x + rect.width.saturating_sub(wide(text)) / 2;
                    put(buf, x, center + 1, text, rect.right() - x, roles.quiet());
                }
            }
        }
        cursor
    }
}
