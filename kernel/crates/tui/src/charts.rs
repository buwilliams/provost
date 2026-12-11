//! The small drawings, as plain marks: `hud/src/parts/charts.tsx` draws them as SVG; a terminal has a line of
//! `=` from a `|`, with the figure beside it, written by the page. Nothing is painted, and nothing is worked
//! out here but how many marks a figure is.
//!
//! ```text
//! 03-18      ===|          −0.100
//! 03-19         |========  +0.305
//!
//! LOOP-3  ===========:==== 80 min
//! ```

use crate::json::J;
use serde_json::Value;

/// The most points drawn: the newest.
const MOST: usize = 14;
/// The marks each side of the line of zero.
pub const HALF: usize = 8;
/// The marks of a loop's whole width.
pub const LOOP_CELLS: usize = 16;

/// One point of Velocity as marks from the line of zero (on plan): below zero (ahead) to the left of `|`,
/// above it (behind) to the right, as long as the point is to `most`, the largest of the points drawn. Any
/// figure but zero has at least one mark.
pub fn trend_marks(value: f64, most: f64) -> String {
    let cells = if value == 0.0 || most <= 0.0 { 0 } else { (((value.abs() / most) * HALF as f64 + 0.5).floor() as usize).clamp(1, HALF) };
    let marks = "=".repeat(cells);
    if value < 0.0 { format!("{marks:>HALF$}|{:HALF$}", "") } else { format!("{:HALF$}|{marks:<HALF$}", "") }
}

/// The column of `trend_marks` the line of zero stands in: the page writes `0` under it.
pub const ZERO_AT: usize = HALF;

/// The newest points of Velocity, oldest first, and the largest among them: what `trend_marks` is drawn to.
pub fn trend_shown(points: &[Value]) -> (&[Value], f64) {
    let shown = &points[points.len().saturating_sub(MOST)..];
    (shown, shown.iter().map(|point| point.n("value").abs()).fold(0.0, f64::max))
}

/// A loop's minutes as marks against his standard: the whole width is the longest loop or the standard,
/// whichever is more, and `:` stands where the standard is, inside the marks of a loop that went over it.
pub fn loop_marks(minutes: f64, standard: f64, most: f64) -> String {
    let most = if most <= 0.0 { 1.0 } else { most };
    let cell = |value: f64| (((value / most) * LOOP_CELLS as f64 + 0.5).floor() as usize).min(LOOP_CELLS);
    let (marks, standard) = (cell(minutes).max(1), standard_at(standard, most));
    (0..LOOP_CELLS).map(|at| if at == standard { ':' } else if at < marks { '=' } else { ' ' }).collect()
}

/// The column of `loop_marks` the standard's mark stands in: its figure is written under it.
pub fn standard_at(standard: f64, most: f64) -> usize {
    let most = if most <= 0.0 { 1.0 } else { most };
    (((standard / most) * LOOP_CELLS as f64 + 0.5).floor() as usize).clamp(1, LOOP_CELLS) - 1
}

/// The longest of the loops drawn, or the standard where that is more.
pub fn loops_most(loops: &[Value], standard: f64) -> f64 {
    loops.iter().map(|one| one.n("minutes")).fold(standard, f64::max)
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn a_figure_is_marks_from_zero_or_against_the_standard() {
        assert_eq!(trend_marks(0.5, 1.0), "        |====    ");
        assert_eq!(trend_marks(-1.0, 1.0), "========|        ");
        assert_eq!(trend_marks(0.0, 1.0), "        |        ");
        assert_eq!(trend_marks(0.001, 1.0), "        |=       ");
        assert_eq!(trend_marks(0.5, 1.0).chars().position(|mark| mark == '|'), Some(ZERO_AT));
        let points = [json!({ "value": -0.2 }), json!({ "value": 0.1 })];
        assert_eq!(trend_shown(&points).1, 0.2);
        assert_eq!(loop_marks(30.0, 60.0, 60.0), "========       :");
        assert_eq!(loop_marks(120.0, 60.0, 120.0), "=======:========");
        assert_eq!(loop_marks(0.0, 60.0, 120.0), "=      :        ");
        assert_eq!(loops_most(&[json!({ "minutes": 90.0 })], 60.0), 90.0);
        // The standard's figure is written under its mark.
        assert_eq!(loop_marks(30.0, 60.0, 60.0).chars().position(|mark| mark == ':'), Some(standard_at(60.0, 60.0)));
        assert_eq!(loop_marks(0.0, 60.0, 120.0).chars().position(|mark| mark == ':'), Some(standard_at(60.0, 120.0)));
    }

    #[test]
    fn nothing_is_painted() {
        for drawn in [trend_marks(-0.4, 0.5), trend_marks(0.4, 0.5), loop_marks(80.0, 60.0, 80.0)] {
            assert!(drawn.chars().all(|mark| matches!(mark, '=' | '|' | ':' | ' ')), "{drawn}");
        }
    }
}
