//! The pages inside the program, through the real routers. In a release
//! build (RELEASE_ASSET set when this was built, with `hud/dist` built
//! first) every address of the HUD answers from the table and no folder is
//! read; in any other build there is no table and those addresses find
//! nothing. A folder named to the program is served in either.

use provost_front::{Front, Settings, SystemNow};
use provost_rest::Rest;
use std::path::Path;
use std::sync::Arc;

struct Served {
    origin: String,
    front: Arc<Front>,
    agent: ureq::Agent,
    stop: tokio::sync::watch::Sender<bool>,
    runtime: Option<tokio::runtime::Runtime>,
    _scratch: tempfile::TempDir,
}

struct Got {
    status: u16,
    kind: String,
    cache: String,
    body: Vec<u8>,
}

/// A scratch Provost whose pages are the folder given, or else the ones inside the program.
fn served(folder: Option<&Path>) -> Served {
    let scratch = tempfile::tempdir().expect("a scratch folder");
    let listener = std::net::TcpListener::bind("127.0.0.1:0").expect("a free port");
    listener.set_nonblocking(true).unwrap();
    let port = listener.local_addr().unwrap().port();
    let origin = format!("http://127.0.0.1:{port}");
    let mut settings = Settings::in_home(&scratch.path().join("home"));
    settings.port = port;
    settings.origin = origin.clone();
    let front = Arc::new(Front::open(settings, Arc::new(SystemNow)).expect("the front door opens"));
    let rest = match folder {
        Some(folder) => Rest::new(front.clone(), folder),
        None => Rest::inside(front.clone()),
    };
    let runtime = tokio::runtime::Builder::new_multi_thread().worker_threads(2).enable_all().build().unwrap();
    let (stop, mut stopping) = tokio::sync::watch::channel(false);
    runtime.spawn(async move {
        let listener = tokio::net::TcpListener::from_std(listener).expect("the listener");
        provost_rest::serve(listener, rest.saying(|_| {}), async move {
            let _stop_or_gone = stopping.wait_for(|stopping| *stopping).await;
        })
        .await
        .expect("the server runs");
    });
    let agent: ureq::Agent = ureq::Agent::config_builder().max_redirects(0).http_status_as_error(false).max_idle_connections(0).build().into();
    Served { origin, front, agent, stop, runtime: Some(runtime), _scratch: scratch }
}

impl Served {
    fn get(&self, path: &str, cookie: Option<&str>) -> Got {
        let mut request = self.agent.get(format!("{}{path}", self.origin));
        if let Some(cookie) = cookie {
            request = request.header("cookie", cookie);
        }
        let mut response = request.call().expect("the kernel answers");
        let header = |name: &str| response.headers().get(name).and_then(|value| value.to_str().ok()).unwrap_or_default().to_owned();
        let (status, kind, cache) = (response.status().as_u16(), header("content-type"), header("cache-control"));
        Got { status, kind, cache, body: response.body_mut().read_to_vec().expect("the body reads") }
    }

    /// Sets the password with the setup code and gives the session's cookie.
    fn signed_in(&self) -> String {
        let code = self.front.setup_code().unwrap();
        let done = self
            .agent
            .post(format!("{}/setup", self.origin))
            .header("origin", &self.origin)
            .header("content-type", "application/x-www-form-urlencoded")
            .send(format!("code={code}&password=a+made-up+password&again=a+made-up+password"))
            .expect("the kernel answers");
        let set = done.headers().get("set-cookie").expect("the answer sets a cookie").to_str().unwrap();
        set.split(';').next().unwrap().to_owned()
    }
}

impl Drop for Served {
    fn drop(&mut self) {
        let _nobody_waits = self.stop.send(true);
        if let Some(runtime) = self.runtime.take() {
            runtime.shutdown_timeout(std::time::Duration::from_secs(2));
        }
    }
}

/// The folder a release build takes its pages from.
fn dist() -> std::path::PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../hud/dist")
}

#[test]
fn a_release_build_serves_every_page_from_inside_itself_and_any_other_build_has_none() {
    let kernel = served(None);
    let cookie = kernel.signed_in();
    let pages: [(&str, &str, &str); 7] = [
        ("/", "index.html", "text/html; charset=utf-8"),
        ("/signin", "signin.html", "text/html; charset=utf-8"),
        ("/setup", "setup.html", "text/html; charset=utf-8"),
        ("/window", "window.html", "text/html; charset=utf-8"),
        ("/public/sign.css", "public/sign.css", "text/css"),
        ("/public/sign.js", "public/sign.js", "text/javascript"),
        ("/dev/provost.js", "dev/provost.js", "text/javascript"),
    ];
    if !provost_rest::pages_inside() {
        // No table: nothing is found, and nothing of a folder is read in its place.
        for (address, _, _) in pages {
            assert_eq!(kernel.get(address, Some(&cookie)).status, 404, "{address}");
        }
        assert_eq!(kernel.get("/assets/app.js", Some(&cookie)).status, 404);
        return;
    }
    for (address, file, kind) in pages {
        let got = kernel.get(address, Some(&cookie));
        assert_eq!(got.status, 200, "{address}");
        assert_eq!(got.kind, kind, "{address}");
        assert_eq!(got.cache, "no-cache", "{address}");
        assert_eq!(got.body, std::fs::read(dist().join(file)).unwrap(), "{address}");
    }
    // A stale or mistyped address of his answers the one page, as it does from a folder.
    let stale = kernel.get("/p/no-such-place/", Some(&cookie));
    assert_eq!((stale.status, stale.body), (200, std::fs::read(dist().join("index.html")).unwrap()));
    // Every built asset, with no cookie, kept for good.
    let mut assets = 0;
    for entry in std::fs::read_dir(dist().join("assets")).unwrap() {
        let name = entry.unwrap().file_name().into_string().unwrap();
        let got = kernel.get(&format!("/assets/{name}"), None);
        assert_eq!(got.status, 200, "{name}");
        assert_eq!(got.cache, "public, max-age=31536000, immutable", "{name}");
        let kind = match name.rsplit_once('.').unwrap().1 {
            "js" => "text/javascript",
            "css" => "text/css",
            "svg" => "image/svg+xml",
            other => panic!("{name}: a built asset of kind {other}"),
        };
        assert_eq!(got.kind, kind, "{name}");
        assert_eq!(got.body, std::fs::read(dist().join("assets").join(&name)).unwrap(), "{name}");
        assets += 1;
    }
    assert!(assets > 0, "the build has assets");
    // What is not an asset is not reached through /assets, and is not kept.
    for outside in ["/assets/%2e%2e/index.html", "/assets/..%2Findex.html", "/assets/none.js", "/assets/"] {
        let got = kernel.get(outside, Some(&cookie));
        assert_eq!(got.status, 404, "{outside}");
        assert_eq!(got.cache, "no-store", "{outside}");
    }
}

#[test]
fn a_folder_named_to_the_program_is_served_whatever_is_inside_it() {
    let folder = tempfile::tempdir().unwrap();
    std::fs::create_dir_all(folder.path().join("assets")).unwrap();
    std::fs::write(folder.path().join("index.html"), "<!doctype html><title>a made-up HUD in a folder</title>").unwrap();
    std::fs::write(folder.path().join("assets/app.js"), "export const made = \"up\";").unwrap();
    let kernel = served(Some(folder.path()));
    let cookie = kernel.signed_in();
    let index = kernel.get("/", Some(&cookie));
    assert_eq!(index.status, 200);
    assert!(index.kind.starts_with("text/html"), "{}", index.kind);
    assert_eq!(index.cache, "no-cache");
    assert_eq!(index.body, b"<!doctype html><title>a made-up HUD in a folder</title>");
    let asset = kernel.get("/assets/app.js", None);
    assert_eq!((asset.status, asset.body), (200, b"export const made = \"up\";".to_vec()));
    assert!(asset.kind.contains("javascript"), "{}", asset.kind);
    assert_eq!(asset.cache, "public, max-age=31536000, immutable");
}
