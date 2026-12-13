//! The only portfolio-wide stop. Opening this screen reads the portfolio and changes nothing.
use super::{Ask, Cx, Effect, Item, Page, Press, Screen, Tab};
use crate::client::Refusal;
use crate::json::J;
use crate::place::Place;
use serde_json::{Value, json};

const TITLE: &str = "Emergency stop";
const WARNING: &str = "Stop every Product, including idle Products? This ends all Runs and coding sessions. Resume each Product separately. DEV stays up and can still cost money.";
const STOP: &str = "emergency-stop:confirm";

#[derive(Default)]
struct EmergencyStop {
    busy: bool,
    result: Option<String>,
    refusal: Option<String>,
}

pub fn page(_place: &Place) -> Box<dyn Page> {
    Box::<EmergencyStop>::default()
}

impl Page for EmergencyStop {
    fn read(&self, _place: &Place) -> Vec<Ask> {
        vec![Ask::of("place")]
    }

    fn screen(&self, _cx: &Cx, sub: &str) -> Option<Screen> {
        if !sub.is_empty() {
            return None;
        }
        let mut screen = if let Some(result) = &self.result {
            Screen::menu(TITLE, vec![Item::new("Back to Products").go("/")])
                .say(result.as_str())
                .tab(Tab::No)
        } else if self.busy {
            Screen::menu(TITLE, Vec::new()).say("Stopping work on every Product…").tab(Tab::No)
        } else {
            Screen::confirm(TITLE, WARNING, Press::act("Stop every Product", STOP))
        };
        screen.refusal = self.refusal.clone();
        Some(screen)
    }

    fn press(&mut self, act: &str, _cx: &Cx) -> Vec<Effect> {
        if act != STOP || self.busy || self.result.is_some() {
            return Vec::new();
        }
        self.busy = true;
        self.refusal = None;
        vec![Effect::Change { tag: STOP.to_owned(), name: "halt".to_owned(), body: json!({}) }]
    }

    fn answered(&mut self, tag: &str, answer: Result<Value, Refusal>, _cx: &Cx) -> Vec<Effect> {
        if tag == STOP {
            self.busy = false;
            match answer {
                Ok(answer) => {
                    let runs = answer.list("halted").len();
                    let sessions = answer.list("terminals").len();
                    let devs = answer.i("devs_left_up");
                    let mut result = format!("Work stopped. Runs stopped · {runs}. Coding sessions closed · {sessions}. Resume each Product separately.");
                    if devs > 0 {
                        result.push_str(&format!(" DEV environments still running · {devs}."));
                    }
                    self.result = Some(result);
                }
                Err(refusal) => self.refusal = Some(format!("Some work may have stopped. Check your Products before retrying. {}", refusal.message)),
            }
        }
        Vec::new()
    }
}
