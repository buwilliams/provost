use crate::json::J;
use serde_json::Value;

/// Under the setting, on Configure.
pub const TAKES_HOLD: &str = "Changes apply to new sessions. Open sessions keep their agent and model.";

/// The tool's name as it is shown, where the kernel names one.
pub fn shown(frame: &Value) -> Option<&str> {
    frame.at("agent").text("shown").filter(|shown| !shown.is_empty())
}

/// Beside a cost that is such an estimate, on the page of its run: whose tokens it is worked from.
pub fn estimate_words(row: &Value) -> String {
    format!(" (an estimate from the tokens {} reported, not your bill)", shown(row).unwrap_or("the tool"))
}

/// A cost of a tool whose cost is an estimate worked from the tokens it reports: "about $0.42".
pub fn about(figure: &str, cost_about: bool) -> String {
    if cost_about { format!("about {figure}") } else { figure.to_owned() }
}

/// Whether the cost of a run is such an estimate: by the tool its row names.
pub fn cost_about(row: &Value) -> bool {
    row.at("agent").b("cost_about")
}
