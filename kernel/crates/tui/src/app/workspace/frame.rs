//! Each pane owns its exact screen rectangle, including its mouse targets.
//! The agent's PTY starts directly below the single row of tabs.
use super::*;
use crate::app::sessions::LiveTab;
use ratatui::style::Style;

impl Desk {
    fn button(&mut self, buf: &mut Buffer, rect: Rect, text: &str, style: Style, cmd: Command) {
        put(buf, rect.x, rect.y, text, rect.width, style);
        self.hits.push((rect, cmd));
    }
}

impl App {
    pub(in crate::app) fn workspace_frame(&mut self, area: Rect, buf: &mut Buffer, wide: bool) {
        let locked = self.locked();
        if self.desk.themes && !locked {
            self.roles.theme = match self.commands().get(self.desk.pick) {
                Some((_, Command::Apply(theme))) => *theme,
                _ => self.desk.saved.unwrap_or(Theme::Walnut),
            };
        } else if let Some(theme) = self.desk.saved {
            self.roles.theme = theme;
        }
        buf.set_style(area, self.roles.plain_style());
        let desk = &mut self.desk;
        desk.hits.clear();
        desk.rail.clear();
        desk.body = area;
        desk.left = Rect::default();
        desk.terminal = Rect::default();
        if locked {
            desk.focus = None;
            desk.palette = None;
            desk.themes = false;
            desk.parent = None;
            return;
        }
        if desk.zoom || (!wide && !self.sessions.focused) {
            desk.focus = None;
            return;
        }
        let solo = self.sessions.full || !wide;
        let mut middle = area;
        if !solo && area.width >= 100 && !desk.hide_left {
            let width = (area.width / 5).clamp(23, 34);
            desk.left = Rect::new(area.x, area.y, width, area.height);
            middle.x += width + 1;
            middle.width -= width + 1;
        } else {
            desk.focus = None;
        }
        if solo || desk.hide_right {
            desk.body = Rect::default();
        } else {
            let default = (area.width / 3).clamp(FLOOR_W, 52);
            // At least 76 columns remain here even with the left rail.
            // Keep 34 terminal columns and one separator when resizing.
            let max = middle.width.saturating_sub(35).clamp(FLOOR_W, WIDEST);
            let width = default.saturating_add_signed(desk.resize).clamp(FLOOR_W, max);
            desk.resize = width as i16 - default as i16;
            desk.body = Rect::new(area.right() - width, area.y, width, area.height);
            middle.width -= width + 1;
        }
        desk.terminal = Rect::new(middle.x, middle.y + 1, middle.width.min(500), (middle.height - 1).min(200));
        for y in area.y..area.bottom() {
            if !desk.left.is_empty() {
                put(buf, desk.left.right(), y, "│", 1, self.roles.quiet());
            }
            if !desk.body.is_empty() {
                put(buf, desk.body.x - 1, y, "│", 1, self.roles.quiet());
            }
        }
    }

    pub(super) fn context_header(&mut self, area: Rect, buf: &mut Buffer) {
        let roles = self.roles;
        let home = self.home();
        let desk = &mut self.desk;
        let bar = Rect::new(area.x, area.y, area.width, 1);
        Clear.render(bar, buf);
        buf.set_style(bar, roles.plain_style());
        let mut x = area.x;
        if self.stack.depth() > 1 {
            desk.button(buf, Rect::new(x, area.y, 3, 1), " ‹ ", roles.heading(), Command::Back);
            x += 3;
        }
        let title = &self.stack.top().name;
        let mut right = area.right();
        let size = if desk.zoom { " ↙ F5 " } else { " ↗ F5 " };
        for (name, cmd) in [(size, Command::Zoom), (" ⌂ Home ", Command::Visit(home))] {
            let w = wide(name);
            right -= w;
            desk.button(buf, Rect::new(right, area.y, w, 1), name, roles.heading(), cmd);
        }
        if desk.terminal.is_empty() && area.width >= 60 {
            right -= 9;
            desk.button(buf, Rect::new(right, area.y, 9, 1), " Ctrl+K ", roles.quiet(), Command::Palette);
        }
        put(buf, x, area.y, &cut(title, right - x), right - x, roles.heading());
    }

    pub(in crate::app) fn workspace_rails(&mut self, buf: &mut Buffer, notice: Option<&str>) {
        let tabs = self.sessions.product_tabs(self.place.product.as_deref());
        if !self.desk.left.is_empty() {
            self.product_rail(buf, &tabs);
        }
        self.session_bar(buf, &tabs, notice);
    }

    fn product_rail(&mut self, buf: &mut Buffer, tabs: &[LiveTab]) {
        let roles = self.roles;
        let live = self.live_choices();
        let ready = live.iter().filter(|row| row.2).count();
        let desk = &mut self.desk;
        let Rect { x, y, width: w, .. } = desk.left;
        let bottom = desk.left.bottom();
        let accent = roles.heading();
        let quiet = roles.quiet();
        let selected = accent.add_modifier(Modifier::REVERSED);
        desk.button(buf, Rect::new(x, y, w - 8, 1), " ◆ PROVOST ›", accent, Command::Section("/".into(), "more"));
        desk.button(buf, Rect::new(x + w - 8, y, 8, 1), " Ctrl+K ", quiet, Command::Palette);
        put(buf, x + 1, y + 2, "PRODUCTS", w - 1, quiet);

        let count = desk.products.len();
        desk.rail.extend(desk.products.iter().map(|p| Command::Visit(p.href.clone())));
        desk.rail.push(Command::Section("/".into(), "new-product"));
        desk.rail.extend(tabs.iter().map(|tab| Command::Watch(tab.id.clone())));
        desk.focus = desk.focus.filter(|&i| i < desk.rail.len());
        let current = desk.products.iter().position(|p| self.place.product.as_ref() == Some(&p.id));
        let room = usize::from(desk.left.height - 9);
        let products = count.min((room.saturating_sub(tabs.len().clamp(1, room / 2))) / 2);
        let start = desk.focus.filter(|&i| i < count).or(current).unwrap_or_default().saturating_add(1).saturating_sub(products);
        let mut row = y + 3;
        for (i, product) in desk.products.iter().enumerate().skip(start).take(products) {
            let rect = Rect::new(x, row, w, 2);
            let style = if current == Some(i) { accent } else { roles.plain_style() };
            put(buf, x + 1, row, &cut(&product.name, w - 2), w - 2, style);
            put(buf, x + 1, row + 1, &product.metrics, w - 2, quiet);
            if desk.focus == Some(i) {
                buf.set_style(rect, selected);
            }
            desk.hits.push((rect, desk.rail[i].clone()));
            row += 2;
        }
        let style = if desk.focus == Some(count) { selected } else { quiet };
        desk.button(buf, Rect::new(x, row, w, 1), " + New Product", style, desk.rail[count].clone());
        row += 1;
        put(buf, x, row, &"─".repeat(w.into()), w, quiet);
        desk.button(buf, Rect::new(x, row + 1, w, 1), " OPEN SESSIONS", quiet, Command::Local);
        row += 2;
        let room = usize::from(bottom.saturating_sub(row + 2));
        let status = room / 2 >= tabs.len();
        let room = if status { room / 2 } else { room };
        let start = desk
            .focus
            .and_then(|i| i.checked_sub(count + 1))
            .or_else(|| tabs.iter().position(|t| t.current))
            .unwrap_or_default()
            .saturating_add(1)
            .saturating_sub(room);
        if tabs.is_empty() {
            put(buf, x + 1, row, "No open sessions", w - 2, quiet);
        }
        for (i, tab) in tabs.iter().enumerate().skip(start).take(room) {
            let rect = Rect::new(x, row, w - 3, if status { 2 } else { 1 });
            let marker = if tab.ready { " ● " } else { " ○ " };
            let style = if tab.current { accent } else { roles.plain_style() };
            put(buf, x, row, marker, 3, if tab.ready { roles.needs() } else { quiet });
            put(buf, x + 3, row, &cut(&tab.title, w - 6), w - 6, style);
            if status {
                put(buf, x + 3, row + 1, &tab.state, w - 4, if tab.ready { roles.needs() } else { quiet });
            }
            if desk.focus == Some(count + 1 + i) {
                buf.set_style(rect, selected);
            }
            desk.button(buf, Rect::new(x + w - 3, row, 3, 1), " × ", quiet, Command::CloseTab(tab.id.clone()));
            desk.hits.push((rect, desk.rail[count + 1 + i].clone()));
            row += rect.height;
        }
        let summary = format!(" F3 {} live · {ready} ready", live.len());
        desk.button(buf, Rect::new(x, bottom - 2, w, 1), &summary, if ready > 0 { roles.needs() } else { quiet }, Command::Live);
        desk.button(buf, Rect::new(x, bottom - 1, w, 1), &format!(" F4 {}", roles.theme.name()), quiet, Command::Themes);
    }

    fn session_bar(&mut self, buf: &mut Buffer, tabs: &[LiveTab], notice: Option<&str>) {
        let active = self.sessions.active();
        let roles = self.roles;
        let desk = &mut self.desk;
        let area = desk.terminal;
        let y = area.y - 1;
        let mut x = area.x;
        let mut right = area.right();
        let accent = roles.heading();
        let selected = accent.add_modifier(Modifier::REVERSED);
        let quiet = roles.quiet();
        if !desk.left.is_empty() || (desk.hide_left && !self.sessions.full && (area.width + desk.body.width >= 99)) {
            let label = if desk.hide_left { " › " } else { " ‹ " };
            desk.button(buf, Rect::new(x, y, 3, 1), label, quiet, Command::ToggleLeft);
            x += 3;
        }
        if desk.left.is_empty() {
            desk.button(buf, Rect::new(x, y, 4, 1), " ^K ", quiet, Command::Palette);
            x += 4;
        }
        if self.sessions.focused && desk.body.is_empty() {
            right -= 8;
            desk.button(buf, Rect::new(right, y, 8, 1), " Ctrl+] ", accent, Command::Context);
        }
        if !self.sessions.full && (!desk.body.is_empty() || desk.hide_right) {
            right -= 3;
            desk.button(buf, Rect::new(right, y, 3, 1), if desk.hide_right { " ‹ " } else { " › " }, quiet, Command::ToggleRight);
        }
        let link = if self.sessions.unlinked { " Link " } else { " Unlink " };
        right -= wide(link);
        desk.button(buf, Rect::new(right, y, wide(link), 1), link, quiet, Command::Link);
        let pinned = active.as_ref().filter(|_| self.sessions.unlinked && !tabs.iter().any(|t| t.current));
        if self.sessions.unlinked && active.is_some() {
            let jump = match pinned {
                Some((_, title)) if !tabs.is_empty() && right - x >= 42 => format!(" Jump {} ", cut(title, 12)),
                _ => " Jump ".into(),
            };
            right -= wide(&jump);
            desk.button(buf, Rect::new(right, y, wide(&jump), 1), &jump, accent, Command::Jump);
        }
        right -= 3;
        desk.button(buf, Rect::new(right, y, 3, 1), " + ", selected, Command::New);
        if self.sessions.opening.is_some() {
            put(buf, x, y, " Opening…", right - x, quiet);
            return;
        }
        if let Some(notice) = notice {
            put(buf, x, y, &cut(notice, right - x), right - x, roles.needs());
        } else if let Some((_, title)) = pinned.filter(|_| tabs.is_empty()) {
            // An unlinked session may belong to a different Product. Keep it
            // visible in the centre without adding it to the Product's list.
            desk.button(buf, Rect::new(x, y, right - x, 1), &format!(" {title}"), selected, Command::Agent);
        } else if tabs.is_empty() {
            desk.button(buf, Rect::new(x, y, right - x, 1), " Provost Agent", accent, Command::Sessions);
        } else {
            let room = right - x;
            let count = tabs.len().min(usize::from((room / 12).max(1)));
            let width = (room / count as u16).min(24);
            let start = tabs.iter().position(|t| t.current).unwrap_or_default().saturating_add(1).saturating_sub(count);
            for tab in tabs.iter().skip(start).take(count) {
                let style = if tab.current {
                    selected
                } else if tab.ready {
                    roles.needs()
                } else {
                    quiet
                };
                let cmd = if tab.current { Command::Agent } else { Command::Watch(tab.id.clone()) };
                let label = width - 3;
                desk.button(buf, Rect::new(x, y, label, 1), &format!(" {}", cut(&tab.title, label - 1)), style, cmd);
                desk.button(buf, Rect::new(x + label, y, 3, 1), " × ", style, Command::CloseTab(tab.id.clone()));
                x += width;
            }
        }
        if active.is_none() {
            let place = self.session_place();
            let name = place.thing.as_deref().or(place.product.as_deref()).unwrap_or("Products");
            let row = area.y + area.height / 2 - 1;
            let text = format!("{} · Ctrl+] Provost Agent", name);
            let x = area.x + area.width.saturating_sub(wide(&text)) / 2;
            self.desk.button(buf, Rect::new(x, row, area.right() - x, 1), &text, accent, Command::Agent);
            let label = "/ Sessions   ·   + New";
            let x = area.x + (area.width - wide(label)) / 2;
            self.desk.button(buf, Rect::new(x, row + 1, 10, 1), "/ Sessions", quiet, Command::Sessions);
            put(buf, x + 10, row + 1, "   ·   ", 7, quiet);
            self.desk.button(buf, Rect::new(x + 17, row + 1, 5, 1), "+ New", quiet, Command::New);
        }
    }
}
