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

- Favoritos and Buscar become destinations of their own in the bar, so this phase also wires the
  routes the bar promises.
- The genre filter is combinable in the mockup: several genres at once. Confirm the intended
  semantics before implementing the query.

## Acceptance

- Captures of the three screens at 1920x1080.
- The grid scrolls with the A to Z index staying reachable with the remote.
- The keyboard is fully operable with the arrows and OK, with no pointer required.
