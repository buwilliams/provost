// The study keeps all changes in the selected Product's local state.
const pvOperationNames = {
  measures: "Measures", "ops-summary": "Summary", "ops-velocity": "Velocity", "ops-pace": "Pace", "ops-estimate": "Estimate",
  delivery: "Delivery", "ops-working": "Working", "ops-main": "Main", "ops-checks": "Release checks",
  "ops-dev": "DEV", "ops-overlay": "Feedback", "ops-production": "Production", "ops-destination": "Destination",
  "ops-delivery": "Delivery settings", "ops-automatic": "Updates to main", "ops-edit-destination": "Edit destination",
  "ops-add-destination": "Add destination",
  variations: "Variations", "ops-compare": "Compare", "ops-variation": "Variation A", "ops-put": "Put on DEV",
  "ops-new-variation": "New variation", "ops-other": "Variation B",
  settings: "Settings", "ops-instructions": "Instructions", "ops-environment": "DEV and secrets",
  "ops-feedback": "Feedback permissions", "ops-budget": "Budget and dates", "ops-spending": "Cost and limits",
  "ops-bills": "Bills", "ops-limits": "Run limits", "ops-profile": "Agent profile", "ops-record": "Product record"
}

function pvOperationsTitle(page) {
  return Object.hasOwn(pvOperationNames, page) ? pvOperationNames[page] : ""
}

function pvOperations(ui) {
  const {page, p, product, nav, group, label, heading, note, fact, pair, act, state, field, form, safe} = ui
  if (!pvOperationsTitle(page)) return ""

  const sample = {
    lantern: {
      time: 38, cost: 20, scope: 50, remaining: 1, earlier: "11m", forecast: "3 days",
      change: "Show matching readers as you type", place: "Reading room", goal: "Finish sharing in under a minute.",
      base: "Search the whole address book.", alternative: "Show recent contacts first.",
      rule: "Use fictional contacts for all sharing tests.", draft: "Let readers scan a friend’s code.",
      feedback: "Two friends named Sam look identical.", check: "Share a book with a second reader."
    },
    grove: {
      time: 4, cost: 3, scope: 0, remaining: 1, earlier: "16m", forecast: "No estimate yet",
      change: "Keep both growers’ edits", place: "Market shed", goal: "Keep each basket accurate offline.",
      base: "Send each change as it happens.", alternative: "Save edits on the phone until it reconnects.",
      rule: "Test changes with two growers on separate devices.", draft: "Send only the count that changed.",
      feedback: "The basket looks empty when I lose signal.", check: "Edit a basket on two phones."
    },
    folio: {
      time: 92, cost: 18, scope: 100, remaining: 0, earlier: "9m", forecast: "Complete",
      change: "Keep captions with artwork", place: "Gallery desk", goal: "Fit both paper sizes.",
      base: "Set each caption below the image.", alternative: "Put the caption in the margin.",
      rule: "Check both A4 and US Letter proofs.", draft: "Give each work a full page.",
      feedback: "The caption sits too close to the trim.", check: "Export the full catalog on US Letter."
    }
  }[product]

  // Example amounts use a $100 budget so the cost share reads directly.
  const planned = 100
  const main = state["ops-promote"] ? "a62c981" : "7ec0f80"
  const promoted = main === "a62c981"
  const chosen = state["ops-choose"] && !state["ops-undo"]
  const onDev = state["ops-publish"] && !state["ops-remove-dev"]
  const deleted = state["ops-forget"]
  const automatic = state["ops-enable"] && !state["ops-disable"]
  const details = (...rows) => group(rows.map(row => pair(row)).join(""))
  const links = (...rows) => group(rows.map(([key, text, subtitle]) =>
    nav(key, text || pvOperationsTitle(key), "", "", subtitle || "")).join(""))
  const title = heading(pvOperationsTitle(page))
  const save = (key, text, required = ["ops-" + key]) =>
    form("ops-saved-" + key, text, "Save draft", text + " saved in this study.", required)
  const settings = () => nav("ops-delivery", "Delivery settings")
  const value = (id, fallback) => safe(String(state[id] || "").trim() || fallback)
  const destination = state["ops-saved-destination"] ? value("ops-service", sample.place) : sample.place
  const second = state["ops-saved-add"]
  const direction = p.velocity.startsWith("−") ? "Ahead of plan" : "Behind plan"
  const comparison = value("ops-new", sample.draft)

  switch (page) {
    case "measures":
      return title + links(["ops-velocity", "Velocity", p.velocity + " · " + direction],
        ["ops-pace", "Pace", p.pace + " last loop"], ["ops-estimate", "Estimate", sample.forecast]) +
        links(["ops-summary", "Product summary"], ["report", "Report"])
    case "ops-summary":
      return label(p.name) + heading(p.outcome) + fact(p.event) + details(["Velocity", p.velocity], ["Pace", p.pace]) +
        links(["outcomes", "Outcomes"], ["activity", "Activity"])
    case "ops-velocity":
      return label("Velocity") + heading(p.velocity + " · " + direction) +
        details(["Time used", sample.time + "%"], ["Budget used", sample.cost + "%"],
          ["Scope done", sample.scope + "%"], ["Quality", sample.scope ? "100%" : "Unmeasured"]) +
        note("Compare the larger share of time or budget used with the share of work that passed its checks.") +
        links(["releases", "By Release"], ["ops-spending"])
    case "ops-pace":
      return label("Last loop") + heading(p.pace) +
        details(["Previous loop", sample.earlier], ["Standard", state["ops-saved-loop"] ? value("ops-loop", "10") + "m" : "10m"], ["Features left", String(sample.remaining)]) +
        note("The clock runs from starting work to landing it. Time waiting for you is excluded.") +
        links(["runs", "Review Runs"], ["ops-instructions", "Change the standard"])
    case "ops-estimate":
      return label("Estimated time left") + heading(sample.forecast) +
        details(["Features left", String(sample.remaining)], ["Completed in 3 days", product === "grove" ? "0" : "1"]) +
        note(product === "grove" ? "There are no recent completions to project from." :
          sample.remaining ? "At the current rate, the last Feature takes three more days." :
          "The last Feature passed its checks. Review the Outcome separately.") +
        links(["features", "Features"], ["outcomes", "Outcomes"])

    case "delivery":
      return title + links(["ops-working", "Working", sample.change], ["ops-main", "Main", promoted ? "Up to date" : "Update ready"],
        ["ops-dev", "DEV", "Preview available"], ["ops-production", "Production", second ? value("ops-extra", "Second location") : state["ops-drop-destination"] ? "No destination" : destination]) +
        group(settings())
    case "ops-working":
      return label("Working branch") + heading(sample.change) + details(["Commit", "a62c981"], ["Local edits", "None"]) +
        links(["features", "Features"], ["runs", "Runs", p.stamp], ["ops-checks"])
    case "ops-main":
      return title + details(["Current commit", main], ["Checked commit", "a62c981"]) +
        note(sample.change) + links(["ops-checks"], ["activity", "Recent changes"], ["variations"]) +
        (promoted ? fact("Main is up to date.") : act("ops-promote", "Update main", "Advance main to a62c981. External automation may run on push. Production deployment is separate.", "Update main", "Main now points to a62c981 in this study."))
    case "ops-checks":
      return label("Commit a62c981") + title +
        details(["Build", "Passed"], ["Full suite", "Passed"], ["Release checks", "Passed"]) +
        note("These checks cover the working commit. The Outcome has its own evidence.") +
        links(["outcomes", "Review the Outcome"], ["releases", "Release requirements"], ["docs", "Check definitions"])
    case "ops-dev":
      return title + details(["Serving", "a62c981"], ["Health", "Responding"]) +
        links(["ops-overlay", "Feedback walkthrough", sample.check], ["variations", "Other versions"],
          ["ops-environment", "DEV address"], ["machines", "Machines"])
    case "ops-overlay":
      return label("DEV walkthrough") + heading(sample.check) + fact("“" + sample.feedback + "”") +
        field("ops-walkthrough", "Note for this screen", "What did you notice?") +
        form("ops-note", "Feedback", "Save note", "Note saved in this study.", ["ops-walkthrough"]) +
        links(["requests", "Discuss with Agent"], ["ops-feedback"])
    case "ops-production":
      return title + (state["ops-drop-destination"] ? (second ? "" : note("Add a destination to track a running version.")) :
        links(["ops-destination", destination, promoted ? "Behind main" : "Healthy"])) +
        (second ? nav("ops-add-destination", value("ops-extra", "Second location"), "", "", "Unconfirmed") : "") + group(settings())
    case "ops-destination":
      return label("Production") + heading(destination) +
        details(["Intended", main], ["Observed", "7ec0f80"], ["Health", "Healthy"]) +
        note(sample.check) + links(["ops-edit-destination"], ["ops-main", "View main"])
    case "ops-delivery":
      return title + links(["ops-automatic", "Updates to main", automatic ? "Automatic" : "Approval required"]) +
        group(label("Production") + (!state["ops-drop-destination"] ? nav("ops-edit-destination", destination) : "") +
          nav("ops-add-destination", second ? value("ops-extra", "Second location") : "Add destination", second ? "" : "add")) +
        nav("requests", "Ask the Agent")
    case "ops-automatic":
      return title + note("Automatic updates advance main after checks pass on the exact working commit.") +
        (automatic ? act("ops-disable", "Turn off automatic updates", "You’ll approve each update to main.", "Turn off", "Approval required in this study.") :
          state["ops-disable"] ? fact("Approval required.") :
          act("ops-enable", "Enable automatic updates", "Check what happens when a push to main triggers external automation.", "Enable", "Automatic updates enabled in this study."))
    case "ops-add-destination":
    case "ops-edit-destination": {
      const editing = page === "ops-edit-destination"
      const key = editing ? "ops-service" : "ops-extra"
      if (editing && state["ops-drop-destination"]) return title + note("This destination was removed.")
      return (!editing && second ? heading("Edit destination") : title) +
        field(key, "Name", editing ? sample.place : "Second location") +
        field(key + "-commit", "Version", "Leave blank to follow main") +
        field(key + "-test", "Verification", sample.check) +
        field(key + "-url", "Status URL", "Optional · no credentials") +
        note("Use a full commit to pin a version. Saving does not deploy.") +
        save(editing ? "destination" : "add", "Destination", [key]) +
        (editing ? group(act("ops-drop-destination", "Delete destination", "Stop tracking this service. The running service stays in place.", "Delete", "Tracking removed in this study.")) : "")
    }

    case "variations":
      return title + group(nav("ops-compare", "Compare lines", "features") +
        (deleted ? "" : nav("ops-variation", "Variation A", "", "", chosen ? "Current main" : sample.alternative)) +
        (state["ops-saved-variation"] ? nav("ops-other", "Variation B", "", "", comparison) : "")) +
        (state["ops-saved-variation"] ? "" : nav("ops-new-variation", "New variation", "add"))
    case "ops-compare":
      return label(p.name) + heading(sample.goal) + group(label(chosen ? "Earlier main" : "Main") + note(sample.base)) +
        (deleted ? "" : group(label(chosen ? "Variation A · Main" : "Variation A") + note(sample.alternative) + nav("ops-variation", "Review A"))) +
        (state["ops-saved-variation"] ? nav("ops-other", "Variation B", "", "", comparison) : "")
    case "ops-variation":
      if (deleted) return title + note("This variation was deleted. Its history remains.")
      return label(chosen ? "Main" : p.name) + title + note(sample.alternative) +
        group(onDev ? act("ops-remove-dev", "Take off DEV", "Keep the work and stop the preview environment.", "Take off DEV", "Preview stopped in this study.") :
          state["ops-remove-dev"] ? note("Off DEV") : nav("ops-put", "Put on DEV")) +
        (chosen ? act("ops-undo", "Undo choice", "Restore the previous Product line as main.", "Restore main", "Previous main restored in this study.") :
          group((state["ops-undo"] ? note("Earlier main restored.") : act("ops-choose", "Choose as main", "This Product variation becomes main immediately. The previous line is kept separately.", "Choose A", "A is main in this study.")) +
          act("ops-forget", "Delete variation", "Remove A and its working files permanently. Its history and spending stay on record.", "Delete A", "Variation deleted in this study.")))
    case "ops-put":
      return label("Variation A") + title + details(["Size", "Small"], ["Hosting", "$6 per month"]) +
        act("ops-publish", "Review hosting", "Opening this preview would incur hosting costs until you take it off DEV.", "Put on DEV", "Preview simulated. No hosting was started.")
    case "ops-new-variation":
      return title + note("Start from the current main line of " + p.name + ".") +
        field("ops-new", "What should be different?", sample.draft) +
        form("ops-saved-variation", "Variation B", "Create variation", "B added to this study.", ["ops-new"]) +
        (state["ops-saved-variation"] ? nav("ops-other", "View variation B") : "")
    case "ops-other":
      return title + note(comparison) + fact("Draft · No checks yet") + nav("ops-compare", "Compare lines")

    case "settings":
      return title + links(["ops-instructions", "Standing instructions"], ["docs", "Documents"], ["ops-budget"], ["ops-delivery"]) +
        links(["ops-profile"], ["ops-spending"], ["ops-feedback"], ["ops-environment"]) +
        group(nav("ops-record", "Product record"))
    case "ops-instructions":
      return title + (state["ops-lift"] ? label("Lifted") : label("Active")) + note(sample.rule) +
        (!state["ops-lift"] ? act("ops-lift", "Lift instruction", "Future work will no longer follow this instruction.", "Lift", "Instruction lifted in this study.") : "") +
        nav("requests", "Add with Agent") +
        group(field("ops-loop", "Pace standard in minutes", "10") + save("loop", "Pace standard"))
    case "ops-environment":
      return title + field("ops-address", "DEV address", "https://" + product + ".example.test") +
        save("address", "DEV address") + group(label("Secrets given") + note("No secrets supplied. Only names appear here.")) +
        nav("ops-feedback", "Overlay feedback")
    case "ops-feedback":
      return title + note("Feedback saves to Sources. Automatic analysis and implementation use agent credits.") +
        (state["ops-implement"] ? fact("Automatic implementation enabled for clear requests.") :
          state["ops-analyze"] ? fact("Automatic analysis enabled.") +
          act("ops-implement", "Allow implementation", "Clear requests can start work on this line under existing work controls. Uncertain requests stay in review.", "Allow", "Permission changed in this study.") :
          fact("Save only") + act("ops-analyze", "Allow analysis", "Group nearby notes and suggest changes automatically. Implementation still requires review.", "Allow", "Permission changed in this study.")) +
        group(nav("ops-overlay", "Review walkthrough"))
    case "ops-budget":
      return title + details(["Current budget", "$" + planned], ["Remaining", "$" + (planned - sample.cost)]) +
        (state.draftBudget ? pair(["Draft budget", "$" + safe(state.draftBudget)]) : "") +
        field("ops-cap", "Product budget in dollars", String(planned)) +
        field("ops-due", "Due date", "YYYY-MM-DD") + save("cap", "Budget and dates") +
        links(["releases", "Release budgets"], ["ops-spending"])
    case "ops-spending":
      return title + details(["Spent", "$" + sample.cost], ["Remaining", "$" + (planned - sample.cost)]) +
        links(["ops-bills", "Bills", "Record a bill or review spending"], ["ops-budget"], ["ops-limits"], ["ops-profile", "Payment"])
    case "ops-bills":
      return title + details(["Hosting", "$" + sample.cost], ["Model", "$0"]) +
        field("ops-bill", "Bill item and cost", "Hosting · $12") + field("ops-asof", "As of", "YYYY-MM-DD") +
        form("ops-saved-bill", "Bill", "Record bill", "Sample bill recorded in this study.", ["ops-bill", "ops-asof"])
    case "ops-limits":
      return title + field("ops-allowance", "Unattended spending in dollars", "25") +
        field("ops-stall", "Minutes of silence before a stall", "15") + save("limits", "Run limits", ["ops-allowance", "ops-stall"]) +
        group(act("ops-unlimited", "Remove spending limit", "Work could continue without a limit on spending while you’re away.", "Remove limit", "Limit removed in this study."))
    case "ops-profile":
      return title + note("New sessions use the selected profile. A resumed session keeps its original agent.") +
        links(["profiles", "Agent profiles"], ["requests", "Ask about agent settings"]) +
        group(label("Payment") + (state["ops-metered"] ? note("Usage based") :
          note("Subscription") + act("ops-metered", "Change payment", "Count reported usage costs for this Product. This does not change your provider account.", "Use reported costs", "Usage costs selected in this study.")))
    case "ops-record":
      return label(p.name) + title + links(["activity", "History"], ["machines", "Machines"], ["tokens", "Access tokens"]) +
        group(field("ops-remote", "Remote repository", "Git address") + save("remote", "Repository")) +
        group(act("ops-delete", "Delete Product", "Remove " + p.name + " and its local work. The remote repository stays in place. A live deletion would require the exact Product name.", "Simulate deletion", "Deletion reviewed. Sample data is unchanged."))
    default:
      return ""
  }
}
