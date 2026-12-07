# Phase 3 - Library, Genre and Search

Reference: `../reference/pages/02-library.png`, `03-genre.png`, `07-search.png`.

## What it delivers

- **Library**: title 40 px at the left, a tab row (Peliculas, Sugerencias, Favoritos, Colecciones,
  Generos) with the active tab filled in the accent, a control row with the count, Aleatorio,
  Ordenar, Filtrar (with the active filter count) and "Solo no vistas", a genre filter panel with a
  24 px label and 64 px chips, an A to Z index with Ñ and `#`, and a six-column grid of posters with
  a watched check mark in the accent.
- **Genre**: a new screen. Back disc, the genre name at 40 px and the count at 24 px, the genre
  chips row with the active one filled, and the same six-column grid.
- **Search**: a full-height keyboard of six columns with A-Z, Ñ, digits, Espacio/Borrar/Limpiar,
  recent searches as chips, and results grouped in Peliculas / Series / Personas with their counts.

## Notes

- Favoritos and Buscar are already destinations with routes of their own; this phase adds nothing
  to the bar.
- The genre filter is combinable in the mockup: several genres at once. Confirm the intended
  semantics before implementing the query.
- The mockup draws a six-column keyboard. Today search uses the system text input
  (`textinput.rs`), so this is new input code, not a skin. Decide whether the drawn keyboard
  replaces the system one or only appears where the system one is unavailable.

## Acceptance

- Captures of the three screens at 1920x1080.
- The grid scrolls with the A to Z index staying reachable with the remote.
- The keyboard is fully operable with the arrows and OK, with no pointer required.

## Inventory (2026-12-07, before touching anything)

`evidence/phase-3-library-before.png` is the screen as it stands; `reference/pages/02-library.png`
is the target. Read against `screens/library/{mod,layout,menu}.rs`:

| reference | today |
|---|---|
| `Películas` at 40 px, top-left | `Todos` at 40 — a different word, and it is the TYPE not the library's name |
| five TABS (Películas, Sugerencias, Favoritos, Colecciones, Géneros), active filled | three chips (Tipo, Ordenar, Filtrar) — the tab row does not exist |
| a CONTROL row: `13 de 16`, Aleatorio, Ordenar: Nombre, Filtrar (1), Solo no vistas | Ordenar and Filtrar are the two chips; there is no count, no random, no `unwatched` control |
| a GÉNEROS panel: 24 px label and 64 px chips | genres live inside the Filter menu's rows |
| an A–Z index with `#` and `Ñ` | the rail exists (letters) — needs `#`, `Ñ` and the reference's band |
| a SIX-column grid, posters with a watched check in the accent | five columns of 300x450 (`poster_grid`), watched state is the amber mark |

Two of those are not skins: the tab row (Sugerencias / Colecciones / Géneros as Library VIEWS, not
filters — what does each one query?) and the count + `Solo no vistas` controls, which are query
state the Library already sends but has no control for. Both are decisions before they are code.
