//! Upgrade a stopped installation under its normal exclusive home lock.
//! No server, agent, update check, fetch or push is started here.

use provost_front::{Now, Settings, SystemNow};
use provost_front::model::{kind, Line};
use provost_front::store::{Home, Limits, Own, ProductStore, StoreError};

pub fn run() -> Result<(), String> {
    if std::env::var_os("PROVOST_TOKEN").is_some() {
        return Err("Run migration outside an agent session on the machine that owns the home.".into());
    }
    let settings = Settings::from_env().map_err(|error| error.to_string())?;
    if !settings.home.join("own/own.db").is_file() {
        return Err(format!("No existing Provost home at {}", settings.home.display()));
    }
    for name in ["own", "own/own.db", "own/lock", "repos", "work"] {
        if settings.home.join(name).is_symlink() {
            return Err(format!("Refusing to migrate through a symbolic link at {name}"));
        }
    }
    let home = Home::open(&settings.home).map_err(|error| error.to_string())?;
    let own = Own::open(&home.own_db()).map_err(|error| error.to_string())?;
    let owner = own.provost_name(None).map_err(|error| error.to_string())?;
    let limits = Limits { push_ms: settings.push_seconds as i64 * 1_000, unpushed_max: settings.unpushed_max };
    let products = own.products().map_err(|error| error.to_string())?;
    let mut failed = Vec::new();
    for row in &products {
        // A copied registry may name the original home's absolute paths.
        // Work only on the local repos/<id> inside this locked home.
        let opened = (|| -> Result<_, StoreError> {
            let mut store = ProductStore::open_local(&home, &row.id, &owner, limits, SystemNow.now_ms())?;
            for message in store.take_said() { println!("{}  {}", row.id, message.text); }
            let record = store.record();
            if !record.read_report().doubts.is_empty() || !record.repair()?.is_empty() {
                return Err(StoreError::Doubt("check the Product's journal and document files".into()));
            }
            if !store.is_holder() {
                return Err(StoreError::Invalid("read-only copy. The holder must migrate it, or take over the Product first.".into()));
            }
            let lines = record.copy().product_wide::<Line>(kind::LINE)?;
            let mut documents = 0;
            for line in &lines {
                let docs = record.list_specs(line.value.n)?;
                for doc in &docs {
                    provost_front::store::specs::check_name(&doc.name)?;
                }
                documents += docs.len();
            }
            Ok((lines.len(), documents, record.last_change()))
        })();
        match opened {
            Ok((lines, docs, change)) => println!("{}  {lines} Variations, {docs} documents, verified through change {change}", row.id),
            Err(error) => failed.push(format!("{}  {error}", row.id)),
        }
    }
    if !failed.is_empty() { return Err(failed.join("\n")); }
    println!("Verified {} Products offline.", products.len());
    Ok(())
}
