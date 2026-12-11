//! Jellyfin trickplay addressing and bounded sheet selection. No image, network or GPU work:
//! this module only answers "which sheet, which tile" for a playhead position.
//!
//! Wire shape (Jellyfin 10.x, what `client::trickplay_info` parses): `Trickplay` is keyed first by
//! thumbnail width (`"320"`) and then by sprite-sheet index (`"0"`, `"1"`, ...). Each sheet states
//! a thumbnail's pixel size (`Width`/`Height`), its grid in thumbnails per row/column
//! (`TileWidth`/`TileHeight`, NOT pixels), how many thumbnails it holds (`ThumbnailCount`) and the
//! milliseconds between thumbnails (`Interval`).
//!
//! Adapted from `sostk/native-jelly` (`jf/trickplay.rs`, GPL-3.0-or-later), whose tile arithmetic
//! was verified against a real server on 2026-10. Butaca's manifest is the classic per-sheet map,
//! so selection validates every sheet and the total count is the sum across sheets.

use std::collections::BTreeMap;

use super::dto::TrickplayInfoDto;

/// The width the seek preview prefers: at or below 320 px, nearest above only when the server
/// generated nothing smaller.
pub(crate) const PREFERRED_WIDTH: u32 = 320;
/// Largest sheet a decode may touch: the default 320x180, 10x10 sheet is 5.76 MP.
const SHEET_PIXELS_MAX: u64 = 6_291_456;
/// Largest sheet edge, so a malformed grid cannot ask for a 65535-wide decode.
const SHEET_EDGE_MAX: u64 = 4096;

/// One sprite sheet, validated.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Sheet {
    /// One thumbnail's pixels.
    pub width: u32,
    pub height: u32,
    /// Grid: thumbnails per row / per column.
    pub cols: u32,
    pub rows: u32,
    /// Thumbnails this sheet actually holds (the last one is usually partial).
    pub count: u32,
}

impl Sheet {
    fn valid(self, interval: u32) -> bool {
        let sheet_w = u64::from(self.width) * u64::from(self.cols);
        let sheet_h = u64::from(self.height) * u64::from(self.rows);
        self.width > 0
            && self.height > 0
            && self.cols > 0
            && self.rows > 0
            && self.count > 0
            && interval > 0
            && sheet_w <= SHEET_EDGE_MAX
            && sheet_h <= SHEET_EDGE_MAX
            && sheet_w * sheet_h <= SHEET_PIXELS_MAX
            && u64::from(self.count) <= u64::from(self.cols) * u64::from(self.rows)
    }
}

/// A selected resolution: every sheet, the interval, and the total thumbnail count in playhead
/// order (sheet 0 first).
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Manifest {
    pub width: u32,
    pub sheets: Vec<Sheet>,
    pub total: u32,
    pub interval: u32,
}

/// Which tile of which sheet shows a playhead position.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Tile {
    pub sheet: u64,
    /// Crop origin inside the sheet, in pixels.
    pub x: u32,
    pub y: u32,
    pub w: u32,
    pub h: u32,
}

impl Manifest {
    /// Choose the manifest to use from the item's `Trickplay` map: the width closest to 320 from
    /// below when possible, and nothing at all when its sheets are malformed or not contiguous
    /// from sheet 0 (a hole would make the time mapping lie).
    pub(crate) fn select(
        map: &BTreeMap<String, BTreeMap<String, TrickplayInfoDto>>,
    ) -> Option<Manifest> {
        map.iter()
            .filter_map(|(key, sheets)| {
                let width = key.parse::<u32>().ok()?;
                let built = build(width, sheets)?;
                Some((width, built))
            })
            .min_by_key(|(width, _)| (*width > PREFERRED_WIDTH, width.abs_diff(PREFERRED_WIDTH)))
            .map(|(_, manifest)| manifest)
    }

    /// The tile for `ms` into the item. Positions past the generated range clamp to the last
    /// thumbnail instead of hiding the preview, which is what seeking to an unindexed tail needs.
    pub(crate) fn tile(&self, ms: i64) -> Option<Tile> {
        if self.interval == 0 || self.total == 0 || self.sheets.is_empty() {
            return None;
        }
        let n = (ms.max(0) as u64 / u64::from(self.interval))
            .min(u64::from(self.total - 1)) as u32;
        let mut offset = 0u32;
        for (index, sheet) in self.sheets.iter().enumerate() {
            if n < offset.saturating_add(sheet.count) {
                let within = n - offset;
                return Some(Tile {
                    sheet: index as u64,
                    x: (within % sheet.cols) * sheet.width,
                    y: (within / sheet.cols) * sheet.height,
                    w: sheet.width,
                    h: sheet.height,
                });
            }
            offset = offset.saturating_add(sheet.count);
        }
        None
    }

    /// `GET /Videos/{item}/Trickplay/{width}/{sheet}.jpg`, with the media source pinned. The
    /// source id is what keeps a different version's timeline out of this one.
    pub(crate) fn sheet_path(&self, item: &str, source: &str, sheet: u64) -> String {
        let mut path = format!("/Videos/{item}/Trickplay/{}/{sheet}.jpg", self.width);
        if !source.is_empty() {
            path.push_str("?mediaSourceId=");
            path.push_str(source);
        }
        path
    }
}

fn build(width: u32, sheets: &BTreeMap<String, TrickplayInfoDto>) -> Option<Manifest> {
    let mut interval = None;
    let mut out = Vec::with_capacity(sheets.len());
    for (expected, (key, dto)) in sheets.iter().enumerate() {
        if key.parse::<usize>().ok() != Some(expected) {
            return None;
        }
        let interval = *interval.get_or_insert(dto.interval.max(0) as u32);
        if dto.interval.max(0) as u32 != interval {
            return None;
        }
        let sheet = Sheet {
            width: dto.width.max(0) as u32,
            height: dto.height.max(0) as u32,
            cols: dto.tile_width.max(0) as u32,
            rows: dto.tile_height.max(0) as u32,
            count: dto.thumbnail_count.max(0) as u32,
        };
        if !sheet.valid(interval) {
            return None;
        }
        out.push(sheet);
    }
    let interval = interval?;
    let total = out.iter().map(|s| s.count).sum::<u32>();
    Some(Manifest { width, sheets: out, total, interval })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn dto(
        width: i32,
        height: i32,
        cols: i32,
        rows: i32,
        count: i32,
        interval: i32,
    ) -> TrickplayInfoDto {
        TrickplayInfoDto {
            width,
            height,
            tile_width: cols,
            tile_height: rows,
            thumbnail_count: count,
            interval,
            bandwidth: 0,
        }
    }

    fn two_sheets() -> BTreeMap<String, BTreeMap<String, TrickplayInfoDto>> {
        let mut sheets = BTreeMap::new();
        sheets.insert("0".into(), dto(320, 180, 10, 10, 100, 10_000));
        sheets.insert("1".into(), dto(320, 180, 10, 10, 5, 10_000));
        let mut widths = BTreeMap::new();
        widths.insert("320".into(), sheets);
        widths
    }

    #[test]
    fn tile_boundaries_cross_into_the_second_sheet_and_clamp_at_the_end() {
        let m = Manifest::select(&two_sheets()).expect("manifest");
        assert_eq!(m.total, 105);
        assert_eq!(m.tile(-1).unwrap(), Tile { sheet: 0, x: 0, y: 0, w: 320, h: 180 });
        assert_eq!(m.tile(0), m.tile(9_999));
        assert_eq!(m.tile(10_000).unwrap().x, 320);
        assert_eq!(m.tile(100_000).unwrap().y, 180);
        // Last tile of sheet 0: index 99 = row 9, column 9.
        assert_eq!(m.tile(999_999).unwrap(), Tile { sheet: 0, x: 2880, y: 1620, w: 320, h: 180 });
        // Index 100 is the first tile of sheet 1.
        assert_eq!(m.tile(1_000_000).unwrap(), Tile { sheet: 1, x: 0, y: 0, w: 320, h: 180 });
        // Past the generated range: the last thumbnail, not no thumbnail.
        assert_eq!(m.tile(i64::MAX).unwrap(), Tile { sheet: 1, x: 1280, y: 0, w: 320, h: 180 });
    }

    #[test]
    fn selection_prefers_the_largest_width_at_or_below_320() {
        let mut widths = two_sheets();
        let mut small = BTreeMap::new();
        small.insert("0".into(), dto(160, 90, 10, 10, 10, 10_000));
        widths.insert("160".into(), small);
        let mut big = BTreeMap::new();
        big.insert("0".into(), dto(640, 360, 1, 1, 1, 10_000));
        widths.insert("640".into(), big);
        assert_eq!(Manifest::select(&widths).unwrap().width, 320);

        // With no resolution at or below 320, the nearest above is still better than nothing.
        widths.remove("160");
        widths.remove("320");
        assert_eq!(Manifest::select(&widths).unwrap().width, 640);
    }

    #[test]
    fn malformed_sheets_holes_and_inconsistent_intervals_are_refused() {
        // A grid that would ask for an enormous decode.
        let mut wide = BTreeMap::new();
        wide.insert("0".into(), dto(4096, 2160, 10, 10, 100, 10_000));
        let mut map = BTreeMap::new();
        map.insert("320".into(), wide);
        assert!(Manifest::select(&map).is_none());

        // A hole in the sheet numbering.
        let mut holed = BTreeMap::new();
        holed.insert("0".into(), dto(320, 180, 10, 10, 100, 10_000));
        holed.insert("2".into(), dto(320, 180, 10, 10, 100, 10_000));
        let mut map = BTreeMap::new();
        map.insert("320".into(), holed);
        assert!(Manifest::select(&map).is_none());

        // Two sheets that disagree on the interval have no single time axis.
        let mut mixed = BTreeMap::new();
        mixed.insert("0".into(), dto(320, 180, 10, 10, 100, 10_000));
        mixed.insert("1".into(), dto(320, 180, 10, 10, 100, 5_000));
        let mut map = BTreeMap::new();
        map.insert("320".into(), mixed);
        assert!(Manifest::select(&map).is_none());

        // A zero interval, a zero grid and a count larger than the grid are all refused.
        for bad in [
            dto(320, 180, 10, 10, 100, 0),
            dto(320, 180, 0, 10, 100, 10_000),
            dto(320, 180, 10, 10, 101, 10_000),
            dto(0, 180, 10, 10, 100, 10_000),
        ] {
            let mut sheets = BTreeMap::new();
            sheets.insert("0".into(), bad);
            let mut map = BTreeMap::new();
            map.insert("320".into(), sheets);
            assert!(Manifest::select(&map).is_none());
        }

        // The width key must be the width the sheet declares.
        let mut sheets = BTreeMap::new();
        sheets.insert("0".into(), dto(160, 90, 10, 10, 10, 10_000));
        let mut map = BTreeMap::new();
        map.insert("320".into(), sheets);
        assert_eq!(Manifest::select(&map).unwrap().width, 320, "the map key is the resolution the URL uses");
    }

    #[test]
    fn the_sheet_url_names_the_item_the_width_the_sheet_and_the_source() {
        let m = Manifest::select(&two_sheets()).unwrap();
        assert_eq!(
            m.sheet_path("0123456789abcdef0123456789abcdef", "feedface", 2),
            "/Videos/0123456789abcdef0123456789abcdef/Trickplay/320/2.jpg?mediaSourceId=feedface"
        );
        assert_eq!(m.sheet_path("mv-1", "", 0), "/Videos/mv-1/Trickplay/320/0.jpg");
    }
}
