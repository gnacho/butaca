// SPDX-License-Identifier: AGPL-3.0-or-later
//! A user the server may not convert video for (#775).

use super::*;
use crate::jellyfin::MockServer;

fn refusal(vcodec: &str, video_dp: bool, replies: Vec<(i32, &'static str)>) -> (Option<PlayVerdict>, Vec<String>) {
    let _serial = crate::testlock::serial();
    const AUTH: &str = r#"{"AccessToken":"tok","ServerId":"s","User":{"Id":"u","Name":"t"}}"#;
    let server = MockServer::start([vec![(200, AUTH)], replies].concat());
    let c = crate::jellyfin::client::JfClient::new(
        crate::origin::Origin::http("127.0.0.1", i32::from(server.port)), "dev-1".into());
    c.authenticate_by_name("demo", "").expect("signed in");
    let verdict = video_conversion_refusal(&c, vcodec, video_dp);
    (verdict, server.finish().split_off(1))
}

#[test]
fn a_video_the_tv_cannot_play_is_refused_when_the_user_may_not_convert_it() {
    let off = r#"{"Id":"u","Name":"t","Policy":{"EnableVideoPlaybackTranscoding":false}}"#;
    let (verdict, asked) = refusal("mpeg4", false, vec![(200, off)]);
    assert_eq!(verdict, Some(PlayVerdict::VideoTranscodingOff));
    assert!(asked[0].starts_with("GET /Users/Me "), "{}", asked[0]);
}

#[test]
fn permission_granted_absent_or_unanswered_still_asks_for_the_conversion() {
    for reply in [
        (200, r#"{"Id":"u","Name":"t","Policy":{"EnableVideoPlaybackTranscoding":true}}"#),
        (200, r#"{"Id":"u","Name":"t"}"#),
        (500, "{}"),
    ] {
        assert_eq!(refusal("mpeg4", false, vec![reply]).0, None, "{reply:?}");
    }
}

#[test]
fn a_playable_or_unnamed_video_asks_the_server_nothing() {
    for (codec, video_dp) in [("h264", true), ("", false)] {
        let (verdict, asked) = refusal(codec, video_dp, vec![]);
        assert_eq!(verdict, None);
        assert!(asked.is_empty());
    }
}
