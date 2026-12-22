//! Walnut follows the terminal background. Other workspace themes also set panel and text colours.
//! In the default theme, plain text, every item's number and label,
//! and the keys line are the terminal's own colour, so the TUI is as dark or as light as his terminal is. Four
//! roles carry a tint taken from the website's walnut (`hud/src/style.css:85-100`), one set for a dark terminal
//! and one for a light; headings are bold and links underlined. Nothing is said by colour alone: what needs
//! him has its `!`, a refusal its `×`, a heading is bold.
//!
//! The mode is known in this order: `PROVOST_TUI_MODE=dark` or `light`; what the terminal answers when asked
//! for its ground colour before the TUI takes the screen ([`ask`]); dark.
//!
//! 24-bit is used where `COLORTERM` says so and the program is not under tmux; otherwise the 256. Under tmux
//! `COLORTERM` is the word of the terminal tmux was started in, not of the one now attached, and where it is
//! stale tmux maps 24-bit down by itself to muddy colours.

use crate::menu::Tone;
use ratatui::style::{Color, Modifier, Style};
use std::time::{Duration, Instant};

/// Whether his terminal is dark or light.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Mode {
    Dark,
    Light,
}

/// The roles' colours for a mode, in 24-bit or in the 256.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Roles {
    pub mode: Mode,
    pub theme: Theme,
    pub rich: bool,
    /// `NO_COLOR` is set: no colour is written at all. Bold and underline stay, since they are then all that
    /// marks a heading or a link.
    pub bare: bool,
}

const fn rgb(hex: u32) -> Color {
    Color::Rgb((hex >> 16) as u8, (hex >> 8) as u8, hex as u8)
}

/// Palettes also supply defaults for terminal cells without explicit ANSI colours.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Theme { Walnut, Paper, Pine, Dusk, Catppuccin, TokyoNight, Nord, Dracula, Gruvbox, RosePine, SolarizedLight, Latte }

impl Theme {
    pub const ALL: [Self; 12] = [Self::Walnut, Self::Paper, Self::Pine, Self::Dusk, Self::Catppuccin, Self::TokyoNight, Self::Nord, Self::Dracula, Self::Gruvbox, Self::RosePine, Self::SolarizedLight, Self::Latte];

    pub fn name(self) -> &'static str {
        match self {
            Self::Walnut => "Walnut",
            Self::Paper => "Paper",
            Self::Pine => "Pine",
            Self::Dusk => "Dusk",
            Self::Catppuccin => "Catppuccin Mocha",
            Self::TokyoNight => "Tokyo Night",
            Self::Nord => "Nord",
            Self::Dracula => "Dracula",
            Self::Gruvbox => "Gruvbox",
            Self::RosePine => "Rosé Pine",
            Self::SolarizedLight => "Solarized Light",
            Self::Latte => "Catppuccin Latte",
        }
    }

    // Background, text, muted text, accent, attention, refusal. Each swatch
    // includes an explicit 256-colour fallback for multiplexers.
    fn palette(self) -> Option<[(u32, u8); 6]> {
        Some(match self {
            Self::Walnut => return None,
            Self::Paper => [(0xfffdf9, 255), (0x312e29, 236), (0x72695c, 242), (0x265982, 24), (0x835513, 94), (0xaa3730, 124)],
            Self::Pine => [(0x142725, 233), (0xdceae0, 194), (0x96ada1, 109), (0x8edbab, 115), (0xe8c079, 222), (0xf38b73, 210)],
            Self::Dusk => [(0x211e36, 234), (0xe4e2f0, 255), (0xaaaaca, 146), (0xc3aaff, 147), (0xf2ca88, 222), (0xff8e98, 210)],
            Self::Catppuccin => [(0x1e1e2e, 234), (0xcdd6f4, 189), (0xa6adc8, 146), (0xcba6f7, 183), (0xf9e2af, 223), (0xf38ba8, 211)],
            Self::TokyoNight => [(0x1a1b26, 234), (0xc0caf5, 189), (0x9aa5ce, 146), (0x7aa2f7, 111), (0xe0af68, 179), (0xf7768e, 210)],
            Self::Nord => [(0x2e3440, 236), (0xeceff4, 255), (0xa9b6ca, 146), (0x88c0d0, 110), (0xebcb8b, 222), (0xe58a92, 174)],
            Self::Dracula => [(0x282a36, 235), (0xf8f8f2, 255), (0xa6afd1, 146), (0x50fa7b, 84), (0xf1fa8c, 228), (0xff7979, 210)],
            Self::Gruvbox => [(0x282828, 235), (0xebdbb2, 223), (0xbdae93, 144), (0xfabd2f, 214), (0xfea45c, 215), (0xfb7160, 203)],
            Self::RosePine => [(0x191724, 234), (0xe0def4, 189), (0xaaa6c0, 146), (0xebbcba, 217), (0xf6c177, 222), (0xeb6f92, 204)],
            Self::SolarizedLight => [(0xfdf6e3, 230), (0x073642, 23), (0x586e75, 240), (0x006798, 24), (0x925500, 94), (0xb82036, 124)],
            Self::Latte => [(0xeff1f5, 255), (0x4c4f69, 60), (0x62657a, 241), (0x6932b5, 55), (0x965000, 94), (0xb91541, 125)],
        })
    }
}

impl Roles {
    /// Dark, in the 256: what a test draws with.
    pub const fn plain() -> Roles {
        Roles { theme: Theme::Walnut, mode: Mode::Dark, rich: false, bare: false }
    }

    pub const fn of(mode: Mode, rich: bool) -> Roles {
        Roles { theme: Theme::Walnut, mode, rich, bare: false }
    }

    /// The same roles with no colour written (`NO_COLOR`).
    pub const fn without_colour(mut self) -> Roles {
        self.bare = true;
        self
    }

    fn tinted(self, colour: Color) -> Style {
        if self.bare { Style::new() } else { Style::new().fg(colour) }
    }

    fn pick(self, role: usize, dark: (u32, u8), light: (u32, u8)) -> Color {
        let (full, of_256) = self.theme.palette().map(|colors| colors[role]).unwrap_or(if self.mode == Mode::Dark { dark } else { light });
        if self.rich { rgb(full) } else { Color::Indexed(of_256) }
    }

    /// Quiet: notes, line 1's earlier names, the dots of the keys line. Dart on dark, bark on light.
    pub fn quiet_colour(self) -> Color {
        self.pick(2, (0x9c8a68, 137), (0x73573f, 95))
    }

    /// Headings (the last name of line 1, section names) and links. Kraft on dark, wood on light. In the 256
    /// the light wood is 58 (#5f5f00, the nearest to it), so that a heading and what needs him (94) differ.
    pub fn heading_colour(self) -> Color {
        self.pick(3, (0xc39a62, 180), (0x6a4429, 58))
    }

    /// Needs him. Amber on dark; the amber darkened on light.
    pub fn needs_colour(self) -> Color {
        self.pick(4, (0xf5a83a, 215), (0x8f5200, 94))
    }

    /// A refusal. The orange lifted on dark; the orange on light.
    pub fn refusal_colour(self) -> Color {
        self.pick(5, (0xe8794a, 173), (0xb83c08, 130))
    }

    /// The underlying HUD surface. Walnut and NO_COLOR keep the terminal defaults.
    pub fn plain_style(self) -> Style {
        if self.bare || self.theme == Theme::Walnut { return Style::new(); }
        Style::new().bg(self.pick(0, (0,0), (0,0))).fg(self.pick(1, (0,0), (0,0)))
    }

    // The rail and headings are separate from the background of a native
    // terminal. Keep the same hierarchy in true colour and under tmux.
    fn surface(self, raised: bool) -> Style {
        if self.bare { return Style::new(); }
        let (panel, bar) = match self.theme {
            Theme::Walnut => return if raised {
                Style::new().bg(self.pick(0, (0x362f26, 236), (0xe7dfd2, 253)))
            } else {
                Style::new()
            },
            Theme::Paper => ((0xf4f2ed, 255), (0xe2e7ec, 253)),
            Theme::Pine => ((0x0f201e, 233), (0x243c37, 237)),
            Theme::Dusk => ((0x19172b, 233), (0x322e4d, 237)),
            Theme::Catppuccin => ((0x181825, 233), (0x313244, 237)),
            Theme::TokyoNight => ((0x16161e, 233), (0x292e42, 236)),
            Theme::Nord => ((0x242933, 235), (0x3b4252, 238)),
            Theme::Dracula => ((0x21222c, 235), (0x383a4c, 237)),
            Theme::Gruvbox => ((0x1d2021, 234), (0x3c3836, 237)),
            Theme::RosePine => ((0x14121e, 233), (0x302d41, 236)),
            Theme::SolarizedLight => ((0xeee8d5, 254), (0xdedacf, 253)),
            Theme::Latte => ((0xe6e9ef, 254), (0xd3d9e5, 252)),
        };
        let (hex, index) = if raised { bar } else { panel };
        Style::new().bg(if self.rich { rgb(hex) } else { Color::Indexed(index) })
    }

    pub(crate) fn panel(self) -> Style { self.surface(false) }

    pub(crate) fn bar(self) -> Style { self.surface(true) }

    /// The only high contrast fill belongs to the keyboard target.
    pub(crate) fn focus(self) -> Style {
        if self.bare { return Style::new().add_modifier(Modifier::REVERSED); }
        Style::new().bg(self.heading_colour()).fg(self.pick(0, (0x211c16, 234), (0xfff9ee, 230)))
            .add_modifier(Modifier::BOLD)
    }

    pub fn quiet(self) -> Style {
        self.tinted(self.quiet_colour())
    }

    pub fn heading(self) -> Style {
        self.tinted(self.heading_colour()).add_modifier(Modifier::BOLD)
    }

    pub fn link(self) -> Style {
        self.tinted(self.heading_colour()).add_modifier(Modifier::UNDERLINED)
    }

    pub fn needs(self) -> Style {
        self.tinted(self.needs_colour()).add_modifier(Modifier::BOLD)
    }

    pub fn refusal(self) -> Style {
        self.tinted(self.refusal_colour())
    }

    /// How words in a tone are drawn.
    pub fn tone(self, tone: Tone) -> Style {
        match tone {
            Tone::Plain | Tone::Second | Tone::Added | Tone::Removed => self.plain_style(),
            Tone::Muted | Tone::Tag => self.quiet(),
            Tone::Bold => Style::new().add_modifier(Modifier::BOLD),
            Tone::Loud => self.needs(),
        }
    }
}

/// The mode as the setting names it: "dark" or "light", in any case; none for anything else.
pub fn mode_named(setting: Option<&str>) -> Option<Mode> {
    match setting.map(|word| word.trim().to_ascii_lowercase()).as_deref() {
        Some("dark") => Some(Mode::Dark),
        Some("light") => Some(Mode::Light),
        _ => None,
    }
}

/// The mode of a ground colour: lighter than mid grey is light. Each part is out of 65535.
pub fn mode_of_ground(red: u16, green: u16, blue: u16) -> Mode {
    // How light the eye takes it to be.
    let light = 0.2126 * f64::from(red) + 0.7152 * f64::from(green) + 0.0722 * f64::from(blue);
    if light > 32767.5 { Mode::Light } else { Mode::Dark }
}

/// The mode, by the order above: the setting, what the terminal answered, dark.
pub fn mode_from(setting: Option<&str>, answered: Option<(u16, u16, u16)>) -> Mode {
    mode_named(setting).or(answered.map(|(red, green, blue)| mode_of_ground(red, green, blue))).unwrap_or(Mode::Dark)
}

/// Whether 24-bit colours are used: `COLORTERM` says so, and the program is not under tmux.
pub fn rich(colorterm: Option<&str>, tmux: bool) -> bool {
    !tmux && matches!(colorterm, Some("truecolor" | "24bit"))
}

/// The ground colour in a terminal's answer to `OSC 11 ; ?`: `ESC ] 11 ; rgb:RRRR/GGGG/BBBB` and its end. Each
/// part may have one to four hex digits; it is scaled to 65535.
pub fn ground_in(answer: &[u8]) -> Option<(u16, u16, u16)> {
    let text = String::from_utf8_lossy(answer);
    let rest = text.split("]11;rgb:").nth(1)?;
    let colour: String = rest.chars().take_while(|letter| letter.is_ascii_hexdigit() || *letter == '/').collect();
    let mut parts = colour.split('/').map(|part| {
        let value = u32::from_str_radix(part, 16).ok()?;
        let most = match part.len() {
            1 => 0xf,
            2 => 0xff,
            3 => 0xfff,
            4 => 0xffff,
            _ => return None,
        };
        u16::try_from(value * 0xffff / most).ok()
    });
    Some((parts.next()??, parts.next()??, parts.next()??))
}

/// True once the answer to "device attributes" stands in what was read: `ESC [ ? … c`. Every terminal answers
/// that one, so it marks the end of what the terminal has to say.
fn attributes_in(answer: &[u8]) -> bool {
    answer.windows(3).enumerate().any(|(at, three)| three == b"\x1b[?" && answer[at..].contains(&b'c'))
}

/// How long the terminal is given to answer.
pub const PATIENCE: Duration = Duration::from_secs(1);

/// Asks the terminal for its ground colour, before the TUI takes the screen: the colour (`OSC 11`), then its
/// device attributes. Reads until the second answer or one second. None where the terminal did not say (tmux
/// with no client attached answers the attributes and not the colour). What the terminal answered is returned
/// too, for the walk that records it.
pub fn ask() -> (Option<(u16, u16, u16)>, Vec<u8>) {
    use nix::poll::{poll, PollFd, PollFlags, PollTimeout};
    use ratatui::crossterm::terminal::{disable_raw_mode, enable_raw_mode};
    use std::io::Write;
    use std::os::fd::AsFd;
    let mut heard: Vec<u8> = Vec::new();
    if enable_raw_mode().is_err() {
        return (None, heard);
    }
    let mut out = std::io::stdout();
    let asked = out.write_all(b"\x1b]11;?\x1b\\\x1b[c").and_then(|()| out.flush());
    if asked.is_ok() {
        let stdin = std::io::stdin();
        let began = Instant::now();
        while !attributes_in(&heard) {
            let left = PATIENCE.saturating_sub(began.elapsed());
            if left.is_zero() {
                break;
            }
            let mut fds = [PollFd::new(stdin.as_fd(), PollFlags::POLLIN)];
            let wait = PollTimeout::try_from(left.as_millis().min(1000) as i32).unwrap_or(PollTimeout::ZERO);
            match poll(&mut fds, wait) {
                Ok(ready) if ready > 0 => {
                    let mut some = [0u8; 256];
                    match nix::unistd::read(stdin.as_fd(), &mut some) {
                        Ok(count) if count > 0 => heard.extend_from_slice(&some[..count]),
                        _ => break,
                    }
                }
                Ok(_) => break,
                Err(nix::errno::Errno::EINTR) => {}
                Err(_) => break,
            }
        }
    }
    let _left_raw = disable_raw_mode();
    (ground_in(&heard), heard)
}

/// The roles for this program's terminal: the mode by its order, and 24-bit or the 256 as the environment says.
/// It asks the terminal only where the setting does not say.
pub fn detect() -> Roles {
    let set = |name: &str| std::env::var(name).ok().filter(|value| !value.is_empty());
    let setting = set("PROVOST_TUI_MODE");
    let answered = if mode_named(setting.as_deref()).is_some() { None } else { ask().0 };
    let roles = Roles::of(mode_from(setting.as_deref(), answered), rich(set("COLORTERM").as_deref(), set("TMUX").is_some()));
    if set("NO_COLOR").is_some() {
        // The library that writes to the terminal, told of NO_COLOR, would undo each bold and underline as it
        // is written. It is told to write what it is given, and it is given no colour.
        ratatui::crossterm::style::force_color_output(true);
        return roles.without_colour();
    }
    roles
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_mode_is_the_setting_then_the_terminals_answer_then_dark() {
        assert_eq!(mode_from(Some("light"), None), Mode::Light);
        assert_eq!(mode_from(Some(" Dark "), Some((0xffff, 0xffff, 0xffff))), Mode::Dark);
        assert_eq!(mode_from(None, Some((0xffff, 0xffff, 0xffff))), Mode::Light);
        assert_eq!(mode_from(Some("sepia"), Some((0xfdfd, 0xf6f6, 0xe3e3))), Mode::Light);
        assert_eq!(mode_from(None, Some((0x1e1e, 0x1e1e, 0x1e1e))), Mode::Dark);
        assert_eq!(mode_from(None, None), Mode::Dark);
    }

    #[test]
    fn the_terminals_answer_is_read_in_each_of_its_forms() {
        assert_eq!(ground_in(b"\x1b]11;rgb:ffff/ffff/ffff\x1b\\\x1b[?64;1;2c"), Some((0xffff, 0xffff, 0xffff)));
        assert_eq!(ground_in(b"\x1b]11;rgb:1e/1e/1e\x07"), Some((0x1e1e, 0x1e1e, 0x1e1e)));
        assert_eq!(ground_in(b"\x1b]11;rgb:000/fff/000\x07"), Some((0, 0xffff, 0)));
        assert_eq!(ground_in(b"\x1b[?64;1;2c"), None);
        assert_eq!(ground_in(b"\x1b]11;rgb:zz/00/00\x07"), None);
        assert!(attributes_in(b"\x1b]11;rgb:1e/1e/1e\x07\x1b[?1;2c"));
        assert!(!attributes_in(b"\x1b]11;rgb:1e/1e/1e\x07"));
    }

    #[test]
    fn workspace_focus_stands_out_in_every_theme_and_without_colour() {
        for theme in Theme::ALL {
            for rich in [true, false] {
                for mode in [Mode::Dark, Mode::Light] {
                    let roles = Roles { theme, mode, rich, bare: false };
                    let focus = roles.focus();
                    assert_ne!(focus.bg, focus.fg);
                    assert_ne!(focus.bg, roles.bar().bg);
                    assert_ne!(focus.bg, roles.panel().bg);
                    let bare = roles.without_colour();
                    for style in [bare.focus(), bare.panel(), bare.bar()] {
                        assert_eq!((style.fg, style.bg), (None, None));
                    }
                    assert!(bare.focus().add_modifier.contains(Modifier::REVERSED));
                }
            }
        }
    }

    #[test]
    fn each_role_has_its_colour_by_mode_and_no_role_sets_a_ground_or_reverses() {
        let (dark, light) = (Roles::of(Mode::Dark, true), Roles::of(Mode::Light, true));
        assert_eq!((dark.quiet_colour(), dark.heading_colour(), dark.needs_colour(), dark.refusal_colour()), (rgb(0x9c8a68), rgb(0xc39a62), rgb(0xf5a83a), rgb(0xe8794a)));
        assert_eq!((light.quiet_colour(), light.heading_colour(), light.needs_colour(), light.refusal_colour()), (rgb(0x73573f), rgb(0x6a4429), rgb(0x8f5200), rgb(0xb83c08)));
        let (dark, light) = (Roles::of(Mode::Dark, false), Roles::of(Mode::Light, false));
        assert_eq!((dark.quiet_colour(), dark.heading_colour(), dark.needs_colour(), dark.refusal_colour()), (Color::Indexed(137), Color::Indexed(180), Color::Indexed(215), Color::Indexed(173)));
        assert_eq!((light.quiet_colour(), light.heading_colour(), light.needs_colour(), light.refusal_colour()), (Color::Indexed(95), Color::Indexed(58), Color::Indexed(94), Color::Indexed(130)));
        // With NO_COLOR no role carries a colour, and a heading is still bold and a link still underlined.
        let bare = Roles::of(Mode::Dark, false).without_colour();
        for style in [bare.quiet(), bare.heading(), bare.link(), bare.needs(), bare.refusal(), bare.tone(Tone::Loud), bare.tone(Tone::Muted)] {
            assert_eq!((style.fg, style.bg), (None, None));
        }
        assert!(bare.heading().add_modifier.contains(Modifier::BOLD) && bare.link().add_modifier.contains(Modifier::UNDERLINED) && bare.needs().add_modifier.contains(Modifier::BOLD));
        for roles in [dark, light, Roles::of(Mode::Dark, true), Roles::of(Mode::Light, true)] {
            let tones = [Tone::Plain, Tone::Second, Tone::Muted, Tone::Bold, Tone::Loud, Tone::Tag, Tone::Added, Tone::Removed];
            for style in tones.into_iter().map(|tone| roles.tone(tone)).chain([roles.quiet(), roles.heading(), roles.link(), roles.needs(), roles.refusal(), roles.plain_style()]) {
                assert_eq!(style.bg, None);
                assert!(!style.add_modifier.contains(Modifier::REVERSED));
                assert!((style.add_modifier - Modifier::BOLD - Modifier::UNDERLINED).is_empty());
            }
            assert_eq!(roles.plain_style().fg, None, "plain words are the terminal's own colour");
        }
        assert!(rich(Some("truecolor"), false) && !rich(Some("truecolor"), true) && !rich(None, false));
    }
}
