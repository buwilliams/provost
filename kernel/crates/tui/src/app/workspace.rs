//! Navigation around the existing HUD pages. All commands go through App and Page.
use super::*;
use crate::colour::Theme;
mod frame;
mod tabs;
mod navigation;
pub(super) use navigation::ensure_spec;
mod search;
use crate::menu::{cut, cut_left, put, wide};
use crate::place::{page_under, with_query};
use ratatui::crossterm::event::{MouseButton, MouseEvent, MouseEventKind};
use ratatui::widgets::{Block, Clear, Widget};

#[derive(Clone)]
enum Command {
    Visit(String),
    Shortcut(char),
    Row(usize, Press),
    Section(String, &'static str),
    Review(String, &'static str),
    Local,
    Back,
    Palette,
    Home,
    ToggleRail,
    ToggleProducts,
    ToggleSessions,
    ToggleNeeds,
    Settings,
    View(String),
    Tab(usize),
    Close(usize),
    Split(bool),
    Other,
    Move,
    Reorder(bool),
    Link,
    Jump,
    Agent,
    New,
    LaunchView(usize),
    Detach,
    CloseTab(String),
    FullAgent,
    Sessions,
    Watch(String),
    Live,
    Themes,
    Apply(Theme),
    Zoom,
}

struct Product {
    id: String,
    name: String,
    href: String,
    banner: Value,
    needs: Vec<Value>,
    asks: Vec<Value>,
}

#[derive(Default)]
pub(super) struct Desk {
    pub enabled: bool,
    pub tabs: tabs::Tabs,
    pub embedded: bool,
    pub follow: bool,
    pub fallback: bool,
    pub editing: bool,
    pub switching: Option<String>,
    pub follow_link: Option<String>,
    pub workspace: Rect,
    pub needs: Rect,
    pub needs_collapsed: bool,
    pub needs_scroll: usize,
    pub glance_due: Option<Instant>,
    pub names: HashMap<(String,u64), String>,
    pub mains: HashMap<String,u64>,
    products: Vec<Product>,
    pub browsing_from: Option<Place>,
    index: HashMap<String, search::Index>,
    indexing: Option<String>,
    review: Option<(String, &'static str)>,
    confirmation: Option<(u64, String)>,
    local: bool,
    rail: Vec<Command>,
    section: Option<(String, &'static str)>,
    pub zoom: bool,
    pub hide_rail: bool,
    products_collapsed: bool,
    sessions_collapsed: bool,
    pub terminal: Rect,
    pub open_sessions: Rect,
    rail_width: Option<u16>,
    pub focus: Option<usize>,
    hits: Vec<(Rect, Command)>,
    pub body: Rect,
    pub palette: Option<String>,
    results: Vec<(Rect, Command)>,
    live_only: bool,
    themes: bool,
    parent: Option<(String, usize)>,
    saved: Option<Theme>,
    path: Option<std::path::PathBuf>,
    pick: usize,
}

impl Desk {
    pub fn folded_menu(&self) -> bool {
        self.products_collapsed && !self.open_sessions.is_empty()
    }

    pub fn reset(&mut self) {
        *self = Self { enabled: self.enabled, sessions_collapsed: true, needs_collapsed: true, path: self.path.take(), saved: self.saved, ..Self::default() };
    }

    pub fn products(&mut self, rows: &[Value]) {
        self.products = rows
            .iter()
            .filter_map(|p| {
                Some(Product {
                    id: p.text("id")?.into(),
                    name: p.text("name")?.into(),
                    href: p.text("href")?.into(),
                    banner: p.at("banner").clone(),
                    needs: p.list("variation_needs").to_vec(),
                    asks: p.list("asks").to_vec(),
                })
            })
            .collect();
        for product in &self.products {
            for scope in &product.needs {
                let line = scope.i("line") as u64;
                if scope.b("main") { self.mains.insert(product.id.clone(), line); }
                self.names.insert((product.id.clone(), line), scope.text("letter").unwrap_or("Original").into());
            }
        }
    }
}

impl App {
    pub fn workspace(&mut self, enabled: bool) {
        if enabled && !self.desk.enabled {
            self.desk.sessions_collapsed = true;
            self.desk.needs_collapsed = true;
        }
        self.desk.enabled = enabled;
        self.dirty = true;
    }

    /// Only real terminal clients opt into persistence. In-memory walks do
    /// not read or change the developer's theme.
    pub(crate) fn load_theme(&mut self) {
        let Some(path) = crate::client::kept_file().map(|p| p.with_file_name("tui-theme")) else {
            return;
        };
        if let Ok(name) = std::fs::read_to_string(&path)
            && let Some(theme) = Theme::ALL.into_iter().find(|t| t.name() == name.trim())
        {
            self.roles.theme = theme;
        }
        self.desk.path = Some(path);
        self.desk.saved = Some(self.roles.theme);
    }

    fn themes(&mut self, parent: Option<(String, usize)>) {
        self.desk.parent = parent;
        self.desk.themes = true;
        self.desk.live_only = false;
        self.desk.palette = Some(String::new());
        self.desk.pick = Theme::ALL.iter().position(|t| *t == self.roles.theme).unwrap_or(0);
        self.desk.saved = Some(self.roles.theme);
    }

    fn dismiss(&mut self) {
        if let Some(theme) = self.desk.saved {
            self.roles.theme = theme;
        }
        self.desk.themes = false;
        self.desk.live_only = false;
        self.desk.palette = None;
        if let Some((query, pick)) = self.desk.parent.take() {
            self.desk.palette = Some(query);
            self.desk.pick = pick;
        }
    }

    fn locked(&self) -> bool {
        self.typing || self.field.is_some() || self.shown.is_none() || matches!(self.stack.top().sub.as_str(), SUB_CONFIRM | SUB_LEAVE)
    }

    pub(super) fn workspace_hint(&self, width: u16) -> &'static str {
        if self.desk.focus.is_some() {
            return "↑↓ Select · Enter Open · → Return";
        }
        if self.desk.enabled && self.desk.tabs.focused && !self.desk.workspace.is_empty() {
            return "Ctrl+] Navigation · [ ] Tabs";
        }
        if self.locked() {
            return "↑↓ Select · Enter Choose · Esc Back";
        }
        if self.sessions.focused {
            "Ctrl+] Context · F6 Expand · ^K Menu"
        } else if width < 66 {
            "↑↓ Move · Enter Open · ^K Menu · q Quit"
        } else {
            "↑↓ Move · Enter Open · Esc Back · Tab Type · ^K Commands · q Quit"
        }
    }

    fn visit(&mut self, href: &str) {
        self.desk.focus = None;
        self.stale = true;
        self.go(href);
    }

    pub(super) fn home(&self) -> String {
        let at = self.desk.browsing_from.as_ref().unwrap_or(&self.place);
        let Some(product) = &at.product else { return "/".into() };
        let root = format!("/p/{}", crate::place::encoded(product));
        with_query(&root, &[("v", at.line.map(|v| v.to_string()))])
    }

    // Go to a page first when a command points to one of its nested menus.
    // Resolve against the loaded page so it supplies its own permissions and effects.
    pub(super) fn resolve_section(&mut self) {
        self.review_action();
        if self.desk.embedded && self.desk.section.as_ref().is_some_and(|(_, s)| *s == "runs") {
            self.desk.section = None;
            self.press(&Press::act("Runs", "runs:show"));
            return;
        }
        let Some((href, sub)) = self.desk.section.take() else { return };
        if self.address()==href && sub=="bring-in" {
            self.press(&Press::act("Bring in a Product","form:in"));
            return;
        }
        if self.address() == href
            && let Some(Some(screen)) = self.with_page(|page, cx| page.screen(cx, sub))
        {
            self.open_sub(sub, Kept::Nothing, &screen.name);
        }
    }

    fn commands(&self) -> Vec<(String, Command)> {
        let filter = self.desk.palette.as_deref().unwrap_or("").trim().to_lowercase();
        let mut list = Vec::new();
        if self.desk.themes {
            for theme in Theme::ALL {
                let mark = if Some(theme) == self.desk.saved { "✓" } else { " " };
                list.push((format!("{mark} {}", theme.name()), Command::Apply(theme)));
            }
        } else {
            let local = (self.desk.live_only && self.desk.local).then(|| self.sessions.product_tabs(self.session_place().product.as_deref()));
            for (title, id, _) in self.live_choices() {
                if local.as_ref().is_some_and(|tabs| !tabs.iter().any(|tab| tab.id == id)) {
                    continue;
                }
                list.push((format!("● {title}"), Command::Watch(id)));
            }
            if !self.desk.live_only {
                self.page_commands(&mut list);
            }
        }
        if filter.is_empty() {
            return list;
        }
        if !self.desk.themes && !self.desk.live_only {
            for (name, root) in self.product_roots() {
                if let Some(index) = self.desk.index.get(&root) {
                    list.extend(index.commands.iter().map(|(title, command)| (format!("{title} · {name}"), command.clone())));
                }
            }
        }
        let mut found: Vec<_> = list
            .into_iter()
            .filter_map(|item| {
                let mut text = item.0.to_lowercase();
                if let Command::Watch(id) = &item.1 {
                    text.push_str(&format!(" open sessions {}", id.to_lowercase()));
                } else if let Command::Jump = item.1 {
                    text.push_str(" go to session record");
                }
                Some((score(&filter, &text)?, item))
            })
            .collect();
        found.sort_by_key(|(rank, _)| *rank);
        found.into_iter().map(|(_, item)| item).collect()
    }

    fn page_commands(&self, list: &mut Vec<(String, Command)>) {
        if let Some(screen) = &self.screen {
            for act in screen.acts.iter().filter(|a| !a.press.off) {
                list.push((format!("{}   {}", act.letter.key(), act.short), Command::Shortcut(act.letter.key())));
            }
        }
        list.extend([
            ("/   Sessions and history".into(), Command::Sessions),
            ("Open sessions in this Product".into(), Command::Local),
            (format!("+   Start agent session · {}", self.target_name()), Command::New),
            ("Ctrl+]  Focus agent".into(), Command::Agent),
            ("F3  All open sessions  ›".into(), Command::Live),
            ("F4  Themes  ›".into(), Command::Themes),
            ("F5  Fullscreen context".into(), Command::Zoom),
            ("F6  Fullscreen agent".into(), Command::FullAgent),
            ("Toggle navigation rail".into(), Command::ToggleRail),
            (if self.sessions.unlinked { "F9  Link session" } else { "F9  Unlink session" }.into(), Command::Link),
            ("Home".into(), Command::Home),
            ("Provost settings".into(), Command::Settings),
        ]);
        if !self.desk.open_sessions.is_empty() {
            let action = |collapsed| if collapsed { "Expand" } else { "Collapse" };
            list.push((format!("{} Products", action(self.desk.products_collapsed)), Command::ToggleProducts));
            list.push((format!("{} Needs You", action(self.desk.needs_collapsed)), Command::ToggleNeeds));
            list.push((format!("{} Open sessions", action(self.desk.sessions_collapsed)), Command::ToggleSessions));
        }
        if self.place.product.is_some() {
            for (label,name) in [("Specification","spec"),("Sources","sources"),("Activity","activity"),("Runs","runs"),("Velocity","velocity"),("Pace","pace"),("Variations","variations"),("Delivery","delivery")] {
                list.push((format!("Go to {label} · {}",self.target_name()),Command::View(name.into())));
            }
        }
        list.push(("Needs you · all Products".into(),Command::View("needs".into())));
        list.push(("Products summary".into(),Command::View("summaries".into())));
        if self.way.by_password {
            list.push((words::SIGN_OUT.into(),Command::Section("/".into(),"signout")));
        }
        self.tab_commands(list);
        if self.sessions.active().is_some() {
            list.push(("F10 Jump to session record".into(), Command::Jump));
            list.push(("-   Detach session".into(), Command::Detach));
        }
        for (label, href) in [
            ("Products", "/"),
            ("Machines", "/machines"),
            ("Agent profiles", "/agents"),
            ("Tokens", "/tokens"),
            ("Uploads", "/uploads"),
            ("Agent Runs", "/agent-runs"),
            ("Shutdown", "/emergency-stop"),
        ] {
            list.push((format!("Go to {label}"), Command::Visit(href.into())));
        }
        list.push(("New Product".into(), Command::Section("/".into(), "new-product")));
        list.push(("Bring in a Product".into(), Command::Section("/".into(), "bring-in")));
        list.push(("GitHub".into(), Command::Section("/".into(), "github")));
        for (_,_,title,href) in self.desk.pending() {
            list.push((format!("Needs You · {title}"),Command::Visit(href)));
        }

        for (name, root) in self.product_roots() {
            list.push((format!("Go to {name}"), Command::Visit(root.clone())));
            let scope = format!(" · {name}");
            for (label, page) in [
                ("Activity", "changed"),
                ("Needs you", "needs"),
                ("Configure", "configure"),
                ("Report", "report"),
                ("Variations", "variations"),
                ("Limits", "limits"),
                ("History", "history"),
                ("From outside", "outside"),
                ("Work details", "leaving"),
                ("Cost figure", "cost"),
            ] {
                list.push((format!("Go to {label}{scope}"), Command::Visit(page_under(&root, page))));
            }
            for (label, tab) in [
                ("Sources", "sources"),
                ("Runs", "runs"),
                ("Main", "main"),
                ("Production", "production"),
                ("Delivery", "delivery"),
            ] {
                list.push((format!("Go to {label}{scope}"), Command::Visit(with_query(&root, &[("tab", Some(tab.into()))]))));
            }
            for (label, sub) in [
                ("Outcomes", "outcomes"),
                ("Releases", "releases"),
                ("Features", "features"),
                ("Settings", "more"),
                ("Cost and limits", "cost"),
            ] {
                list.push((format!("Open {label}{scope}"), Command::Section(root.clone(), sub)));
            }
        }
        if let Some(screen) = &self.screen {
            // Include items beyond the current viewport. Verify their identity again on dispatch.
            for (at, item) in draw::items_of(screen).iter().enumerate() {
                let Some(press) = &item.press else { continue };
                if matches!(&press.act, Act::Page(name) if name.starts_with("frame:view:")) {continue;}
                if press.off || matches!(press.act, Act::Back) {
                    continue;
                }
                if list.iter().any(|(_, cmd)| match (cmd, &press.act) {
                    (Command::Visit(href), Act::Go(to)) => href == to,
                    (Command::Section(href, sub), Act::Sub(name)) => self.address() == href && *sub == name,
                    _ => false,
                }) {
                    continue;
                }
                list.push((format!("Open {}", plain(&item.label)), Command::Row(at, press.clone())));
            }
        }
    }

    fn execute_command(&mut self, cmd: Command) {
        self.desk.focus = None;
        let parent = self.desk.palette.take().map(|q| (q, self.desk.pick));
        self.desk.parent = None;
        self.desk.live_only = false;
        // Repeated clicks while the first attachment is on its way must not
        // cancel its ticket and start a second agent.
        if self.sessions.opening.is_some() && matches!(cmd, Command::New | Command::Agent | Command::LaunchView(_)) {
            return;
        }
        let reorient = matches!(cmd, Command::Split(_)) && self.desk.tabs.split.is_some();
        if !reorient && !matches!(cmd, Command::Palette | Command::Themes | Command::Apply(_) | Command::Live | Command::Local | Command::ToggleRail | Command::ToggleNeeds | Command::ToggleProducts | Command::ToggleSessions | Command::Link) {
            self.desk.tabs.focused = false;
        }
        if !reorient && !matches!(
            cmd,
            Command::Local
                | Command::Live
                | Command::Palette
                | Command::Themes
                | Command::Apply(_)
                | Command::FullAgent
                | Command::ToggleRail
                | Command::Link
        ) {
            self.sessions.release_focus();
            self.desk.hide_rail = false;
        }
        if matches!(cmd, Command::Back | Command::Visit(_) | Command::Section(..) | Command::Home | Command::Review(..)
            | Command::Row(..) | Command::Shortcut(_) | Command::Jump | Command::Sessions)
        {
            self.desk.products_collapsed = false;
        }
        match cmd {
            Command::ToggleNeeds => self.desk.needs_collapsed = !self.desk.needs_collapsed,
            Command::Settings => self.execute_command(Command::Section("/".into(), "provost")),
            Command::View(name) => self.open_view(&name),
            Command::Tab(i) => self.select_tab(i, true),
            Command::Close(i) => self.close_view(i),
            Command::Split(below) => self.split_view(below),
            Command::Move => self.move_tab(),
            Command::Other => self.other_group(),
            Command::Reorder(right) => self.reorder_tab(right),
            Command::ToggleProducts => self.desk.products_collapsed = !self.desk.products_collapsed,
            Command::ToggleSessions => self.desk.sessions_collapsed = !self.desk.sessions_collapsed,
            Command::Palette => {
                self.workspace_key(KeyEvent::from(KeyCode::F(2)));
            }
            Command::ToggleRail => {
                self.desk.zoom = false;
                self.desk.hide_rail = !self.desk.hide_rail;
                self.stale = true;
            }
            Command::Home => {
                let home = self.home();
                if home == "/" {
                    self.execute_command(Command::Section(home, "provost"));
                } else {
                    self.visit(&home);
                }
            }
            Command::Back => self.activate(Key::Back),
            Command::Link => self.toggle_link(),
            Command::Jump => self.jump_session(),
            Command::Agent => self.focus_agent(),
            Command::New => self.enter_session(None, true),
            Command::LaunchView(id) => self.launch_view(id),
            Command::Detach => self.detach_active(),
            Command::CloseTab(id) => self.detach_tab(id),
            Command::FullAgent => self.full_agent(),
            Command::Review(href, action) => {
                self.desk.review = Some((href.clone(), action));
                self.visit(&href);
            }
            Command::Section(href, sub) => {
                self.desk.section = Some((href.clone(), sub));
                if self.address() == href {
                    self.resolve_section();
                } else {
                    self.visit(&href);
                }
            }
            Command::Themes => self.themes(parent),
            Command::Live | Command::Local => {
                self.desk.local = matches!(cmd, Command::Local);
                self.refresh_sessions();
                self.desk.live_only = true;
                self.desk.parent = parent;
                self.desk.palette = Some(String::new());
                self.desk.pick = 0;
            }
            Command::Apply(theme) => {
                self.roles.theme = theme;
                self.desk.saved = Some(theme);
                self.desk.themes = false;
                self.desk.parent = None;
                if let Some(path) = &self.desk.path
                    && let Err(error) = std::fs::create_dir_all(path.parent().unwrap()).and_then(|()| std::fs::write(path, theme.name()))
                {
                    self.said = Some(format!("Theme applied for this session only. {error}"));
                }
            }
            Command::Row(at, press) => {
                if let Some(screen) = &self.screen
                    && draw::items_of(screen).get(at).is_some_and(|i| i.press.as_ref() == Some(&press))
                    && !press.off
                {
                    self.stale = true;
                    self.press(&press);
                }
            }
            Command::Watch(id) => self.watch_live(id),
            Command::Visit(href) => {
                if !self.workspace_link(&href) { self.visit(&href); }
            }
            Command::Shortcut(c) => self.activate(Key::Letter(c)),
            Command::Sessions => {
                self.session_shortcut(KeyEvent::from(KeyCode::Char('/')));
            }
            Command::Zoom => {
                self.desk.zoom = !self.desk.zoom;
                self.stale = true;
            }
        }
    }

    fn palette_key(&mut self, key: KeyEvent) {
        let count = self.commands().len();
        let desk = &mut self.desk;
        match key.code {
            KeyCode::Esc | KeyCode::Left => self.dismiss(),
            KeyCode::Right if !desk.themes => {
                if let Some((_, cmd @ (Command::Themes | Command::Live))) = self.commands().into_iter().nth(self.desk.pick) {
                    self.execute_command(cmd);
                }
            }
            KeyCode::Up => desk.pick = desk.pick.saturating_sub(1),
            KeyCode::Down => desk.pick = (desk.pick + 1).min(count.saturating_sub(1)),
            KeyCode::Enter => {
                let at = desk.pick;
                let Some((_, cmd)) = self.commands().into_iter().nth(at) else {
                    return;
                };
                self.execute_command(cmd);
            }
            code => {
                let query = desk.palette.as_mut().unwrap();
                match code {
                    KeyCode::Backspace => {
                        query.pop();
                    }
                    KeyCode::Char(c) if !key.modifiers.contains(KeyModifiers::CONTROL) => query.push(c),
                    _ => return,
                }
                desk.pick = 0;
            }
        }
    }

    // Ctrl+K belongs to the shell even when a native agent has focus.
    // No palette keystrokes or pasted queries may reach the PTY.
    pub(super) fn workspace_event(&mut self, event: &Event) -> bool {
        if self.desk.palette.is_some() {
            match event {
                Event::Key(key) if key.kind != KeyEventKind::Release => {
                    if key.code == KeyCode::Char('k') && key.modifiers.contains(KeyModifiers::CONTROL) {
                        self.dismiss();
                    } else {
                        self.palette_key(*key);
                    }
                }
                Event::Paste(text) => {
                    self.desk.palette.as_mut().unwrap().push_str(&text.replace(char::is_control, " "));
                    self.desk.pick = 0;
                }
                Event::Mouse(mouse) => self.mouse(*mouse),
                _ => {}
            }
            self.index_next();
            return true;
        }
        if self.view_event(event) {
            return true;
        }
        match event {
            Event::Key(key)
                if self.sessions.focused
                    && key.kind != KeyEventKind::Release
                    && key.code == KeyCode::Char('k')
                    && key.modifiers.contains(KeyModifiers::CONTROL) =>
            {
                self.workspace_key(*key)
            }
            Event::Mouse(mouse) if !self.locked() => {
                if !self.session_mouse(*mouse) {
                    self.mouse(*mouse);
                }
                true
            }
            _ => false,
        }
    }

    pub(super) fn workspace_key(&mut self, key: KeyEvent) -> bool {
        use KeyCode::*;
        if self.desk.palette.is_some() {
            self.palette_key(key);
            return true;
        }
        let locked = self.locked();
        if !locked && key.code == F(4) {
            self.desk.focus = None;
            self.themes(None);
            return true;
        }
        if !locked
            && (matches!(key.code, F(2 | 3)) || (matches!(key.code, Char('k' | 'p')) && key.modifiers.contains(KeyModifiers::CONTROL)))
        {
            self.desk.focus = None;
            self.desk.parent = None;
            self.desk.live_only = key.code == F(3);
            self.desk.local = false;
            if self.desk.live_only {
                self.refresh_sessions();
            }
            self.desk.palette = Some(String::new());
            self.desk.pick = 0;
            return true;
        }
        if let Some(at) = self.desk.focus {
            match key.code {
                Esc | Right | Left => self.desk.focus = None,
                Up => self.desk.focus = Some(at.saturating_sub(1)),
                Down => self.desk.focus = Some((at + 1).min(self.desk.rail.len().saturating_sub(1))),
                Enter => {
                    if let Some(cmd) = self.desk.rail.get(at).cloned() {
                        self.execute_command(cmd);
                    }
                }
                Char('q') => self.leave(),
                _ => {}
            }
            return true;
        }
        match key.code {
            Home if !locked => self.execute_command(Command::Home),
            Esc if !locked && self.desk.zoom => self.execute_command(Command::Zoom),
            Esc | Right if !locked && self.desk.hide_rail => self.desk.hide_rail = false,
            F(5) if !locked => self.execute_command(Command::Zoom),
            F(6) if !locked => self.full_agent(),
            F(7 | 8) if !locked && !self.desk.body.is_empty() && !self.desk.workspace.is_empty() => {
                let step = if key.code == F(7) { 3 } else { -3 };
                self.desk.rail_width = Some(self.desk.body.width.saturating_add_signed(step));
            }
            F(9) if !locked => self.toggle_link(),
            F(10) if !locked => self.execute_command(Command::Jump),
            Left if !locked && !self.desk.rail.is_empty() => {
                self.desk.sessions_collapsed = false;
                self.desk.focus = Some(0);
            }
            Left if !locked && self.desk.hide_rail => self.desk.hide_rail = false,
            Right | BackTab if !locked && !self.desk.embedded && !self.desk.tabs.entries.is_empty() => self.cycle_tab(key.code == Right),
            Right | BackTab if !locked && !self.desk.embedded => self.next_tab(key.code == Right),
            _ if !locked && self.desk.body.is_empty() => {
                if !self.session_shortcut(key) || key.code == Char('/') {
                    self.desk.hide_rail = false;
                }
            }
            _ if !locked && self.desk.folded_menu() => {
                // The hidden menu has no active rows. A navigation key first reveals it.
                if key.code == Char('q') {
                    self.leave();
                } else if !self.session_shortcut(key) || key.code == Char('/') {
                    self.desk.products_collapsed = false;
                }
            }
            PageUp | PageDown => self.turn_page(key.code == PageDown),
            Up | Down => {
                let after = key.code == Down;
                let selected = self.stack.top().selected.unwrap_or(0);
                let range = 1..=draw::MAX_ROWS;
                let next = if after {
                    range.filter(|&d| d > selected).find(|&d| self.drawn.digits[d].is_some())
                } else {
                    range.rev().filter(|&d| d < selected).find(|&d| self.drawn.digits[d].is_some())
                };
                if next.is_some() {
                    self.said = None;
                    self.stack.top_mut().selected = next;
                } else if after || self.drawn.page > 0 {
                    self.turn_page(after);
                }
            }
            Enter => {
                if let Some(slot) = self.stack.top().selected.filter(|d| *d <= draw::MAX_ROWS) {
                    self.activate(Key::Digit(slot));
                }
            }
            _ => return false,
        }
        true
    }

    pub(super) fn mouse(&mut self, mouse: MouseEvent) {
        if self.stale || self.loading.as_ref().is_some_and(|l| l.page.is_some()) || self.leaving || self.typing || self.field.is_some() {
            return;
        }
        let point = (mouse.column, mouse.row).into();
        if self.desk.palette.is_some() {
            match mouse.kind {
                MouseEventKind::Down(MouseButton::Left) => {
                    let hit = self.desk.results.iter().find(|(rect, _)| rect.contains(point)).cloned();
                    if let Some((_, cmd)) = hit {
                        self.execute_command(cmd);
                    } else {
                        self.dismiss();
                    }
                }
                MouseEventKind::ScrollDown => self.palette_key(KeyEvent::from(KeyCode::Down)),
                MouseEventKind::ScrollUp => self.palette_key(KeyEvent::from(KeyCode::Up)),
                _ => {}
            }
            return;
        }
        match mouse.kind {
            MouseEventKind::Down(MouseButton::Right) if !self.locked() => {
                self.workspace_key(KeyEvent::from(KeyCode::F(2)));
            }
            MouseEventKind::Down(MouseButton::Left) => {
                if let Some((_, cmd)) = self.desk.hits.iter().find(|(rect, _)| rect.contains(point)).cloned() {
                    self.execute_command(cmd);
                } else if self.desk.body.contains(point)
                    && let Some(slot) = self.drawn.rows.iter().zip(&self.drawn.under)
                        .position(|(&row, &detail)| row == Some(mouse.row) || detail == Some(mouse.row))
                {
                    self.desk.focus = None;
                    self.sessions.release_focus();
                    self.desk.tabs.focused = false;
                    self.stack.top_mut().selected = Some(slot);
                    self.activate(Key::Digit(slot));
                }
            }
            MouseEventKind::ScrollUp | MouseEventKind::ScrollDown if self.desk.open_sessions.contains(point) && !self.desk.sessions_collapsed && !self.desk.rail.is_empty() => {
                self.sessions.release_focus();
                self.desk.tabs.focused = false;
                let at = self.desk.focus.unwrap_or(0);
                let delta = if mouse.kind == MouseEventKind::ScrollDown { 1 } else { -1 };
                self.desk.focus = Some(at.saturating_add_signed(delta).min(self.desk.rail.len().saturating_sub(1)));
            }
            MouseEventKind::ScrollUp | MouseEventKind::ScrollDown if self.desk.needs.contains(point) => {
                self.desk.needs_scroll = self.desk.needs_scroll.saturating_add_signed(if mouse.kind == MouseEventKind::ScrollUp { -1 } else { 1 });
            }
            MouseEventKind::ScrollUp | MouseEventKind::ScrollDown if self.desk.body.contains(point) => {
                self.desk.tabs.focused = false;
                self.sessions.release_focus();
                self.desk.focus = None;
                self.turn_page(mouse.kind == MouseEventKind::ScrollDown);
            }
            _ => {}
        }
    }

    pub(super) fn workspace_finish(&mut self, area: Rect, buf: &mut Buffer) {
        if !self.desk.enabled && !self.desk.embedded {
            return;
        }
        let level = self.stack.top_mut();
        let slots = self.drawn.digits;
        let available = |d: &usize| slots.get(*d).is_some_and(Option::is_some);
        if !self.typing && self.field.is_none() {
            let cancel = self.screen.as_ref().filter(|s| s.tab == Tab::No).and_then(|screen| {
                let items = draw::items_of(screen);
                (1..=draw::MAX_ROWS).find(|&d| slots[d].and_then(|at| items.get(at)).and_then(|i| i.press.as_ref()).is_some_and(|p| p.act == Act::Back))
            });
            // The navigation stack retains selection for lists. A confirmation
            // starts at No on every visit, even when it reuses an old level.
            let visit = cancel.and_then(|_| self.shown.as_ref().map(|shown| (shown.id, level.sub.clone())));
            if visit.is_some() && self.desk.confirmation != visit {
                level.selected = cancel;
            }
            self.desk.confirmation = visit;
            // Enter keeps browsing. Starting the agent in slot 1 takes a
            // deliberate move up, click or digit, including after paging.
            let starts_agent = self.screen.as_ref().and_then(|s| s.pinned.0.as_ref())
                .and_then(|item| item.press.as_ref()).is_some_and(|p| matches!(&p.act, Act::Page(name) if name == "frame:view:start"));
            let first = if starts_agent { 2 } else { 1 };
            level.selected = level.selected.filter(available).or(cancel).or_else(|| {
                let mut rows = first..=draw::MAX_ROWS;
                if level.selected == Some(usize::MAX) { rows.rev().find(available) } else { rows.find(available) }
            });
        }
        if let Some(y) = self.drawn.actions
            && let Some(screen) = &self.screen
        {
            let mut x = area.x;
            for act in screen.acts.iter().filter(|act| act.summary.is_none()).take(4) {
                let w = wide(&act.short) + 2;
                if x + w > area.x + area.width.min(WIDEST) {
                    break;
                }
                if !act.press.off {
                    self.desk.hits.push((Rect::new(x, y, w, 1), Command::Shortcut(act.letter.key())));
                }
                x += w + 3;
            }
        }
        let rail = self.desk.enabled && !self.desk.open_sessions.is_empty();
        if rail {
            // The menu renderer supplies foreground roles but its text runs use
            // the document background. Give the entire rail a single surface.
            buf.set_style(area, self.roles.panel());
            if let Some(y) = self.drawn.actions {
                buf.set_style(Rect::new(area.x, y, area.width, 1), self.roles.quiet());
            }
            buf.set_style(Rect::new(area.x, area.bottom() - 1, area.width, 1), self.roles.quiet());
        }
        let focused = if self.desk.embedded {
            self.desk.tabs.focused
        } else {
            self.desk.palette.is_none() && self.desk.focus.is_none() && !self.sessions.focused && !self.desk.tabs.focused
        };
        for (d, row) in self.drawn.rows.iter().enumerate() {
            let Some(y) = *row else { continue };
            let current = focused && level.selected == Some(d) && available(&d);
            put(buf, area.x, y, if current { " ▸ " } else { "   " }, 3, self.roles.heading());
            if current {
                let width = area.width.min(WIDEST);
                buf.set_style(Rect::new(area.x, y, width, 1), self.roles.focus());
                if let Some(detail_y) = self.drawn.under[d] {
                    buf.set_style(Rect::new(area.x, detail_y, width, 1), self.roles.bar());
                }
            }
        }
        if !self.locked() && !self.desk.embedded {
            self.context_header(area, buf);
        }
    }

    pub(super) fn workspace_popup(&mut self, area: Rect, buf: &mut Buffer) {
        if let Some(query) = &self.desk.palette {
            let cmds = self.commands();
            self.desk.results.clear();
            self.desk.pick = self.desk.pick.min(cmds.len().saturating_sub(1));
            let w = area.width.min(58);
            let h = area.height.min(13);
            let popup = Rect::new(area.x + (area.width - w) / 2, area.y + (area.height - h) / 2, w, h);
            Clear.render(popup, buf);
            buf.set_style(popup, self.roles.plain_style());
            Block::bordered()
                .title(if self.desk.themes {
                    if self.roles.bare { " Themes · NO_COLOR active " } else { " Themes · Enter save · Esc cancel " }
                } else if self.desk.live_only && self.desk.local {
                    " Open sessions · Esc close "
                } else if self.desk.live_only {
                    " Live agents · Esc close "
                } else {
                    " Commands · Esc close "
                })
                .border_style(self.roles.heading())
                .render(popup, buf);
            let x = popup.x + 2;
            put(buf, x, popup.y + 1, &cut_left(&format!("› {query}▏"), w - 4), w - 4, self.roles.heading());
            let room = usize::from(h - 4);
            let start = self.desk.pick.saturating_sub(room - 1);
            if cmds.is_empty() {
                put(
                    buf,
                    x,
                    popup.y + 3,
                    if self.desk.live_only && query.is_empty() {
                        "No live agents"
                    } else if self.desk.indexing.is_some() && !self.desk.live_only && !self.desk.themes {
                        "Searching Products…"
                    } else {
                        "No matches"
                    },
                    w - 4,
                    self.roles.quiet(),
                );
            }
            for (i, (name, command)) in cmds.iter().enumerate().skip(start).take(room) {
                self.desk.results.push((Rect::new(x, popup.y + 3 + (i - start) as u16, w - 4, 1), command.clone()));
                let y = popup.y + 3 + (i - start) as u16;
                put(buf, x, y, name, w - 4, self.roles.plain_style());
                if i == self.desk.pick {
                    buf.set_style(Rect::new(x, y, w - 4, 1), self.roles.focus());
                }
                if let Command::Apply(theme) = command
                    && !self.roles.bare
                {
                    let swatch = Roles { theme: *theme, ..self.roles };
                    for (slot, colour) in [swatch.heading_colour(), swatch.quiet_colour(), swatch.needs_colour(), swatch.refusal_colour()]
                        .into_iter()
                        .enumerate()
                    {
                        put(buf, popup.right() - 10 + slot as u16 * 2, y, "██", 2, ratatui::style::Style::new().fg(colour));
                    }
                }
            }
        }
    }
}

// Prefer a contiguous match, then initials and other short subsequences.
// Terms can appear in any order, e.g. "lantern ready".
fn score(query: &str, text: &str) -> Option<usize> {
    query.split_whitespace().try_fold(0, |total, word| {
        if let Some(at) = text.find(word) {
            return Some(total + at.min(32));
        }
        // A short abbreviation of a single label ("tsks" for Tasks)
        // should outrank an unrelated TSK id followed by text containing s.
        if let Some(cost) = text
            .split_whitespace()
            .enumerate()
            .filter_map(|(at, part)| {
                let mut rest = part.chars();
                let mut gaps = 0;
                for ch in word.chars() {
                    gaps += rest.position(|c| c == ch)?;
                }
                Some(at + gaps * 2)
            })
            .min()
        {
            return Some(total + 40 + cost);
        }
        let mut chars = word.chars().peekable();
        let mut penalty = 64;
        let mut boundary = true;
        for c in text.chars() {
            if Some(&c) == chars.peek() {
                chars.next();
                if !boundary {
                    penalty += 4;
                }
                if chars.peek().is_none() {
                    return Some(total + penalty);
                }
            } else {
                penalty += 1;
            }
            boundary = !c.is_alphanumeric();
        }
        None
    })
}
