// SPDX-License-Identifier: AGPL-3.0-or-later
//! **The demux thread's half of an in-place seek**, through the real [`demux`] and the FFmpeg the
//! app ships (#797). `player/seek_epoch_tests.rs` has the pump's half, with a rig for this thread.
//!
//! The file is served over loopback HTTP, so a seek is what it is on the television: `seek_cb`
//! re-opening the body with a `Range`. The lanes are smaller than the file, so the demuxer is parked
//! on a full one when the seek arrives, as in steady playback.
//!
//! Needs the host FFmpeg, so it is `#[ignore]`d in the plain suite; `make check-ffmpeg` runs it.
//!
//! The fixture is 60 s of H.264 with a keyframe every 2 s, and AC-3. Regenerate from
//! `tests/fixtures/`: `ffmpeg -f lavfi -i testsrc2=s=128x72:r=10:d=60 -f lavfi -i
//! sine=frequency=440:sample_rate=48000:duration=60 -map 0:v -map 1:a -c:v libx264 -preset veryfast
//! -pix_fmt yuv420p -g 20 -keyint_min 20 -sc_threshold 0 -bf 0 -b:v 60k -c:a ac3 -ac 1 -b:a 32k
//! -fflags +bitexact -flags:v +bitexact -flags:a +bitexact mkv_seek_60s.mkv`.

use super::image_subtitle_tests::bind_host_ffmpeg;
use super::*;
use crate::player::DemuxSeek;
use std::io::{Read, Write};
use std::os::raw::c_long;
use std::sync::Arc;
use std::time::{Duration, Instant};

const SECOND_NS: i64 = 1_000_000_000;
const DEADLINE: Duration = Duration::from_secs(10);

/// One file over HTTP with `Range`, which can be told to refuse every new request.
struct FileServer {
    port: u16,
    stop: Arc<AtomicBool>,
    refuse: Arc<AtomicBool>,
}

impl FileServer {
    fn start(body: Vec<u8>) -> Self {
        let body = Arc::new(body);
        let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let port = listener.local_addr().unwrap().port();
        listener.set_nonblocking(true).unwrap();
        let (stop, refuse) = (Arc::new(AtomicBool::new(false)), Arc::new(AtomicBool::new(false)));
        let (stopped, refusing) = (stop.clone(), refuse.clone());
        std::thread::spawn(move || {
            while !stopped.load(Ordering::Acquire) {
                let Ok((mut s, _)) = listener.accept() else {
                    std::thread::sleep(Duration::from_millis(1));
                    continue;
                };
                let (body, refuse) = (body.clone(), refusing.load(Ordering::Acquire));
                std::thread::spawn(move || serve(&mut s, &body, refuse));
            }
        });
        Self { port, stop, refuse }
    }
}

impl Drop for FileServer {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Release);
    }
}

fn serve(s: &mut std::net::TcpStream, body: &[u8], refuse: bool) {
    let _ = s.set_nonblocking(false);
    let (mut head, mut chunk) = (Vec::new(), [0u8; 1024]);
    while !head.windows(4).any(|w| w == b"\r\n\r\n") {
        match s.read(&mut chunk) {
            Ok(0) | Err(_) => return,
            Ok(n) => head.extend_from_slice(&chunk[..n]),
        }
    }
    if refuse {
        let _ = s.write_all(b"HTTP/1.1 503 Service Unavailable\r\nContent-Length: 0\r\nConnection: close\r\n\r\n");
        return;
    }
    let text = String::from_utf8_lossy(&head).to_ascii_lowercase();
    let n = body.len();
    let range = text.lines().find_map(|l| l.strip_prefix("range: bytes=")).map(|r| {
        let (a, b) = r.trim().split_once('-').unwrap_or((r.trim(), ""));
        (a.parse().unwrap_or(0).min(n), b.parse::<usize>().map_or(n, |e| (e + 1).min(n)))
    });
    let (from, to) = range.unwrap_or((0, n));
    let to = to.max(from);
    let status = match range {
        Some(_) => format!("206 Partial Content\r\nContent-Range: bytes {from}-{}/{n}", to.saturating_sub(1)),
        None => "200 OK".into(),
    };
    let head = format!(
        "HTTP/1.1 {status}\r\nAccept-Ranges: bytes\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
        to - from
    );
    let _ = s.write_all(head.as_bytes()).and_then(|()| s.write_all(&body[from..to]));
}

/// A [`demux`] running over the fixture. Dropping it is the teardown: the lanes are aborted, and the
/// thread has to come back.
struct Run {
    video: Box<AuQueue>,
    audio: Box<AuQueue>,
    thread: Option<std::thread::JoinHandle<()>>,
    hs: Box<HttpStream>,
    server: FileServer,
}

impl Run {
    /// Start it and wait until it is parked on a full lane.
    fn parked() -> Self {
        bind_host_ffmpeg();
        ABI_OK.store(true, Ordering::Relaxed);
        *SHARED.demux_seek.lock().unwrap() = None;
        SHARED.desired_audio_idx.store(-1, Ordering::Relaxed);
        SHARED.demux_failed.store(false, Ordering::Relaxed);
        SHARED.demux_io_failed.store(false, Ordering::Relaxed);
        FEED_AUDIO.store(true, Ordering::Relaxed);
        let file = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../tests/fixtures/mkv_seek_60s.mkv");
        let server = FileServer::start(std::fs::read(file).expect("fixture present"));
        let mut video = crate::aq::aq_new(40_000 as c_long);
        let mut audio = crate::aq::aq_new(40_000 as c_long);
        let mut hs = crate::stream::http_stream_boxed();
        let (vp, ap, hp) = (SendPtr(&mut *video as *mut _), SendPtr(&mut *audio as *mut _), SendPtr(&mut *hs as *mut _));
        let origin = crate::origin::Origin::http("127.0.0.1", i32::from(server.port));
        let thread = std::thread::spawn(move || demux(origin, "/file.mkv".into(), "ac3".into(), None, None, vp, ap, hp));
        let mut run = Self { video, audio, thread: Some(thread), hs, server };
        let until = Instant::now() + DEADLINE;
        let mut held = (0, Instant::now());
        while held.0 == 0 || held.1.elapsed() < Duration::from_millis(300) {
            assert!(Instant::now() < until, "PRECONDITION: the demuxer fills a lane and parks");
            let bytes = run.held();
            if bytes != held.0 {
                held = (bytes, Instant::now());
            }
            std::thread::sleep(Duration::from_millis(5));
        }
        assert!(run.alive(), "PRECONDITION: it is parked, not done with the file");
        run
    }

    fn held(&mut self) -> c_long {
        crate::aq::aq_bytes(&mut *self.video) + crate::aq::aq_bytes(&mut *self.audio)
    }

    fn alive(&self) -> bool {
        self.thread.as_ref().is_some_and(|t| !t.is_finished())
    }

    /// What `engine::seek_demuxer` does, in its order.
    fn seek(&mut self, target_s: i64, generation: u32) {
        for q in [&mut *self.video, &mut *self.audio] {
            crate::aq::aq_take_only(q, generation);
            while pop(q).is_some() {}
        }
        self.ask(target_s, generation);
    }

    fn ask(&self, target_s: i64, generation: u32) {
        *SHARED.demux_seek.lock().unwrap() = Some(DemuxSeek { target_ns: target_s * SECOND_NS, generation });
    }

    /// The first unit each lane gives: the video one's key flag and both timestamps, in ms.
    fn landing(&mut self) -> (bool, i64, i64) {
        let until = Instant::now() + DEADLINE;
        let (mut video, mut audio) = (None, None);
        while video.is_none() || audio.is_none() {
            assert!(Instant::now() < until, "the seek never landed: video {video:?} audio {audio:?}");
            video = video.or_else(|| pop(&mut self.video));
            audio = audio.or_else(|| pop(&mut self.audio));
            std::thread::sleep(Duration::from_millis(1));
        }
        let ((key, v), (_, a)) = (video.unwrap(), audio.unwrap());
        (key, v / 1_000_000, a / 1_000_000)
    }
}

fn pop(q: &mut AuQueue) -> Option<(bool, i64)> {
    let node = crate::aq::aq_pop(q, std::ptr::null_mut());
    if node.is_null() {
        return None;
    }
    let (_, key, pts, _, _) = unsafe { crate::aq::au_fields(node) };
    unsafe { libc::free(node as *mut c_void) };
    Some((key != 0, pts))
}

impl Drop for Run {
    fn drop(&mut self) {
        crate::aq::aq_abort(&mut *self.video);
        crate::aq::aq_abort(&mut *self.audio);
        crate::stream::http_shutdown(&mut *self.hs);
        let until = Instant::now() + DEADLINE;
        while self.alive() && Instant::now() < until {
            std::thread::sleep(Duration::from_millis(5));
        }
        if self.alive() {
            // The thread still points into the lanes: nothing here may be freed under it.
            eprintln!("the demuxer did not stop when its lanes were aborted");
            std::process::abort();
        }
        let _ = self.thread.take().unwrap().join();
        *SHARED.demux_seek.lock().unwrap() = None;
    }
}

fn assert_landed((key, video_ms, audio_ms): (bool, i64, i64), keyframe_ms: i64) {
    assert!(key, "the first video unit is a keyframe");
    assert_eq!(video_ms, keyframe_ms, "the keyframe at or before the target");
    assert!((audio_ms - keyframe_ms).abs() <= 500, "the sound is from the same place: {audio_ms}");
}

/// Forward and back: the first thing either lane gives is from the landing, not the unit the
/// demuxer was parked on.
#[test]
#[ignore = "needs the host build of the bundled FFmpeg — run by `make check-ffmpeg`"]
fn the_first_units_after_a_seek_are_the_landing() {
    let _g = crate::testlock::serial();
    let mut run = Run::parked();
    run.seek(41, 1);
    assert_landed(run.landing(), 40_000);
    run.seek(5, 2);
    assert_landed(run.landing(), 4_000);
}

/// The server refuses the re-open. Nothing is queued from the old place, the thread stays to be
/// asked again, and the same seek then lands.
#[test]
#[ignore = "needs the host build of the bundled FFmpeg — run by `make check-ffmpeg`"]
fn a_refused_seek_queues_nothing_and_can_be_asked_again() {
    let _g = crate::testlock::serial();
    let mut run = Run::parked();
    run.server.refuse.store(true, Ordering::Release);
    run.seek(41, 1);
    let until = Instant::now() + Duration::from_secs(2);
    while Instant::now() < until {
        assert_eq!(run.held(), 0, "a unit from before the seek got in");
        std::thread::sleep(Duration::from_millis(5));
    }
    assert!(run.alive(), "somebody has to be left to carry the retry out");
    run.server.refuse.store(false, Ordering::Release);
    run.ask(41, 1);
    assert_landed(run.landing(), 40_000);
}

/// Leaving the player while a refused seek waits to be asked again: [`Run`]'s drop is the check.
#[test]
#[ignore = "needs the host build of the bundled FFmpeg — run by `make check-ffmpeg`"]
fn a_teardown_ends_the_wait_after_a_refused_seek() {
    let _g = crate::testlock::serial();
    let mut run = Run::parked();
    run.server.refuse.store(true, Ordering::Release);
    run.seek(41, 1);
    std::thread::sleep(Duration::from_secs(1));
    assert!(run.alive(), "PRECONDITION: it is waiting");
}
