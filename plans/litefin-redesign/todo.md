---
type: planning
entity: todo
plan: "litefin-redesign"
updated: "2026-12-06"
---

# Todo: litefin-redesign

> Tracking [litefin-redesign](plan.md)

## Active Phase: 1 - Type, tokens and the shared bar

### Phase Context

- **Scope**: [Phase 1](phases/phase-1.md)
- **Latest Handover**: `/tmp/opencode/handoff-2026-12-06-litefin.md`
- **Relevant Docs**: `docs/DESIGN.md`, `rust-modules/src/ui/CLAUDE.md`

### Pending

- [ ] Draw the random disc (`RANDOM_FRAME` at x 1546) and wire it to "open a title at random":
      the action is a `NavOp::Push(AppArg::Content(ContentArg::Detail { sid, rk }))` with an rk
      picked from the active listing
- [ ] Re-record the replay fixtures that carry the old font chain

### In Progress

- None

### Completed

- [x] Version the Litefin reference in `plans/litefin-redesign/reference/` <!-- completed: 2026-12-06 -->
- [x] Render the nine pages at 1920x1080 with sample data <!-- completed: 2026-12-06 -->
- [x] Confirm the scope decisions with the owner (accent, navigation, plan replacement) <!-- completed: 2026-12-06 -->
- [x] Rewrite issue #449 against the new reference <!-- completed: 2026-12-06 -->
- [x] Cut the five Poppins faces plus the prescaled subtitle cut (`tools/cut-poppins.py`) <!-- completed: 2026-12-06 -->
- [x] Point every `FontRole` at Poppins and ship the cuts in `APP_FILES` <!-- completed: 2026-12-06 -->
- [x] Bar geometry to Litefin: 112 / 72 / 60 / track 6 / gap 6 / radius 16 / 24px labels / 26px icons <!-- completed: 2026-12-06 -->
- [x] Centre the pill group and move the profile, gear and clock to the right group <!-- completed: 2026-12-06 -->
- [x] Rewrite the bar's geometry pin and the chip test; 13 strip tests green <!-- completed: 2026-12-06 -->
- [x] Flat bar material: the track never takes glass again, with the reason in `tab_glass_on` <!-- completed: 2026-12-06 -->
- [x] Poppins metrics: `kern` pins rewritten (no pairs), pill face moved to Poppins 500 <!-- completed: 2026-12-06 -->
- [x] Retire the server badge the mockup does not draw, with its `STRIP_BASE + 8` stop <!-- completed: 2026-12-06 -->
- [x] Wordmark on the left, decoded once from `pkg/butaca-name.png` at 40 high <!-- completed: 2026-12-06 -->
- [x] Active tab in the accent; the focus capsule stays white so the two states differ <!-- completed: 2026-12-06 -->
- [x] Every destination carries a mark AND its word; a marked pill is glyph + 12px air + label <!-- completed: 2026-12-06 -->
- [x] `make check` EXIT 0: 3988 lib, 4029 hostsim, 102 storage, lint and the C gates <!-- completed: 2026-12-06 -->
- [x] Captures: `evidence/phase-1-bar-progress.png` and `evidence/phase-1-bar-final.png` <!-- completed: 2026-12-06 -->

### Blocked

- None

## Changelog

### 2026-12-06

- Plan and reference created.
- Phase 1 almost complete: Poppins, bar geometry, flat material, wordmark, accent selection and
  mark+word pills are in and gated. The random disc and the replay fixtures remain.
