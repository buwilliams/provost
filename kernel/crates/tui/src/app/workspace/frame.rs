//! Each pane owns its exact screen rectangle, including its mouse targets.
//! The native terminal keeps its own colours below the tab and breadcrumb rows.
use super::*;
use crate::app::sessions::LiveTab;
use ratatui::style::Style;

impl Desk {
    pub(super) fn button(&mut self, buf: &mut Buffer, rect: Rect, text: &str, style: Style, cmd: Command) {
        put(buf, rect.x, rect.y, text, rect.width, style);
        self.hits.push((rect, cmd));
    }
}

// A rule takes only unused cells. Never spend a row on a border, even in
// monochrome terminals where the section backgrounds are unavailable.
fn rule(buf: &mut Buffer, x: u16, right: u16, y: u16, roles: Roles) {
    let width = right.saturating_sub(x + 2);
    if width > 2 {
        put(buf, x + 1, y, &"─".repeat(width as usize), width, roles.quiet());
    }
}

impl App {
    pub(in crate::app) fn workspace_frame(&mut self, area: Rect, buf: &mut Buffer, is_wide: bool) {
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
        desk.workspace = Rect::default();
        desk.needs = Rect::default();
        desk.tabs.reset_layout();
        if locked {
            desk.focus = None;
            desk.palette = None;
            desk.themes = false;
            desk.parent = None;
            return;
        }
        if desk.zoom || (!is_wide && !self.sessions.focused && !desk.tabs.focused && !desk.hide_rail) {
            desk.focus = None;
            return;
        }
        let solo = self.sessions.full || !is_wide;
        let mut terminal = area;
        if solo || desk.hide_rail {
            desk.focus = None;
            desk.body = Rect::default();
        } else {
            let default = (area.width / 3).clamp(FLOOR_W, 44);
            // Keep enough space for a document and the divider.
            let max = (area.width - FLOOR_W - 1).min(WIDEST);
            let w = desk.rail_width.unwrap_or(default).clamp(FLOOR_W, max);
            terminal.x += w + 1;
            terminal.width -= w + 1;
            buf.set_style(Rect::new(area.x, area.y, w, area.height), self.roles.panel());
            for y in area.y..area.bottom() {
                put(buf, area.x + w, y, "│", 1, self.roles.quiet());
            }
            // Split the rows between the logo and theme equally. In short
            // windows the menu still needs ten lines to keep every item reachable.
            let room = area.height - 2;
            let min_nav = if desk.products_collapsed {
                1
            } else if !desk.sessions_collapsed {
                FLOOR_H.min(room - 3)
            } else {
                FLOOR_H
            };
            let pending = desk.pending().len() as u16;
            let needs = if desk.needs_collapsed {
                1
            } else {
                (pending + 1).min(room / 3).min(room - min_nav - 1)
            };
            let left = room - needs;
            let nav = if desk.products_collapsed {
                1
            } else if desk.sessions_collapsed {
                left - 1
            } else {
                (left / 2).max(min_nav)
            };
            let sessions = if desk.sessions_collapsed { 1 } else { left - nav };
            desk.body = Rect::new(area.x, area.y + 1, w, nav);
            desk.needs = Rect::new(area.x, desk.body.bottom(), w, needs);
            desk.open_sessions = Rect::new(area.x, desk.needs.bottom(), w, sessions);
            let link = if self.sessions.unlinked { " F9 Unlinked " } else { " F9 Linked " };
            let foot = area.bottom() - 1;
            let jump = self.sessions.unlinked && self.sessions.active().is_some();
            let room = w - wide(link) - if jump { 9 } else { 0 };
            let theme = format!(" F4 {} ", self.roles.theme.name());
            let theme = if wide(&theme) > room { format!(" F4 {} ", cut(self.roles.theme.name(), room - 5)) } else { theme };
            buf.set_style(Rect::new(area.x, foot, w, 1), self.roles.bar());
            desk.button(
                buf,
                Rect::new(area.x, foot, wide(link), 1),
                link,
                self.roles.heading(),
                Command::Link,
            );
            if jump {
                desk.button(
                    buf,
                    Rect::new(area.x + wide(link), foot, 9, 1),
                    " F10 Jump",
                    self.roles.heading(),
                    Command::Jump,
                );
            }
            desk.button(
                buf,
                Rect::new(area.x + w - wide(&theme), foot, wide(&theme), 1),
                &theme,
                self.roles.heading(),
                Command::Themes,
            );
        }
        desk.workspace = terminal;
    }

    pub(in crate::app) fn context_header(&mut self, area: Rect, buf: &mut Buffer) {
        let roles = self.roles;
        let desk = &mut self.desk;
        let split = !desk.open_sessions.is_empty();
        let y = if split { area.y - 1 } else { area.y };
        let bar = Rect::new(area.x, area.y, area.width, 1);
        Clear.render(bar, buf);
        buf.set_style(bar, roles.plain_style().patch(roles.bar()));
        let mut right = area.right();
        let size = if desk.zoom { " ↙ F5 " } else { " ↗ F5 " };
        for (name, cmd) in [(size, Command::Zoom), (" Ctrl+K ", Command::Palette)] {
            let w = wide(name);
            right -= w;
            desk.button(buf, Rect::new(right, y, w, 1), name, roles.heading(), cmd);
        }
        let logo = " ◆ PROVOST ";
        let width = if split { right - area.x } else { wide(logo) };
        desk.button(
            buf,
            Rect::new(area.x, y, width, 1),
            logo,
            roles.heading(),
            Command::Visit("/".into()),
        );
        let rail = self.screen.as_ref().is_some_and(|screen| screen.rail.is_some());
        let mut x = area.x;
        if split {
            right = area.right() - 4;
            let icon = if desk.products_collapsed { "[+] " } else { "[−] " };
            desk.button(buf, Rect::new(right, area.y, 4, 1), icon, roles.heading(), Command::ToggleProducts);
            right -= 1;
            put(buf, right, area.y, "│", 1, roles.quiet().add_modifier(ratatui::style::Modifier::UNDERLINED));
            right -= 3;
            desk.button(buf, Rect::new(right, area.y, 3, 1), " ⚙ ", roles.heading(), Command::Settings);
            if desk.products_collapsed || rail || self.stack.depth() == 1 {
                rule(buf, x + wide(" Products"), right, area.y, roles);
                desk.button(
                    buf,
                    Rect::new(x, area.y, right - x, 1),
                    " Products",
                    roles.heading(),
                    Command::ToggleProducts,
                );
                if desk.products_collapsed || !rail {
                    return;
                }
            }
        } else {
            x += width;
            if rail {
                put(buf, x, area.y, " Products", right - x, roles.heading());
                desk.button(buf, Rect::new(right - 3, area.y, 3, 1), " ⚙ ", roles.heading(), Command::Settings);
            }
        }
        if rail {
            desk.hits.push((Rect::new(area.x, area.y + 1, area.width, 1), Command::Back));
            return;
        }
        if self.stack.depth() > 1 {
            desk.button(buf, Rect::new(x, area.y, 3, 1), " ‹ ", roles.heading(), Command::Back);
            x += 3;
        }
        let title = &self.stack.top().name;
        let used = put(buf, x, area.y, title, right - x, roles.heading());
        if split {
            rule(buf, x + used, right, area.y, roles);
        }
    }

    pub(in crate::app) fn workspace_sessions(&mut self, buf: &mut Buffer) {
        if self.desk.open_sessions.is_empty() {
            return;
        }
        let tabs = self.sessions.open_sessions();
        self.session_list(buf, &tabs);
        let desk = &mut self.desk;
        let area = desk.needs;
        let pending = desk.pending();
        let count: i64 = pending.iter().map(|(n, _, _, _)| *n).sum();
        let heading = format!(" NEEDS YOU {count}");
        let icon = if desk.needs_collapsed { "[+] " } else { "[−] " };
        let style = if count > 0 { self.roles.needs() } else { self.roles.heading() };
        buf.set_style(Rect::new(area.x, area.y, area.width, 1), self.roles.bar());
        rule(buf, area.x + wide(&heading), area.right() - 4, area.y, self.roles);
        desk.button(
            buf,
            Rect::new(area.x, area.y, area.width - 4, 1),
            &heading,
            style,
            Command::ToggleNeeds,
        );
        desk.button(
            buf,
            Rect::new(area.right() - 4, area.y, 4, 1),
            icon,
            self.roles.heading(),
            Command::ToggleNeeds,
        );
        let room = area.height.saturating_sub(1) as usize;
        desk.needs_scroll = desk.needs_scroll.min(pending.len().saturating_sub(room));
        for (i, (n, holds, title, href)) in pending.into_iter().skip(desk.needs_scroll).take(room).enumerate() {
            let count = if n > 1 { format!(" · {n}") } else { String::new() };
            let item = format!(" {} {title}{count}", if holds > 0 { "!" } else { " " });
            desk.button(
                buf,
                Rect::new(area.x, area.y + 1 + i as u16, area.width, 1),
                &item,
                Style::new(),
                Command::Visit(href),
            );
        }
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
        buf.set_style(Rect::new(x, y, w, 1), roles.bar());
        desk.rail.extend(tabs.iter().map(|tab| Command::Watch(tab.id.clone())));
        desk.focus = desk.focus.filter(|&i| i < desk.rail.len());
        let icon = if desk.sessions_collapsed { "[+] " } else { "[−] " };
        // F3 can reconnect detached agents. Show the number still visible
        // separately whenever it differs from the live count.
        let (heading, summary) = if tabs.len() < live.len() {
            (format!(" OPEN SESSIONS {}", tabs.len()), format!("F3 {} live total", live.len()))
        } else if ready == 0 {
            (" OPEN SESSIONS".to_owned(), format!("F3 {} live", live.len()))
        } else {
            (" OPEN SESSIONS".to_owned(), format!("F3 {} live · {ready} ready", live.len()))
        };
        let summary = if wide(&heading) + wide(&summary) + 6 > w {
            format!("F3 {} live", live.len())
        } else { summary };
        let left = (w - 5).saturating_sub(wide(&summary)).max(wide(&heading) + 1);
        rule(buf, x + wide(&heading), x + left, y, roles);
        desk.button(buf, Rect::new(x, y, left, 1), &heading, accent, Command::Live);
        desk.button(
            buf,
            Rect::new(x + left, y, w - 4 - left, 1),
            &summary,
            if ready > 0 { roles.needs() } else { quiet },
            Command::Live,
        );
        desk.button(buf, Rect::new(x + w - 4, y, 4, 1), icon, roles.heading(), Command::ToggleSessions);
        if desk.sessions_collapsed || bottom <= y + 1 {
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
            let style = if tab.current { accent } else { Style::new() };
            put(buf, x, row, marker, 3, if tab.ready { roles.needs() } else { quiet });
            let mut product = desk.scope_name(&tab.scope, false);
            if tab.unread > 0 {
                product.push_str(&format!(" · {} unread", tab.unread));
            }
            if status {
                put(buf, x + 3, row, &cut(&tab.title, w - 6), w - 6, style);
                let detail = format!("{product} · {}", tab.state);
                put(
                    buf,
                    x + 3,
                    row + 1,
                    &cut(&detail, w - 4),
                    w - 4,
                    if tab.ready { roles.needs() } else { quiet },
                );
            } else {
                let tag = format!(" · {}", cut(&product, (w - 9) / 2));
                let title = w - 6 - wide(&tag);
                put(buf, x + 3, row, &cut(&tab.title, title), title, style);
                put(buf, x + 3 + title, row, &tag, wide(&tag), quiet);
            }
            if desk.focus == Some(i) && desk.palette.is_none() {
                put(buf, x, row, " ▸ ", 3, roles.heading());
                buf.set_style(rect, roles.focus());
            }
            desk.button(
                buf,
                Rect::new(x + w - 3, row, 3, 1),
                " × ",
                quiet,
                Command::CloseTab(tab.id.clone()),
            );
            desk.hits.push((rect, desk.rail[i].clone()));
            row += rect.height;
        }
    }
}
impl Desk {
    pub(super) fn pending(&self) -> Vec<(i64, i64, String, String)> {
        let mut needs = Vec::new();
        for p in &self.products {
            let banner = p.banner.at("needs");
            let extras = crate::words::format::needs_count(banner) - banner.i("open");
            if p.needs.is_empty() {
                let count = crate::words::format::needs_count(banner);
                if count > 0 {
                    needs.push((count, banner.i("holding"), p.name.clone(), page_under(&p.href, "needs")));
                }
            }
            for v in &p.needs {
                let query = [("v", Some(v.i("line").to_string()))];
                let name = if v.b("main") {
                    p.name.clone()
                } else {
                    format!("{} › {}", p.name, v.text("letter").unwrap_or("Original"))
                };
                let mut remaining = v.i("open") + if v.b("main") { extras } else { 0 };
                for id in v.list("ids").iter().filter_map(Value::as_str) {
                    let href = with_query(&page_under(&p.href, &format!("needs/{id}")), &query);
                    let ask = p.asks.iter().find(|ask| ask.s("id") == id && ask.i("line") == v.i("line"));
                    let holds = ask.map_or(v.i("holding") > 0, |ask| ask.b("holds"));
                    let question = ask.map(|a| a.s("question")).unwrap_or_default();
                    needs.push((1, i64::from(holds), format!("{id} · {name} {question}"), href));
                    remaining -= 1;
                }
                if remaining > 0 {
                    let href = with_query(&page_under(&p.href, "needs"), &query);
                    needs.push((remaining, 0, format!("{name} · Review"), href));
                }
            }
        }
        needs.sort_by_key(|(_, holds, _, _)| std::cmp::Reverse(*holds));
        needs
    }
}
