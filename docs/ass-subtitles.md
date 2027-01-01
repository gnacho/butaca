# Native ASS and SSA subtitles

Direct playback preserves the authored script: styles, positioned signs, overlapping dialogue,
drawings, font attachments, movement and karaoke. Transcoded playback continues to burn the
selected subtitle on the server. The simple caption size/wrapping rules apply to plain text;
ASS/SSA retains its authored layout. The viewer's existing tone and timing controls still apply.

`ci/build-libass.py` builds a pinned libass with private FreeType, FriBidi and HarfBuzz. The
application loads its own `libass-butaca` by absolute path. Only the versioned `butaca_ass_*` facade is
exported; dependency symbols cannot collide with the firmware's font stack. `src/ass.c` reads
libass structures through the same headers used to compile that library. No firmware libass or
new Starfish API is required. Pins, checksums, license notices and corresponding source archives
are part of the normal package/source-bundle workflow.

The demuxer copies ASS headers, complete timed packets and font attachments out of FFmpeg.
`Shared` owns the ASS source store and renderer mailbox alongside the other playback transport
state. `player::ass_source` retains immutable snapshots and a bounded event window, including the
history needed for subtitle delay. It keeps all embedded ASS tracks so selecting another language
can use the already-read portion of the file. A seek changes source identities while retaining known
events, headers and fonts: Matroska does not resend earlier signs spanning the seek target.
The loading state of a seek hides the picture but keeps the native renderer, which is reused when
header and fonts match. Off and leaving the player release it.
Reread packets are deduplicated, and pruning follows a backward seek before the native clock
rebases; a new playback discards the previous media's sources.
Reload-based seeks and demux reopens also retain known events, after revalidating the exact
delivery identity and complete ASS header inventory. A different file or a new playback cannot
inherit them. This matters when an in-place seek falls back to a fresh native Load.
Reaching demux EOF does not discard subtitles while queued video still plays.

For an external ASS/SSA track, `player::sidecar` requests UTF-8 without converting to SubRip and
retains the entire script. It also incorporates the video's font attachments, including when
those arrive after the external file. Source reuse includes server identity, stream identity,
delivery key and codec. Backward seeks and Off→On do not re-download a loaded script.

`player::ass` owns the native objects on one worker. A single latest-request slot coalesces clock
updates; a completed frame is accepted only for the current source/selection epoch. The UI never
waits for font parsing or rasterization. Native change detection avoids work for unchanged output. Overlapping libass images are composed
in order into disjoint regions, with a maximum of 64 regions and one bounded pixel arena.
Consecutive libass image identities also retain native region pixels, so a moving or karaoke
cue does not repeatedly blend unrelated static signs. A bounded image-key table tracks that reuse;
changed geometry, image order, clipping or content invalidates the affected regions.
Unchanged region pixels retain their shared allocation, including across translations, so the
player screen’s `ass_subtitles` cache reuses their GL uploads. Changed regions recycle the
remaining textures; gaps, Off and unmount release them. The cache reports all retained texture
bytes to the shared render accounting.

The subtitle clock interpolates between the pipeline's sparse position callbacks, with at most
250 ms of extrapolation. Pause, seek and discontinuities re-anchor it. Output dimensions and the
original coded video dimensions are passed separately to libass. The output canvas fits the
picture's display aspect, including `sourceInfo`'s pixel aspect ratio, and is offset inside the
video window to account for pillarboxing or letterboxing. Authored subtitles are not moved when
the transport HUD appears.

The device fixture generator requires FFmpeg/ffprobe and MKVToolNix (`mkvmerge`). It verifies
subtitle packet counts, timestamps and mux interleaving before publishing a video.

Verification commands (set `MOCK_SERVER_PORT` to an unused local port and configure the developer
build to reach that mock server): the synthetic media path went with the Plex wire, so the
end-to-end half is a real Jellyfin server carrying the fixture, not a mock.

```sh
make check
make check-ass
CARGO_INCREMENTAL=0 cargo +nightly check --manifest-path rust-modules/Cargo.toml \
  --lib --no-default-features
make
python3 tests/fixtures/make_ass_fixture.py /tmp/ass-render-test
```

`/tmp/ass-render-test/styled-ass.mkv` is the file to publish on that server, and the developer
build points at it through the boot gate's `butaca-jellyfin` config (`jellyfin/boot.rs`).
`tests/mock_jf.py` serves no media at all, so it cannot carry this fixture.

The native host test checks actual libass pixels; ordinary host tests check source preservation,
selection/seek fencing, overlap, bounds and download policy. Neither proves TV performance.
Boot the fixture with `tools/tv-session.sh up --guest --screen player=990001` (the `--mock` mode
that used to supply a synthetic identity is retired with the mock).

Device checks must hold the TV lease and keep both the panel and sound off. Release the lease
while building or reviewing captures. Compare the unchanged
build and the candidate on the same media: styles and overlap, moving/karaoke cues, track changes,
Off, pause, backward/forward seek, external ASS and plain subtitles. Capture and inspect the
output, and compare the UI heartbeat and hardware displayed-frame counters with capture disabled
during performance measurement.
