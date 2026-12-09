//! Jellyfin's **video playlists**, read side: what playlists the account has, and what one of them
//! holds. This client never writes a playlist — creating, renaming, reordering or removing are
//! deliberately absent, because the surface that would carry them (an editor with a keyboard and
//! positional keys for duplicate titles) is its own piece of work. Everything here is a `GET`.
//!
//! Adapted from `sostk/native-jelly` (`rust-modules/src/jf/playlists.rs`, GPL-3.0-or-later): the
//! two routes and the two facts that matter on this server.
//!
//! * **A playlist is an item.** `GET /Items?IncludeItemTypes=Playlist` lists them like any other
//!   library content, with `ChildCount` (how many entries) and `Overview`, and `SortBy=SortName`
//!   already answers in the order a picker reads.
//! * **A playlist's ROWS are not ordinary items.** They come from `GET /Playlists/{id}/Items`, and
//!   each carries a `PlaylistItemId` — the OCCURRENCE id, which is what a move/remove names when
//!   the same film appears twice. This module keeps it ([`PlaylistEntry::occurrence`]) even though
//!   nothing here writes: it is the row's stable identity, and dropping it now would have to be
//!   re-derived by the editor later.
use crate::registry::ServerId;

/// One playlist, as the picker lists it.
#[derive(Clone, Debug, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub(crate) struct Playlist {
    /// Jellyfin's item id (a GUID). The route's address.
    pub(crate) id: String,
    pub(crate) name: String,
    /// `ChildCount` — how many entries the server says it holds, when it says.
    pub(crate) count: Option<u32>,
    pub(crate) overview: String,
    /// The playlist's own Primary image tag, empty when it has none (most have none: a playlist
    /// carries no artwork unless someone set it).
    pub(crate) thumb_tag: String,
}

/// One row of a playlist.
#[derive(Clone, Debug, Default, PartialEq, serde::Serialize, serde::Deserialize)]
pub(crate) struct PlaylistEntry {
    /// The media item's id — what a play addresses.
    pub(crate) id: String,
    /// The OCCURRENCE id (`PlaylistItemId`). Equal to `id` on a server that does not send one.
    pub(crate) occurrence: String,
    /// The human line: an episode reads "Show · S01E02 · Pilot", a film just its name. Built here
    /// because the row model should not have to know about series numbering.
    pub(crate) line: String,
    pub(crate) overview: String,
    pub(crate) year: Option<i32>,
    pub(crate) runtime_ms: Option<i64>,
    /// The item's Primary image tag (empty when it has none).
    pub(crate) thumb_tag: String,
    pub(crate) series_id: String,
    /// What a play of this row needs beyond its id — the PRIMARY version's MediaSource id and its
    /// source codecs. Resolved HERE, on the worker, from the same GET that lists the rows
    /// (`Fields=MediaSources`): the frame thread must never fetch to answer an OK press, and a row
    /// that carries no source is a row this client opens instead of playing.
    pub(crate) play: Option<PlayTarget>,
}

/// The three fields `PlayIntent::Item` needs that a playlist row does not otherwise have.
#[derive(Clone, Debug, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub(crate) struct PlayTarget {
    pub(crate) part: String,
    pub(crate) vcodec: String,
    pub(crate) acodec: String,
}

/// The playlists this account can see, in the server's own `SortName` order.
pub(crate) fn playlists(sid: ServerId) -> Option<Vec<Playlist>> {
    let client = super::client()?;
    let page = client.playlists()?;
    let rows: Vec<Playlist> = page
        .items
        .iter()
        .filter(|item| !item.id.is_empty())
        // The list endpoint can return AUDIO playlists; this client plays video, and a music
        // playlist opened here would be a list of rows that cannot be played.
        .filter(|item| item.media_type.as_deref() != Some("Audio"))
        .map(|item| Playlist {
            id: item.id.clone(),
            name: item.name.clone(),
            count: item.child_count.and_then(|n| u32::try_from(n).ok()),
            overview: item.overview.clone().unwrap_or_default(),
            thumb_tag: item.image_tags.get("Primary").cloned().unwrap_or_default(),
        })
        .collect();
    crate::log(&format!(
        "playlists: sid={sid:?} - {} playlist(s)",
        rows.len()
    ));
    Some(rows)
}

/// One playlist's rows, in the server's own order.
pub(crate) fn entries(sid: ServerId, playlist: &str) -> Option<Vec<PlaylistEntry>> {
    let client = super::client()?;
    let page = client.playlist_items(playlist)?;
    let rows: Vec<PlaylistEntry> = page
        .items
        .iter()
        .filter(|item| !item.id.is_empty())
        .map(|item| PlaylistEntry {
            id: item.id.clone(),
            occurrence: item
                .playlist_item_id
                .clone()
                .filter(|id| !id.is_empty())
                .unwrap_or_else(|| item.id.clone()),
            line: entry_line(item),
            overview: item.overview.clone().unwrap_or_default(),
            year: item.year.filter(|n| *n > 0),
            runtime_ms: item.run_time_ticks.map(|t| t / 10_000).filter(|ms| *ms > 0),
            thumb_tag: item.image_tags.get("Primary").cloned().unwrap_or_default(),
            series_id: item.series_id.clone().unwrap_or_default(),
            play: play_target(item),
        })
        .collect();
    crate::log(&format!(
        "playlists: sid={sid:?} id={playlist} - {} entr(ies)",
        rows.len()
    ));
    Some(rows)
}

/// The PRIMARY version's play fields, when the item has one. `versions_from_dto` is the same
/// reader `route::plan` uses to pick the primary version, so a playlist row and the resolver cannot
/// disagree about which file a press plays.
fn play_target(item: &super::dto::BaseItemDto) -> Option<PlayTarget> {
    let version = super::detail::versions_from_dto(item).into_iter().next()?;
    (!version.id.is_empty()).then(|| PlayTarget {
        part: version.id,
        vcodec: version.vcodec,
        acodec: version.acodec,
    })
}

/// An episode reads "Show · S01E02 · Pilot"; anything else reads as its own name. Season and
/// episode numbers come from the item, and an item that names no numbers keeps its plain name
/// rather than a pair of zeroes.
fn entry_line(item: &super::dto::BaseItemDto) -> String {
    match (
        item.series_name.as_deref().filter(|s| !s.is_empty()),
        item.parent_index,
        item.index_number,
    ) {
        (Some(series), Some(season), Some(episode)) => {
            format!("{series} · S{season:02}E{episode:02} · {}", item.name)
        }
        _ => item.name.clone(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn item(value: serde_json::Value) -> super::super::dto::BaseItemDto {
        serde_json::from_value(value).expect("the fixture parses")
    }

    #[test]
    fn an_episode_names_its_show_and_numbers_and_a_film_does_not() {
        let episode = item(serde_json::json!({
            "Id": "e", "Name": "Pilot", "Type": "Episode",
            "SeriesName": "Show", "ParentIndexNumber": 1, "IndexNumber": 2
        }));
        assert_eq!(entry_line(&episode), "Show · S01E02 · Pilot");
        let film = item(serde_json::json!({"Id": "f", "Name": "Dusk", "Type": "Movie"}));
        assert_eq!(entry_line(&film), "Dusk");
        // A series with a name but no numbers keeps its own name: "Show · S00E00 · Pilot" would
        // be two invented facts.
        let bare = item(serde_json::json!({
            "Id": "e", "Name": "Pilot", "Type": "Episode", "SeriesName": "Show"
        }));
        assert_eq!(entry_line(&bare), "Pilot");
    }

    /// Every field the screen reads comes off the wire it claims to: the occurrence id, the year,
    /// the runtime in MILLISECONDS (the wire is 100 ns ticks) and the image tag.
    #[test]
    fn a_row_reads_the_occurrence_and_the_facts_the_row_draws() {
        let it = item(serde_json::json!({
            "Id": "abc", "Name": "Dusk", "Type": "Movie", "PlaylistItemId": "occ-1",
            "ProductionYear": 2024, "RunTimeTicks": 5_400_000_000i64,
            "ImageTags": {"Primary": "p1"}, "Overview": "Across the mountains."
        }));
        assert_eq!(it.playlist_item_id.as_deref(), Some("occ-1"));
        assert_eq!(it.year, Some(2024));
        assert_eq!(it.run_time_ticks.map(|t| t / 10_000), Some(540_000));
        assert_eq!(it.image_tags.get("Primary").map(String::as_str), Some("p1"));
        assert_eq!(it.overview.as_deref(), Some("Across the mountains."));
    }

    /// An audio playlist is listed by the server and is not one this client can play. `Type` is
    /// "Playlist" for BOTH, so the filter has to read `MediaType` — this is the test that says so.
    #[test]
    fn audio_playlists_are_told_apart_by_media_type_not_by_type() {
        let audio = item(serde_json::json!({
            "Id": "a", "Name": "Mix", "Type": "Playlist", "MediaType": "Audio"
        }));
        let video = item(serde_json::json!({
            "Id": "v", "Name": "Films", "Type": "Playlist", "MediaType": "Video"
        }));
        assert_eq!(audio.kind, video.kind, "Type cannot tell them apart");
        assert_eq!(audio.media_type.as_deref(), Some("Audio"));
        assert_eq!(video.media_type.as_deref(), Some("Video"));
    }
}
