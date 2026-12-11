//! The kernel's answers are read as they come, as JSON: the shapes are the contract `hud/src/api.ts` writes down.
//! These are the few short ways every page takes a field out of one. A field that is not there reads as empty,
//! nothing or zero, so a page never stops on an answer of an older kernel.

use serde_json::Value;

static NOTHING: Value = Value::Null;

pub trait J {
    /// A field; null where there is none.
    fn at(&self, key: &str) -> &Value;
    /// A text field; empty where there is none.
    fn s(&self, key: &str) -> &str;
    /// A text field that may be null.
    fn text(&self, key: &str) -> Option<&str>;
    /// A whole number; 0 where there is none.
    fn i(&self, key: &str) -> i64;
    /// A whole number that may be null.
    fn whole(&self, key: &str) -> Option<i64>;
    /// A number; 0 where there is none.
    fn n(&self, key: &str) -> f64;
    /// A number that may be null.
    fn number(&self, key: &str) -> Option<f64>;
    /// True only where the field is true.
    fn b(&self, key: &str) -> bool;
    /// A list; empty where there is none.
    fn list(&self, key: &str) -> &[Value];
    /// True where the field is there and not null.
    fn has(&self, key: &str) -> bool;
}

impl J for Value {
    fn at(&self, key: &str) -> &Value {
        self.get(key).unwrap_or(&NOTHING)
    }

    fn s(&self, key: &str) -> &str {
        self.at(key).as_str().unwrap_or_default()
    }

    fn text(&self, key: &str) -> Option<&str> {
        self.at(key).as_str()
    }

    fn i(&self, key: &str) -> i64 {
        self.whole(key).unwrap_or(0)
    }

    fn whole(&self, key: &str) -> Option<i64> {
        let found = self.at(key);
        // A whole number the kernel wrote with a fraction of zero is still whole.
        found.as_i64().or_else(|| found.as_f64().filter(|number| number.fract() == 0.0).map(|number| number as i64))
    }

    fn n(&self, key: &str) -> f64 {
        self.number(key).unwrap_or(0.0)
    }

    fn number(&self, key: &str) -> Option<f64> {
        self.at(key).as_f64()
    }

    fn b(&self, key: &str) -> bool {
        self.at(key).as_bool().unwrap_or(false)
    }

    fn list(&self, key: &str) -> &[Value] {
        self.at(key).as_array().map_or(&[], Vec::as_slice)
    }

    fn has(&self, key: &str) -> bool {
        !self.at(key).is_null()
    }
}
