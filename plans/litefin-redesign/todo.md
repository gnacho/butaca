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
- **Latest Handover**: none
- **Relevant Docs**: `docs/DESIGN.md`, `rust-modules/src/ui/CLAUDE.md`

### Pending

- [ ] Draw the wordmark at the left end of the bar, from `pkg/butaca-name.png`
- [ ] Draw the random disc, between the pill group and the gear
- [ ] Fill the selected pill with the accent, so focus and selection stop looking alike
- [ ] Re-record the replay fixtures that carry the old font chain
- [ ] Capture the finished bar and Home against `reference/pages/01-home.png`

### In Progress

- [ ] Phase 1: bar geometry and Poppins are in, the per-control drawing is not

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
- [x] First capture of the new bar over Home (`evidence/phase-1-bar-progress.png`) <!-- completed: 2026-12-06 -->

### Blocked

- None

## Changelog

### 2026-12-06

- Plan and reference created.
- Phase 1 started: fonts and bar geometry landed, drawing still incomplete.
