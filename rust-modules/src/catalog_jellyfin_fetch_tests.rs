// SPDX-License-Identifier: AGPL-3.0-or-later
//! The Jellyfin Home projection's shelf set (issue #44): the Next Up shelf — the next unseen
//! episode of every started series — leads the shelves, ahead of the per-view Recently Added
//! rows, and a failed NextUp must not take the source down with it.


use super::*;

use crate::jellyfin::MockServer;

const AUTH_OK: &str = r#"{"User":{"Id":"u-1","Name":"demo"},"AccessToken":"tok-1","ServerId":"srv-1","SessionInfo":null}"#;
const EPISODE: &str = r#"{"Id":"ep9","Name":"The Next One","Type":"Episode","SeriesId":"series9","SeriesName":"The Show","ParentIndexNumber":1,"IndexNumber":9,"ImageTags":{"Primary":"etag"},"BackdropImageTags":[],"UserData":{"Played":false,"PlayCount":0,"PlaybackPositionTicks":0}}"#;
const MOVIE: &str = r#"{"Id":"m1","Name":"A Film","Type":"Movie","ImageTags":{"Primary":"etag"},"BackdropImageTags":[],"UserData":{"Played":false,"PlayCount":0,"PlaybackPositionTicks":0}}"#;

fn installed_client(port: u16) -> &'static crate::jellyfin::JfClient {
    let client = crate::jellyfin::JfClient::new(
        crate::origin::Origin::http("127.0.0.1", port as i32),
        "dev-1".into(),
    );
    client.authenticate_by_name("demo", "").unwrap();
    crate::jellyfin::install(client);
    crate::jellyfin::client().expect("installed above")
}

#[test]
fn next_up_leads_the_shelves_and_a_failed_nextup_kills_nothing() {
    let _guard = crate::testlock::serial();
    // Auth, Resume (empty), NextUp (one episode), Views (one movies view), Latest (one movie).
    let server = MockServer::start(vec![
        (200, AUTH_OK.into()),
        (200, r#"{"Items":[],"TotalRecordCount":0}"#.into()),
        (200, format!(r#"{{"Items":[{EPISODE}],"TotalRecordCount":1}}"#)),
        (200, r#"{"Items":[{"Id":"v1","Name":"Movies","CollectionType":"movies"}]}"#.into()),
        (200, format!(r#"{{"Items":[{MOVIE}],"TotalRecordCount":1}}"#)),
    ]);
    let c = installed_client(server.port);
    let build = fetch_source_jellyfin(c, ServerId::from_raw(0)).expect("Resume answered");
    crate::jellyfin::uninstall();
    let requests = server.finish();

    assert!(build.cw.is_empty());
    assert_eq!(build.shelves.len(), 2, "Next Up plus the view's Latest");
    assert_eq!(build.shelves[0].hub_id, "jf.nextup");
    assert_eq!(build.shelves[0].items[0].rk, "ep9");
    assert!(build.shelves[1].hub_id.starts_with("jf.latest."));
    let nextup_req = requests
        .iter()
        .find(|r| r.contains("/Shows/NextUp?"))
        .expect("a NextUp request happened");
    assert!(!nextup_req.contains("SeriesId="), "the shelf asks for EVERY series: {nextup_req}");
}

#[test]
fn a_failed_nextup_fails_the_shelf_not_the_source() {
    let _guard = crate::testlock::serial();
    // Auth, Resume (empty), NextUp (HTTP 500), Views (one movies view), Latest (one movie).
    let server = MockServer::start(vec![
        (200, AUTH_OK.into()),
        (200, r#"{"Items":[],"TotalRecordCount":0}"#.into()),
        (500, "{}".into()),
        (200, r#"{"Items":[{"Id":"v1","Name":"Movies","CollectionType":"movies"}]}"#.into()),
        (200, format!(r#"{{"Items":[{MOVIE}],"TotalRecordCount":1}}"#)),
    ]);
    let c = installed_client(server.port);
    let build = fetch_source_jellyfin(c, ServerId::from_raw(0)).expect("Resume answered");
    crate::jellyfin::uninstall();
    server.finish();

    let mut src = Src::new(ServerId::from_raw(0), String::new());
    landed_ok(&mut src, build);
    let shelves = &src.last.as_ref().unwrap().shelves;
    assert_eq!(shelves.len(), 1, "with nothing to keep, only the Latest shelf is there");
    assert!(shelves[0].hub_id.starts_with("jf.latest."));
}

/// One Home fetch against a server that answers Next Up, then one library's Latest, as told.
fn fetch(next_up: (i32, String), latest: (i32, String)) -> SourceBuild {
    let server = MockServer::start(vec![
        (200, AUTH_OK.into()),
        (200, r#"{"Items":[],"TotalRecordCount":0}"#.into()),
        next_up,
        (200, r#"{"Items":[{"Id":"v1","Name":"Movies","CollectionType":"movies"}]}"#.into()),
        latest,
    ]);
    let c = installed_client(server.port);
    let build = fetch_source_jellyfin(c, ServerId::from_raw(0)).expect("Resume answered");
    crate::jellyfin::uninstall();
    server.finish();
    build
}

#[test]
fn a_row_whose_request_failed_keeps_what_it_last_had_and_an_empty_answer_removes_it() {
    let _guard = crate::testlock::serial();
    let one = |item: &str| (200, format!(r#"{{"Items":[{item}],"TotalRecordCount":1}}"#));
    let none = || (200, r#"{"Items":[],"TotalRecordCount":0}"#.to_string());
    let failed = || (500, "{}".to_string());
    let mut src = Src::new(ServerId::from_raw(0), String::new());
    let rows = |src: &Src| -> Vec<(String, String)> {
        src.last.as_ref().unwrap().shelves.iter()
            .map(|s| (s.hub_id.clone(), s.items[0].rk.clone())).collect()
    };
    let both = vec![("jf.nextup".into(), "ep9".into()), ("jf.latest.v1".into(), "m1".into())];

    landed_ok(&mut src, fetch(one(EPISODE), one(MOVIE)));
    assert_eq!(rows(&src), both);
    landed_ok(&mut src, fetch(failed(), one(MOVIE)));
    assert_eq!(rows(&src), both, "Next Up keeps its row, and its place in front");
    landed_ok(&mut src, fetch(one(EPISODE), failed()));
    assert_eq!(rows(&src), both, "so does a library's Recently Added");
    landed_ok(&mut src, fetch(failed(), failed()));
    assert_eq!(rows(&src), both, "and a kept row can be kept again");
    landed_ok(&mut src, fetch(none(), one(MOVIE)));
    assert_eq!(rows(&src), both[1..], "a server that answered with nothing removes the row");
}
