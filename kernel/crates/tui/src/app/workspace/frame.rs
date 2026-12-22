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
        desk.open_sessions = Rect::default();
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
        let mut terminal = area;
        if solo || desk.hide_rail {
            desk.focus = None;
            desk.body = Rect::default();
        } else {
            let default = (area.width / 3).clamp(FLOOR_W, 52);
            // Keep at least 34 terminal columns and the divider when resizing.
            let max = (area.width - 35).min(WIDEST);
            let w = default.saturating_add_signed(desk.resize).clamp(FLOOR_W, max);
            desk.resize = w as i16 - default as i16;
            terminal.x += w + 1;
            terminal.width -= w + 1;
            for y in area.y..area.bottom() {
                put(buf, area.x + w, y, "│", 1, self.roles.quiet());
            }
            // Split the rows between the logo and theme equally. In short
            // windows the menu still needs ten lines to keep every item reachable.
            let room = area.height - 2;
            let nav = if desk.products_collapsed { 1 } else if desk.sessions_collapsed { room - 1 } else { (room / 2).max(FLOOR_H) };
            let sessions = if desk.sessions_collapsed { 1 } else { room - nav };
            desk.body = Rect::new(area.x, area.y + 1, w, nav);
            desk.open_sessions = Rect::new(area.x, desk.body.bottom(), w, sessions);
            let theme = format!(" F4 {}", self.roles.theme.name());
            desk.button(buf, Rect::new(area.x, area.bottom() - 1, w, 1), &theme, self.roles.quiet(), Command::Themes);
        }
        desk.terminal = Rect::new(terminal.x, terminal.y + 1, terminal.width.min(500), (terminal.height - 1).min(200));
    }

    pub(in crate::app) fn context_header(&mut self, area: Rect, buf: &mut Buffer) {
        let roles = self.roles;
        let desk = &mut self.desk;
        let split = !desk.open_sessions.is_empty();
        let y = if split { area.y - 1 } else { area.y };
        let bar = Rect::new(area.x, area.y, area.width, 1);
        Clear.render(bar, buf);
        buf.set_style(bar, roles.plain_style());
        let mut right = area.right();
        let size = if desk.zoom { " ↙ F5 " } else { " ↗ F5 " };
        for (name, cmd) in [(size, Command::Zoom), (" Ctrl+K ", Command::Palette)] {
            let w = wide(name);
            right -= w;
            desk.button(buf, Rect::new(right, y, w, 1), name, roles.heading(), cmd);
        }
        let logo = " ◆ PROVOST ";
        let width = if split { right - area.x } else { wide(logo) };
        desk.button(buf, Rect::new(area.x, y, width, 1), logo, roles.heading(), Command::Visit("/".into()));
        let mut x = area.x;
        if split {
            right = area.right() - 3;
            let icon = if desk.products_collapsed { " ▸ " } else { " ▾ " };
            desk.button(buf, Rect::new(right, area.y, 3, 1), icon, roles.heading(), Command::ToggleProducts);
            if desk.products_collapsed {
                desk.button(buf, Rect::new(x, area.y, right - x, 1), " Products", roles.heading(), Command::ToggleProducts);
                return;
            }
        } else {
            x += width;
        }
        if self.stack.depth() > 1 {
            desk.button(buf, Rect::new(x, area.y, 3, 1), " ‹ ", roles.heading(), Command::Back);
            x += 3;
        }
        let title = &self.stack.top().name;
        put(buf, x, area.y, &cut(title, right - x), right - x, roles.heading());
    }

    pub(in crate::app) fn workspace_sessions(&mut self, buf: &mut Buffer, notice: Option<&str>) {
        let mut tabs = self.sessions.open_sessions();
        if !self.desk.open_sessions.is_empty() {
            self.session_list(buf, &tabs);
        }
        let product = self.session_place().product;
        tabs.retain(|tab| tab.product == product);
        self.session_bar(buf, &tabs, notice);
    }

    fn session_list(&mut self, buf: &mut Buffer, tabs: &[LiveTab]) {
        let roles = self.roles;
        let live = self.live_choices();
        let ready = live.iter().filter(|row| row.2).count();
        let desk = &mut self.desk;
        let Rect { x, y, width: w, .. } = desk.open_sessions;
        let bottom = desk.open_sessions.bottom();
        let accent = roles.heading();
        let quiet = roles.quiet();
        let selected = accent.add_modifier(Modifier::REVERSED);
        desk.rail.extend(tabs.iter().map(|tab| Command::Watch(tab.id.clone())));
        desk.focus = desk.focus.filter(|&i| i < desk.rail.len());
        let icon = if desk.sessions_collapsed { " ▸ " } else { " ▾ " };
        // F3 can reconnect detached agents. Show the number still visible
        // separately whenever it differs from the live count.
        let (heading, summary) = if tabs.len() < live.len() {
            (format!(" OPEN SESSIONS {}", tabs.len()), format!(" F3 {} live total", live.len()))
        } else {
            (" OPEN SESSIONS".to_owned(), format!(" F3 {} live · {ready} ready", live.len()))
        };
        let left = (w - 3).saturating_sub(wide(&summary)).max(wide(&heading).min(w - 3));
        desk.button(buf, Rect::new(x, y, left, 1), &heading, quiet, Command::Live);
        desk.button(buf, Rect::new(x + left, y, w - 3 - left, 1), &summary, if ready > 0 { roles.needs() } else { quiet }, Command::Live);
        desk.button(buf, Rect::new(x + w - 3, y, 3, 1), icon, roles.heading(), Command::ToggleSessions);
        if desk.sessions_collapsed {
            return;
        }
        let mut row = y + 1;
        let room = usize::from(bottom - row);
        let status = room / 2 >= tabs.len();
        let room = if status { room / 2 } else { room };
        let start = desk
            .focus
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
            let product = tab.product.as_deref().map_or("Provost", |id| {
                desk.products.iter().find(|p| p.id == id).map_or(id, |p| p.name.as_str())
            });
            if status {
                put(buf, x + 3, row, &cut(&tab.title, w - 6), w - 6, style);
                let detail = format!("{product} · {}", tab.state);
                put(buf, x + 3, row + 1, &cut(&detail, w - 4), w - 4, if tab.ready { roles.needs() } else { quiet });
            } else {
                let tag = format!(" · {}", cut(product, (w - 9) / 2));
                let title = w - 6 - wide(&tag);
                put(buf, x + 3, row, &cut(&tab.title, title), title, style);
                put(buf, x + 3 + title, row, &tag, wide(&tag), quiet);
            }
            if desk.focus == Some(i) {
                buf.set_style(rect, selected);
            }
            desk.button(buf, Rect::new(x + w - 3, row, 3, 1), " × ", quiet, Command::CloseTab(tab.id.clone()));
            desk.hits.push((rect, desk.rail[i].clone()));
            row += rect.height;
        }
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
        if !self.sessions.full && (!desk.body.is_empty() || desk.hide_rail) {
            let label = if desk.hide_rail { " › " } else { " ‹ " };
            desk.button(buf, Rect::new(x, y, 3, 1), label, quiet, Command::ToggleRail);
            x += 3;
        }
        if desk.body.is_empty() {
            desk.button(buf, Rect::new(x, y, 4, 1), " ^K ", quiet, Command::Palette);
            x += 4;
        }
        if self.sessions.focused && desk.body.is_empty() {
            right -= 8;
            desk.button(buf, Rect::new(right, y, 8, 1), " Ctrl+] ", accent, Command::Context);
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
            // visible in the terminal without adding it to the Product's list.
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
