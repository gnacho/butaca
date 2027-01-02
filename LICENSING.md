# Butaca licensing

Butaca as a whole is distributed under the GNU Affero General Public License, version 3 or (at your
option) any later version: **AGPL-3.0-or-later**. It contains code that other people wrote and
licensed under the GNU General Public License, version 3 or later, and that code keeps its license.
Section 13 of both licenses allows combining the two. In package metadata this is written as
`AGPL-3.0-or-later AND GPL-3.0-or-later`.

| Code | Copyright | License |
|---|---|---|
| Butaca's own code | (c) 2026 gnacho and Butaca contributors | AGPL-3.0-or-later (`LICENSE`) |
| The engine, from Płyń (formerly plx-native), including Butaca's changes to those files | (c) 2026 Gleb Linnik and contributors | GPL-3.0-or-later (`licenses/GPL-3.0.txt`) |
| Code adapted from Native Jelly and Fin Native | (c) 2026 their authors | GPL-3.0-or-later (`licenses/GPL-3.0.txt`) |
| Everything else from third parties | See `THIRD-PARTY-NOTICES.md` | Their own licenses |

## Which license a file has

- A file that says `SPDX-License-Identifier: AGPL-3.0-or-later` is Butaca's own code.
- Everything in `landing/` is Butaca's own work too, except the fonts.
- Any other source file is GPL-3.0-or-later, unless it or `THIRD-PARTY-NOTICES.md` says otherwise.
  Most of them come from Płyń, and changing one of them doesn't change its license.

Some GPL-3.0-or-later files include work by other Butaca contributors, and stay under the license it
was contributed under: `jellyfin/boot.rs`, `jellyfin/client.rs`, `jellyfin/mod.rs` and
`jellyfin/signin.rs` (Justin Robb), and `screens/jf_login.rs` and `tools/xvfb-novnc.sh`
(Jason Meisel).

There is no warranty, to the extent permitted by applicable law. You may use, modify and
redistribute this software, including selling copies, under those terms. The AGPL adds one
condition: if you run a modified version that people use over a network, you must offer them its
source code.

## Earlier versions

Versions up to 0.11.0 were published under GPL-3.0-or-later, and the first ones under MIT. Those
permissions still apply to those versions. The original MIT grant is in
`licenses/Butaca-historical-MIT.txt`.

Vendored headers are not Butaca-owned code. Trademark guidance is separate in `TRADEMARKS.md` and
does not narrow the copyright license.

## Distributing binaries

The LG webOS runtime libraries the application calls (Starfish, ACB, libpf, Mali GLES and
LG's SDL/Wayland/Luna forks) ship with the television's firmware and are never redistributed
here; they are treated as System Libraries under section 1 of both licenses. No custom linking permission
has been granted or is needed.

Before conveying a binary, publish its matching complete source bundle and build instructions
next to that binary, at no additional charge, with clear version-specific directions. Retain the
source access required by section 6(d); do not substitute a moving main-branch link. Include
required dependency sources, patches and configuration, and applicable installation information.
Existing source offers for older releases are not cancelled. No binary is published by this change.
