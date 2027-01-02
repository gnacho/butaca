// SPDX-License-Identifier: AGPL-3.0-or-later
//! **The `MediaSourceId` contract** — issue #469.
//!
//! Jellyfin ignores `AudioStreamIndex` and `SubtitleStreamIndex` when a `PlaybackInfo` request
//! carries no `MediaSourceId`. Butaca derived the id as "the picked version, or nothing when that
//! version IS the item id", so every film with a single source sent no id at all and the viewer's
//! language pick came back as the default. An item whose only source is its own id still names that
//! id: it is a valid `MediaSourceId`, and it is what the server's own clients send.

use super::*;
use super::test_support::{server_selected, trk};

#[test]
fn a_single_source_item_names_its_own_id_as_the_media_source() {
    assert_eq!(media_source_id_for("rk-film", ""), "rk-film");
    assert_eq!(media_source_id_for("rk-film", "rk-film"), "rk-film");
    assert_eq!(media_source_id_for("rk-film", "version-2"), "version-2");
}

/// The body the server reads: the id lands in `MediaSourceId`, never as an empty string.
#[test]
fn the_playback_info_body_carries_the_id() {
    let body = crate::jellyfin::profile::playback_info_body_for(
        None,
        0,
        media_source_id_for("rk-film", ""),
        Some(2),
        Some(-1),
        false,
    );
    assert_eq!(body["MediaSourceId"], "rk-film");
    assert_eq!(body["AudioStreamIndex"], 2);
}

/// #700: two DTS tracks, neither flagged. With no index the server answers "direct play" and offers
/// no URL, so the request has to name a track even when the viewer picked none.
#[test]
fn a_transcode_names_an_audio_track_nobody_picked() {
    let tracks = [trk(1, "dts", "spa", false), trk(2, "dts", "eng", false)];
    let audio = transcode_audio(&tracks, None);
    let body = transcode_request(None, media_source_id_for("rk-film", ""), audio, None, false);
    assert_eq!(body["AudioStreamIndex"], 1);
    assert_eq!(body["MediaSourceId"], "rk-film");
    // Nobody answered for the subtitle, so the server keeps its own choice.
    assert!(body.get("SubtitleStreamIndex").is_none());
}

#[test]
fn the_transcode_audio_follows_pick_then_server_then_default() {
    let tracks = [
        trk(1, "dts", "spa", false),
        trk(2, "dts", "eng", true),
        server_selected(trk(3, "dts", "fra", false)),
    ];
    assert_eq!(transcode_audio(&tracks, Some(1)), Some(1));
    assert_eq!(transcode_audio(&tracks, None), Some(3));
    assert_eq!(transcode_audio(&tracks[..2], None), Some(2));
    assert_eq!(transcode_audio(&[], None), None);
}
