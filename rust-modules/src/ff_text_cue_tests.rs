// SPDX-License-Identifier: AGPL-3.0-or-later
//! When a text subtitle packet's cue ends, with and without a length on the packet.
use super::{text_cue_end, SubKind};

const START: i64 = 12_000_000_000;

#[test]
fn a_zero_length_ass_event_never_reaches_the_screen() {
    // The whole path, not only the arithmetic: the store is what drops an event of no length.
    let _guard = crate::testlock::serial();
    let generation = crate::player::ass_source::begin("k", vec![(0, b"header".to_vec())], vec![]);
    let before = crate::player::ass_source::selected(0).unwrap().revision;
    let end = text_cue_end(SubKind::Ass, START, None);
    crate::player::ass_source::push(generation, 0, START, end, b"0,0,K,,0,0,0,,la");
    assert_eq!(
        crate::player::ass_source::selected(0).unwrap().revision,
        before,
        "an event whose End is its Start must not be stored"
    );
    let end = text_cue_end(SubKind::Ass, START, Some(500_000_000));
    crate::player::ass_source::push(generation, 0, START, end, b"1,0,K,,0,0,0,,la");
    assert_ne!(
        crate::player::ass_source::selected(0).unwrap().revision,
        before,
        "one with a length still is"
    );
    crate::player::ass_source::reset();
}

#[test]
fn a_plain_line_without_a_length_stays_readable() {
    for kind in [SubKind::Plain, SubKind::MovText] {
        assert_eq!(text_cue_end(kind, START, None), START + 4_000_000_000);
        assert_eq!(text_cue_end(kind, START, Some(1_500_000_000)), START + 1_500_000_000);
    }
}
