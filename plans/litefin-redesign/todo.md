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

- [ ] Draw the random disc and wire it to "open a title at random"
- [ ] Give every pill an icon AND a label: today `tab_widths` makes an icon pill square and drops
      the word, so Inicio renders as a lone violet square instead of the mockup's `house + Inicio`
- [ ] Re-run `make check` after the wordmark and the accent selection
- [ ] Re-record the replay fixtures that carry the old font chain
- [ ] Capture the finished bar against `reference/pages/01-home.png`

### In Progress

- [ ] Phase 1: geometry, faces and material are in; the per-control drawing is not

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
- [x] First capture of the new bar over Home (`evidence/phase-1-bar-progress.png`) <!-- completed: 2026-12-06 -->
- [x] Retire the server badge: `INSTANCE_FRAME`, `TopFocus::Instance`, the drawn badge and the
      `STRIP_BASE + 8` stop, gone from Home, Library, Collection, Search and the chrome model.
      Server switching stays in `AccountMenu`. <!-- completed: 2026-12-06 -->
- [x] `cargo test --lib` 3988/3988 green after the badge removal <!-- completed: 2026-12-06 -->
- [x] `make check` EXIT 0: 4029 hostsim, 102 storage, lint and the C gates <!-- completed: 2026-12-06 -->
- [x] Wordmark on the left, decoded once from `pkg/butaca-name.png` at 40 high <!-- completed: 2026-12-06 -->
- [x] Active tab in the accent with dark ink; the focus capsule stays white so the two states differ <!-- completed: 2026-12-06 -->

### Blocked

- None

## Changelog

### 2026-12-06

- Plan and reference created.
- Phase 1 started: fonts, bar geometry and material landed, per-control drawing still incomplete.
- `cargo test --lib`: 3988 green, 0 red, after retiring the server badge the mockup does not draw.
