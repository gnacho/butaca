---
type: planning
entity: todo
plan: "litefin-redesign"
updated: "2026-12-07"
---

# Todo: litefin-redesign

> Tracking [litefin-redesign](plan.md)

## Active Phase: 2 - Home

### Phase Context

- **Scope**: [Phase 2](phases/phase-2.md)
- **Latest Handover**: `/tmp/opencode/handoff-2026-12-06-litefin.md`
- **Relevant Docs**: `docs/DESIGN.md`, `rust-modules/src/ui/CLAUDE.md`,
  `rust-modules/src/screens/CLAUDE.md`

### Pending

- [ ] Hero as the reference's inset card: 1776x470 at (72, 40), radius 22, a 4px accent ring, the
      art inside it, the reference's 80/64 content inset and the dots inside the card's bottom right
- [ ] Hero copy: 64px / 300 title with .32em tracking, the meta row with its PG / quality / genre
      chips, and the blurb at 24 capped at 1180
- [ ] Hero actions: the accent `Reproducir` pill (64 high, radius 16) and the 64px info disc with
      its 2px white .25 rim; the bare chevron mark retires with the comp
- [ ] "Mis medios": four library cards, 16:9, radius 14, gradient, a centred 40/600 label and a
      24/500 caption under each, each one a real destination
- [ ] "Continuar viendo" as 400x225 landscape cards with the 8px accent progress bar, title 24/600
      and the remaining time at 22 / .7
- [ ] "Añadido recientemente" as 240x360 posters, title 24/600 and year 22 / .7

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
- [x] The random disc: `dice.svg`, `RANDOM_FRAME` at x 1546, focus, dispatch from every bar-wearing
      screen, and `Bridge::random_title` picking a real card (listing on the Library, catalog
      elsewhere). Driven on the simulator: UP onto the strip, RIGHT to the disc, OK opened a real
      series' detail page <!-- completed: 2026-12-07 -->
- [x] Both bar discs share the reference's `rgba(255,255,255,.08)` ground; the violet plate was a
      colour story the comp does not tell <!-- completed: 2026-12-07 -->
- [x] `make check` EXIT 0: 3993 lib, 4034 hostsim, 102 storage, lint and the C gates <!-- completed: 2026-12-07 -->
- [x] Re-recorded and rebaselined `12-filmography-detail-return` and `6-settings-family`, which
      the redrawn bar moves (state-only divergence, `divergence.json` carries the reason) <!-- completed: 2026-12-07 -->
- [x] Captures: `evidence/phase-1-bar-progress.png`, `phase-1-bar-wordmark.png`,
      `phase-1-bar-random-disc.png`, `phase-1-bar-final.png` <!-- completed: 2026-12-07 -->

### Blocked

- [ ] `1-boot-home-chip-grid` cannot be rebaselined with the current tooling. Evidence: with the
      random member unpublished the recording grades `targets: SAME` and `resolve: DIVERGED` on
      EXACTLY ONE input difference (f=287: UP from the hero), so the divergence is the centred
      pill group, not the new disc. `tools/butaca-rec rebaseline` refuses any log carrying
      `input diverge` ("input divergences need an input adoption record"), and `rerecord` refuses
      because the state shape did not move. There is no sanctioned path for "the layout moved and
      with it one focus resolution". Needs a decision (see the session note).

## Changelog

### 2026-12-07

- Phase 1 closed except `1-boot-home-chip-grid`, blocked on the replay tool's missing input
  adoption path.
- Phase 2 opened on the hero card.

### 2026-12-06

- Plan and reference created.
- Phase 1: Poppins, bar geometry, flat material, wordmark, accent selection, mark+word pills, the
  random disc and both discs' ground are in and gated.
