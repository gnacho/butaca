// SPDX-License-Identifier: GPL-3.0-or-later
//! **A seek lands on what the demuxer read after it, whatever lies near the target** (#797).
//!
//! In steady playback the demux thread is parked in a push, holding a unit from several seconds past
//! the playhead. A seek empties the lanes, which lets that unit in, and until the thread comes round
//! to the seek it reads on at the old position. After a ten-second skip that position is a few
//! seconds from the target, so a keyframe from there used to be taken for the landing.
//!
//! These drive the real `pump()` and the real feed against the host sink. The rig stands in for the
//! demux thread. Cases and rig are adapted from Native Jelly's `seek_landing_tests.rs`
//! (<https://github.com/sostk/native-jelly/pull/226>, GPL-3.0).

use super::*;
use crate::player::engine;
use std::os::raw::c_int;

const SECOND_NS: i64 = 1_000_000_000;
const TARGET_NS: i64 = 905 * SECOND_NS;
/// Where the demuxer lands for [`TARGET_NS`]: the keyframe at or before it.
const LANDING_NS: i64 = TARGET_NS - 2 * SECOND_NS;
const V_STEP_NS: i64 = 41_708_333;
const A_STEP_NS: i64 = 32_000_000;
/// Past the pump's stuck-seek deadline, in ms.
const STUCK_MS: u32 = 1_300;

struct Rig {
    ps: crate::route::PlaybackSession,
    pa: super::super::adapter::PlayerAdapter,
    now: u32,
}

fn clear_process_state() {
    ffi::reset_native_lifecycle_for_test();
    SHARED.test_force_native_idle();
    SHARED.reset_session();
    TX.reset();
    engine::RELOAD_AT_LOG.lock().unwrap_or_else(|e| e.into_inner()).clear();
    crate::player::INPLACE_SEEK_OK.store(true, Relaxed);
}

impl Rig {
    /// A direct-play session that has been playing for a while, its lanes empty.
    fn new() -> Rig {
        clear_process_state();
        ffi::force_clocksink_for_test(true);
        ffi::force_object_ready_for_test(true);
        let mut pa = super::super::adapter::PlayerAdapter::new(unsafe { MainThread::assume() });
        let mut eng = engine::prime_livelock_tests::engine_after_reload();
        eng.native_epoch = SHARED.begin_native_session().expect("native session");
        eng.stage = Stage::Playing;
        pa.install(eng);
        SHARED.duration_ns.store(7_200 * SECOND_NS, Relaxed);
        SHARED.file_size.store(50_000_000_000, Relaxed);
        SHARED.playpos_ns.store(60 * SECOND_NS, Relaxed);
        Rig { ps: crate::route::PlaybackSession::IDLE, pa, now: 1_000 }
    }

    fn eng(&mut self) -> &mut Engine {
        self.pa.engine().expect("engine")
    }

    fn frames(&mut self, n: usize) {
        for _ in 0..n {
            self.now += 16;
            pump(&mut self.ps, &mut self.pa, self.now);
        }
    }

    /// Ask for a seek and run frames until the pump has armed it.
    fn arm(&mut self, ns: i64) {
        crate::player::request_seek(ns);
        for _ in 0..20 {
            self.frames(1);
            if self.eng().flushed {
                return;
            }
        }
        panic!("the pump never armed the seek");
    }

    /// The demux thread takes the seek, if there is one, and carries it out.
    fn demuxer_seeks(&mut self) {
        let Some(seek) = SHARED.demux_seek.lock().unwrap().take() else { return };
        let eng = self.eng();
        for q in [eng.aq_video.as_mut(), eng.aq_audio.as_mut()].into_iter().flatten() {
            crate::aq::aq_reads_under(&mut **q, seek.generation);
        }
    }

    /// The demux thread takes the seek, and `av_seek_frame` fails.
    fn demuxer_fails_to_seek(&mut self) {
        SHARED.demux_seek.lock().unwrap().take().expect("the pump asked for a seek");
    }

    fn push(&mut self, video: bool, ns: i64, n: i64, step: i64) {
        let au = [0u8; 64];
        let eng = self.eng();
        let (lane, es) = if video { (&mut eng.aq_video, 1) } else { (&mut eng.aq_audio, 2) };
        let q = &mut **lane.as_mut().unwrap() as *mut crate::aq::AuQueue;
        for i in 0..n {
            let key = c_int::from(i == 0 || !video);
            crate::aq::aq_push(q, au.as_ptr(), au.len() as c_int, ns + i * step, key, es);
        }
    }

    /// The demux thread reads a keyframe at `ns` and the frames after it, wherever it stands.
    fn demuxer_reads(&mut self, ns: i64) {
        self.push(true, ns, 60, V_STEP_NS);
    }

    fn demuxer_reads_audio(&mut self, ns: i64) {
        self.push(false, ns, 20, A_STEP_NS);
    }

    fn assert_landed_at(&mut self, ns: i64, why: &str) {
        assert!(!self.eng().rebase_pending, "the seek never landed");
        assert_eq!(self.eng().seek_base_pts / 1_000_000, ns / 1_000_000, "{why}");
        assert!(reloads().is_empty(), "{:?}", reloads());
    }
}

impl Drop for Rig {
    fn drop(&mut self) {
        clear_process_state();
        ffi::force_clocksink_for_test(false);
        crate::route::reset_player_control_for_test(&crate::route::PlaybackSession::IDLE);
    }
}

fn reloads() -> Vec<i64> {
    engine::RELOAD_AT_LOG.lock().unwrap_or_else(|e| e.into_inner()).clone()
}

/// Seek to [`TARGET_NS`] while the demuxer still reads at `old_ns`, let the pump meet what it reads
/// there, then let the demuxer take the seek and land.
fn seek_with_old_units_at(old_ns: i64) -> Rig {
    let mut rig = Rig::new();
    rig.arm(TARGET_NS);
    rig.demuxer_reads(old_ns);
    rig.frames(3);
    rig.demuxer_seeks();
    rig.demuxer_reads(LANDING_NS);
    rig.frames(3);
    rig
}

#[test]
fn a_seek_with_nothing_old_in_the_way_lands() {
    let _serial = crate::testlock::serial();
    let mut rig = Rig::new();
    rig.arm(TARGET_NS);
    rig.demuxer_seeks();
    rig.demuxer_reads(LANDING_NS);
    rig.frames(3);
    rig.assert_landed_at(LANDING_NS, "the plain case");
}

#[test]
fn an_old_keyframe_9_s_before_the_target_is_not_the_landing() {
    let _serial = crate::testlock::serial();
    let mut rig = seek_with_old_units_at(TARGET_NS - 9 * SECOND_NS);
    rig.assert_landed_at(LANDING_NS, "anchored on the keyframe read after the seek");
}

#[test]
fn an_old_keyframe_just_past_the_target_is_not_the_landing() {
    let _serial = crate::testlock::serial();
    let mut rig = seek_with_old_units_at(TARGET_NS + 3 * SECOND_NS);
    rig.assert_landed_at(LANDING_NS, "anchored on the keyframe read after the seek");
}

#[test]
fn old_audio_at_the_head_of_its_lane_is_not_fed_after_the_landing() {
    let _serial = crate::testlock::serial();
    let mut rig = Rig::new();
    rig.arm(TARGET_NS);
    rig.demuxer_reads_audio(TARGET_NS - 9 * SECOND_NS);
    rig.demuxer_seeks();
    rig.demuxer_reads(LANDING_NS);
    rig.frames(3);
    rig.assert_landed_at(LANDING_NS, "PRECONDITION: the video landed");
    assert_eq!(rig.eng().max_fed_audio_pts, 0, "no audio from before the seek reaches the sink");
    rig.demuxer_reads_audio(LANDING_NS);
    rig.frames(3);
    assert!(rig.eng().max_fed_audio_pts >= LANDING_NS, "the landing's own audio does");
}

/// The second skip is pressed before the first has landed. The first one's landing is in the lane,
/// or on its way, when the pump goes over to the newer target.
#[test]
fn a_second_seek_before_the_first_lands_does_not_take_the_first_ones_landing() {
    let _serial = crate::testlock::serial();
    const FIRST_NS: i64 = TARGET_NS - 10 * SECOND_NS;
    let mut rig = Rig::new();
    rig.arm(FIRST_NS);
    rig.demuxer_seeks();
    crate::player::request_seek(TARGET_NS);
    rig.now += STUCK_MS;
    rig.frames(1);
    assert_eq!(rig.eng().seek_retries, 1, "PRECONDITION: the pump went over to the newer target");
    rig.demuxer_reads(FIRST_NS - 2 * SECOND_NS);
    rig.frames(3);
    rig.demuxer_seeks();
    rig.demuxer_reads(LANDING_NS);
    rig.frames(3);
    rig.assert_landed_at(LANDING_NS, "anchored on the newer target's own landing");
}

/// The pump asks again for a seek that is only slow. The landing that then comes is that seek's.
#[test]
fn a_slow_seek_that_was_asked_again_still_lands() {
    let _serial = crate::testlock::serial();
    let mut rig = Rig::new();
    rig.arm(TARGET_NS);
    rig.demuxer_seeks();
    rig.now += STUCK_MS;
    rig.frames(1);
    assert_eq!(rig.eng().seek_retries, 1, "PRECONDITION: the seek was asked again");
    rig.demuxer_reads(LANDING_NS);
    rig.frames(3);
    rig.assert_landed_at(LANDING_NS, "same seek, same landing");
}

/// `av_seek_frame` fails: the demuxer is still at the old position, so nothing it reads may land,
/// and the pump asks twice more and then reloads at the target.
#[test]
fn a_seek_the_demuxer_could_not_carry_out_ends_in_the_reload() {
    let _serial = crate::testlock::serial();
    let mut rig = Rig::new();
    rig.arm(TARGET_NS);
    for _ in 0..3 {
        rig.demuxer_fails_to_seek();
        rig.demuxer_reads(TARGET_NS - 9 * SECOND_NS);
        rig.frames(3);
        rig.now += STUCK_MS;
        rig.frames(1);
    }
    assert_eq!(reloads(), vec![TARGET_NS], "one reload, at the target");
}

/// A resume is a seek armed before the Load's first read: the fresh lanes take its landing.
#[test]
fn a_resume_lands_on_the_first_keyframe_of_the_fresh_load() {
    let _serial = crate::testlock::serial();
    let mut rig = Rig::new();
    engine::arm_seek(TARGET_NS);
    rig.eng().rebase_pending = true;
    rig.demuxer_seeks();
    rig.demuxer_reads(LANDING_NS);
    rig.frames(3);
    assert!(!rig.eng().rebase_pending, "landed");
    assert_eq!(SHARED.pts_shift.load(Relaxed), -LANDING_NS, "the landed keyframe is the timeline's 0");
    assert!(reloads().is_empty());
}
