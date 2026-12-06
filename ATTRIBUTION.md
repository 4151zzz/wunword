# Attribution

This repository's image files are screenshots of KrubOffice itself, the Windows icons, the macOS app icons and the mouse pointer pictures (below). It holds no font files (only the GPL text in `packaging/fonts/`). The macOS app icons
(`packaging/macos/icons/*-macos-1024.png`, packed into `.icns` by `packaging/macos/build-app.sh`)
are made by `packaging/macos/icons/make-mac-icons.sh` from KrubOffice's own
`packaging/macos/icons/kruboffice-macos.svg` and the apps' own icons, each recorded in its
repository's `ATTRIBUTION.md`:

| Used for | Source file | Repository | Licence |
|---|---|---|---|
| KrubOffice | `packaging/macos/icons/kruboffice-macos.svg` (the logo of khiankrub-web `packaging/web/public/icons/krubOffice.svg` on Apple's grid) | this repository | MIT OR Apache-2.0 |
| KhianKrub | `assets/app-icon/khiankrub.svg` | khiankrub-web | MIT OR Apache-2.0 (Thai outline: Sarabun, SIL OFL 1.1) |
| KhitKrub | `assets/app-icon/khitkrub.svg` | khitkrub-web | MIT OR Apache-2.0 (Thai outline: Sarabun, SIL OFL 1.1) |
| PhutKrub | `assets/app-icon/phutkrub.svg` | phutkrub-web | MIT OR Apache-2.0 (Thai outline: Sarabun, SIL OFL 1.1) |

The Start Center draws its logo and app tiles in code (`src/start.rs`) and uses the operating
system's own interface font, read from the system at runtime and never shipped (SF and Thonburi on
macOS, Segoe UI and Leelawadee UI on Windows, the desktop's font through fontconfig on Linux). It
falls back to Sarabun, which the packaging places in the app's `fonts` folder, only when the system
has no Thai font.

Built apps also carry, in their resources:

| File | Author | Source | Licence |
|---|---|---|---|
| `fonts/Sarabun-Regular.ttf`, `fonts/Sarabun-SemiBold.ttf`, `fonts/OFL.txt` | Cadson Demak | google/fonts `ofl/sarabun` (as used by the web apps; the Start Center's Thai fallback) | SIL OFL 1.1 |
| `fonts/Lomaputta.ttf`, `fonts/Lomaputta-Bold.ttf`, `fonts/LICENSE-Lomaputta.txt`, `fonts/LICENSE-GPL-2.0.txt`, `fonts/Lomaputta-src-20100602.tar.gz` (Windows and Linux only) | wd, thaitux.info; based on Loma by Sirichai Lerdvorawut, © NECTEC 2003, modified by TLWG | [thaitux.info/node/582](https://www.thaitux.info/node/582), pinned by khiankrub-web `packaging/web/lomaputta-fonts.json`, put in place by `packaging/lomaputta.py` (KhianKrub's interface font; the macOS app uses the system font) | GNU GPL 2 or later, with the font exception (source shipped beside the fonts) |
| `icons/khiankrub-192.png`, `khitkrub-192.png`, `phutkrub-192.png` | Chanon Sarasuk | the apps' repositories (`assets/app-icon`) | MIT OR Apache-2.0 (Thai outline: Sarabun, SIL OFL 1.1) |

Mouse pointer pictures (`src/pointer.rs`; the same files are in the three apps' repositories):

| File | Author | Source | Licence |
|---|---|---|---|
| `assets/pointers/*.svg` (classic-white, classic-black, gold, big-white, animal-cat, animal-rabbit, animal-chick, animal-elephant) | Chanon Sarasuk with Claude | original drawings made for KrubOffice (2026-11-27), 32 × 32, drawn in SVG | MIT OR Apache-2.0 |
| `assets/pointers/*.png` (the same eight) | Chanon Sarasuk with Claude | rendered from the SVG files at 96 × 96 (headless Chromium) | MIT OR Apache-2.0 |

Screenshots in this repository:

| File | Author | Source | Licence |
|---|---|---|---|
| `docs/images/start-light.png`, `docs/images/start-dark.png` | Chanon Sarasuk | rendered offscreen by `examples/shot.rs` (our own interface, icons and Sarabun) | MIT OR Apache-2.0 (Sarabun: SIL OFL 1.1) |
| `packaging/windows/kruboffice-512.png` | Chanon Sarasuk | copy of khiankrub-web `packaging/web/public/icons/krubOffice-512.png` (the window and taskbar icon) | MIT OR Apache-2.0 |
| `packaging/windows/kruboffice.ico` | Chanon Sarasuk | packed (16–256 px) from `packaging/windows/kruboffice-512.png` | MIT OR Apache-2.0 |
| `packaging/windows/khiankrub.ico`, `khitkrub.ico`, `phutkrub.ico`, `packaging/windows/doc-icons/*-file.svg` | Chanon Sarasuk | Explorer's file icons: a page with each app's icon (`sources/<app>/assets/app-icon/<app>.svg`) at the lower left, drawn and packed (16–256 px) by `packaging/windows/doc-icons/make_doc_icons.js` | MIT OR Apache-2.0 (Thai outline: Sarabun, SIL OFL 1.1) |
