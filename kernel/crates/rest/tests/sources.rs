mod support;
use serde_json::json;
use support::*;

#[test]
fn signed_original_is_range_readable_and_active_content_downloads_only() {
    let app = kernel();
    let owner = app.set_up();
    let token = app.token(&owner, &app.product(&owner, "River"));
    let saved = app
        .his(&owner, "/api/source", json!({"action":"upload","name":"demo.webm","size":6,"offset":0,"data":"YWJjZGVm"}))
        .json();
    let path = saved["source"]["href"].as_str().unwrap();
    assert_eq!(app.get(path, &[]).status, 401);
    assert_eq!(app.agents_read(&token, path).status, 403);
    let part = app.get(path, &[("cookie", &owner), ("sec-fetch-site", "same-origin"), ("range", "bytes=1-3")]);
    assert_eq!(part.status, 206);
    assert_eq!(part.header("content-type"), Some("video/webm"));
    assert_eq!(part.header("cache-control"), Some("private, no-store"));
    assert_eq!(part.body, "bcd");
    let saved = app
        .his(&owner, "/api/source", json!({"action":"add","name":"app.html","text":"<script>alert(1)</script>"}))
        .json();
    let response = app.his_read(&owner, saved["source"]["href"].as_str().unwrap());
    assert_eq!(response.header("content-type"), Some("application/octet-stream"));
    assert!(response.header("content-disposition").unwrap().starts_with("attachment"));
    assert_eq!(response.header("x-content-type-options"), Some("nosniff"));
}
