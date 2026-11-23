# UniView v1 — Product & Technical Plan

> **Scope decisions (from Q&A, 2026-11-23)**
> - **Windows only** for now.
> - **Rust first**: use a non-Rust component only where pure Rust would limit the app (and isolate it behind a trait).
> - **Images only** in v1. Video is deferred, but the architecture leaves room for it.
> - **No editing tools** (no crop/resize/draw). Instead: **live photo adjustments** (sharpness, clarity, curves, …) applied on the GPU, which you can **save** as a copy or over the original when leaving the photo (§1.4.1).
> - **Slideshow** is in v1.
> - **English only** UI.
> - **No installer yet**: the program is built and run from this folder; packaging comes later on request.
> - **No sorting UI.** Files open in natural filename order (as Explorer shows them); Next/Prev walks the folder.
> - **Minimal UI** with a few clickable **square buttons**.
> - Colors: **dark green + golden yellow**.

---

## 1. Feature list for v1

### 1.1 Opening
- Open via double-click / "Open with" / command-line argument
- Drag & drop a file or folder onto the window
- Ctrl+O file dialog
- Ctrl+V pastes an image from the clipboard
- Opening a file loads its **whole folder** in the background; the clicked image shows first and instantly
- Empty-window state: logo + "Drop an image here or press Ctrl+O"

### 1.2 Navigation
- Next / Previous: **→ ←**, **PageDown / PageUp**, mouse side buttons, left/right edge click, on-screen buttons
- First / Last: **Home / End**
- Wraps around at the end of the folder (setting: wrap / stop)
- Fixed order: natural filename sort (`img2` before `img10`), same as Explorer
- Folder is watched: added, deleted or renamed files update the list live; if the current file changes on disk, it reloads

### 1.3 Viewing
- Zoom modes: **Auto** (fit large images, 100% for small ones; the default), **Fit**, **Fill**, **100%**
- **Mouse wheel** zooms in/out around the mouse pointer (Ctrl+wheel and touchpad pinch too); `+` `-` zoom around the centre; double-click toggles Fit ↔ 100%
- Drag to pan; smooth animated zoom
- Pixel-art friendly: nearest-neighbour above 400% zoom, high-quality filtering below it
- Rotate view 90° (R / Shift+R) and flip (H): **view only**, never written to the file
- EXIF auto-orientation
- Animated GIF / WebP / APNG / AVIF playback; Space pauses; `,` `.` step frames
- Multi-page TIFF / multi-size ICO: Ctrl+PageUp/PageDown changes the page
- Transparency shown on a subtle checkerboard (toggle)
- Embedded ICC color profile converted to sRGB
- **Fullscreen** (F11 / F / double-click when in Fit) and **frameless** mode
- Status overlay (toggle with I): `name · 12 / 340 · 6000×4000 · 4.2 MB · 33%`

### 1.4 Photo adjustments (the "Adjust" panel)
Non-destructive and GPU-rendered in real time. Nothing is ever written to the image file.

| Group | Controls |
|---|---|
| Light | Exposure, Contrast, Highlights, Shadows, Whites, Blacks |
| Color | Temperature, Tint, Vibrance, Saturation |
| Detail | **Sharpness** (unsharp mask: amount + radius), **Clarity** (local mid-tone contrast), Dehaze |
| **Curves** | Interactive curve editor: RGB master + R / G / B channels; draggable points; presets (Linear, Medium contrast, Strong contrast, Fade) |
| Effects | Vignette, Grayscale toggle |
| Tools | Histogram (live, updates with the adjustments), **Before/After**: hold `\` or press the split-view button, Reset all (Ctrl+R), reset one slider (double-click it) |

Behaviour:
- Adjustments **reset when you move to the next image** by default (after the save prompt below). Setting: "Keep adjustments across images", useful for viewing a whole shoot with the same look.
- **Presets**: save the current adjustments under a name and apply them in one click (stored in the local settings).
- Keyboard: `A` opens/closes the panel.

### 1.4.1 Saving adjusted photos
When the current photo has adjustments and you go **Next / Previous / First / Last**, open another file, or **close the app**, a small dialog appears:

```
┌ Save adjustments to IMG_2041.jpg? ───────────────────────┐
│  [ Save a copy ]   [ Replace original ]   [ Don't save ]  │
│                                              [ Cancel ]   │
└───────────────────────────────────────────────────────────┘
```
- **Save a copy** writes `name-copy-HHMMSS.ext` into the same folder (local time of saving, e.g. `IMG_2041-copy-153207.jpg`). If that name already exists, it adds `-2`, `-3`, …
- **Replace original** overwrites the file. For safety, the original is first moved to the **Recycle Bin**, so it can always be restored. The new file is written to a temp file and then swapped in, so a crash can never leave a half-written photo.
- **Don't save** discards the adjustments and continues.
- **Cancel** (or Esc) stays on the photo with the adjustments kept.
- `Ctrl+S` triggers the same dialog at any time; `Enter` = Save a copy (the safest default).
- Then the requested action continues (the next photo opens, or the app closes). A newly saved copy joins the folder list, but navigation continues to the photo you asked for.

Saving details:
- The output is rendered at **full resolution** with the same GPU shaders as the preview, so the saved file matches what you saw.
- Same format as the original where we can encode it: JPEG (quality 95, original chroma subsampling where possible), PNG, WebP, TIFF, BMP, TGA, QOI, JXL (later).
- EXIF metadata is kept (orientation is reset to "normal" because the pixels are already upright), and the ICC profile is embedded.
- Formats we can't write (RAW, HEIC, PSD, SVG, AVIF): **Replace** is disabled with a tooltip explaining why, and **Copy** is saved as a high-quality JPEG (or PNG if the image has transparency).
- Animated and multi-page images: **Copy** saves the current frame as PNG; **Replace** is disabled.
- With "Keep adjustments across images" on, the dialog has a checkbox **"Do the same for the rest of this session"** so a whole shoot can be processed without a dialog for every photo.

### 1.5 Small file actions (operational only, no editing)
- Delete → Recycle Bin (**Del** key, trash button, or right-click menu), with **Undo** (Ctrl+Z restores it)
- Delete confirmation dialog: **Enter** = delete, **Esc** = cancel. "Always ask before deleting" can be switched off in the dialog itself and back on from the right-click menu ("Ask before deleting"); the choice is saved in the settings file
- Copy image (Ctrl+C), copy file path (Ctrl+Shift+C)
- Show in Explorer (Ctrl+E)
- Open with… (configurable external app)
- Set as wallpaper
- Image info panel: dimensions, file size, format, bit depth, color profile, dates, EXIF (camera, lens, ISO, shutter, aperture, focal length; GPS shown as text only)

### 1.5.1 Slideshow
- Start/stop: **F5**, the ▶︎ slideshow button, or right-click → Slideshow. Starts from the current photo and goes fullscreen.
- Interval: 3 s by default; `+` / `-` change it while running (1–60 s); Space pauses and resumes.
- Order: folder order. Loop at the end (setting: loop / stop).
- Fade transition (setting: fade / none).
- A small overlay with the name and counter appears briefly, then hides; moving the mouse shows the controls.
- Esc stops and returns to the previous window mode. Opening the Adjust panel pauses the slideshow.
- Animated images play through at least one full loop before advancing.

### 1.6 Ease of use
- Works with **zero configuration**; every action is in the right-click menu and has a shortcut
- `F1` / `?` shows a shortcut overlay
- Settings window plus a readable `settings.toml`
- All shortcuts and mouse actions can be remapped
- Remembers window size, position, monitor and maximized state
- Single-instance (opening another file reuses the window; can be turned off)
- High-DPI and per-monitor scaling
- **Portable mode**: if `uniview.toml` sits next to the exe, everything is stored there

### 1.7 Offline guarantee
- No network crates; `cargo-deny` **bans** `reqwest`, `hyper`, `ureq`, `curl`, `native-tls`, `rustls`, etc., so the build fails if one sneaks in through a dependency
- No updater, telemetry or crash upload; SVG external-resource loading disabled
- "About" states: *UniView never connects to the internet.*

### 1.8 Explicitly out of v1
Video · editing tools (crop/resize/draw) · sorting · thumbnail grid browser · batch tools · compare mode · archives/comics · printing · other languages · installer.

---

## 2. UI design

### 2.1 Layout
```
┌──────────────────────────────────────────────────────────────┐
│ ▣ UniView — IMG_2041.jpg                          ─  ▢  ✕   │  ← thin custom title bar (dark green)
├──────────────────────────────────────────────────────────────┤
│                                                ┌───────────┐ │
│                                                │  ADJUST   │ │
│                                                │ Exposure ─●──│
│                  [ the image ]                 │ Contrast ──●─│
│                                                │ Sharpness ●──│
│                                                │ Clarity  ─●──│
│                                                │ ┌ Curves ─┐ │
│ IMG_2041.jpg · 12/340 · 6000×4000 · 33%        │ │   ╱     │ │
│                                                │ └─────────┘ │
│      ┌───┬───┬───┬───┬───┬───┬───┬───┬───┐     │ [Reset]     │
│      │ ◀ │ ▶ │ ⤢ │1:1│ ⟳ │ ◐ │ ⓘ │ ⧖ │ ⛶ │     └───────────┘ │
│      └───┴───┴───┴───┴───┴───┴───┴───┴───┘                   │
└──────────────────────────────────────────────────────────────┘
```

- **Floating square-button bar** at the bottom center: 40×40 px buttons, 6 px corner radius, icon only, tooltip with the shortcut on hover.
  Buttons: **Prev · Next · Fit · 100% · Rotate · Adjust · Info · Slideshow · Delete · Fullscreen** (10 buttons; the user can hide or reorder them). The Adjust button shows a small gold dot when the photo has unsaved adjustments.
- The bar and status text **fade out after 2 s of no mouse movement** and fade back in on movement, so the image gets the whole screen.
- Large invisible click zones on the left and right edges (25% of the width) act as Prev/Next, with a faint arrow appearing on hover.
- The Adjust and Info panels slide in from the right as overlays (the image doesn't jump); the image can optionally shrink to fit beside them.

### 2.2 Color scheme
| Token | Hex | Use |
|---|---|---|
| `bg.canvas` | `#0A1F19` | behind the image (near-black green) |
| `bg.surface` | `#0F3D2E` | title bar, panels |
| `bg.raised` | `#145A42` | buttons (idle) |
| `bg.hover` | `#1C6E51` | button hover |
| `gold` | `#D4A72C` | accent: active button, slider thumb, focus ring, curve line |
| `gold.bright` | `#F2C94C` | highlights, pressed glow |
| `gold.deep` | `#9C7A1E` | pressed state, borders |
| `text` | `#F3EBD3` | primary text (warm ivory) |
| `text.muted` | `#8FAE9E` | secondary text, inactive icons |
| `danger` | `#C0503A` | delete confirmations only |

Rule: green carries the structure, **gold is used sparingly** for what is active or interactive, so it always means "this is on / this is where you are".
The canvas background can be changed (black / gray / white / checkerboard) because neutral backgrounds matter when judging photos.

### 2.3 Logo
Files in [`assets/logo/`](../assets/logo/):
- `uniview-icon.svg`: the main app icon (golden **U** framing a small landscape, viewfinder corners, dark-green tile)
- `uniview-icon-small.svg`: a simplified version for 16–32 px (taskbar, title bar, Explorer)
- `uniview-wordmark.svg`: logo plus the "UniView" name, for the About screen

The `.ico` file (16/24/32/48/64/128/256) is generated from these at build time.

---

## 3. Technical architecture

### 3.1 Stack decisions
| Concern | Choice | Why |
|---|---|---|
| Encoding (saving adjusted photos) | `image` encoders + `jpeg-encoder`, `png`, `image-webp`; `img-parts` to carry EXIF/ICC across | Pure Rust |
| Window & UI | **egui + eframe** (wgpu backend) | Fastest route to a polished, custom-styled minimal UI; easy custom widgets (curve editor, square buttons); mature |
| Image rendering & adjustments | **Custom wgpu render pipeline** embedded in egui via a paint callback | GPU zoom/pan, mipmaps, and every adjustment done in **WGSL shaders** so sliders feel instant on 50 MP photos |
| Common decoding | `image` + `zune-jpeg` + `png`, `gif`, `image-webp`, `tiff` | Pure Rust, fast |
| JPEG XL | `jxl-oxide` | Pure Rust |
| AVIF | `image` with the `avif-native` feature (dav1d), or `rav1d` | Rust port preferred; fall back to WIC |
| SVG | `resvg` | Pure Rust; re-rasterized at the current zoom so it stays sharp |
| Camera RAW | `rawler` (embedded preview first, full decode in the background) | Pure Rust |
| PSD | `psd` crate (composite image) | Pure Rust |
| **HEIC / HEIF** + fallback formats | **Windows Imaging Component (WIC)** via the `windows` crate | No mature pure-Rust HEVC decoder. WIC is built into Windows (HEIC needs the free "HEIF/HEVC Image Extensions"). It's also a universal fallback for any format with an installed codec |
| Color management | `qcms` | Pure Rust ICC transforms |
| EXIF | `kamadak-exif` | Pure Rust |
| Folder watching | `notify` | |
| Recycle Bin | `trash` | |
| Clipboard | `arboard` | |
| Natural sort | `natord` (Explorer-compatible comparison via `StrCmpLogicalW` is also an option) | |
| Settings | `serde` + `toml` + `directories` | |
| Single instance | named mutex + named pipe (local IPC only, no sockets) | |
| Logging | `tracing` to a local log file | |

### 3.2 Module layout (crates in one workspace)
```
uniview/
├─ crates/
│  ├─ uv-app        # eframe app: UI, input, state, settings window
│  ├─ uv-render     # wgpu pipeline: textures, tiling, mipmaps, adjustment shaders, histogram compute
│  ├─ uv-decode     # Decoder trait + format backends (pure-Rust first, WIC fallback)
│  ├─ uv-library    # folder scanning, natural order, file watcher, preload/cache manager
│  ├─ uv-meta       # EXIF / ICC / file info
│  └─ uv-platform   # Windows glue: WIC, wallpaper, shell "show in Explorer", single-instance, file associations
├─ assets/          # logo, icons (SVG → rasterized at build)
├─ docs/
└─ deny.toml        # the network-crate ban list
```
Each decoder implements one trait, `Decoder { fn probe(..) ; fn decode(..) -> Frames }`. That keeps the WIC (non-Rust) part swappable and leaves room to add video later as another source type.

### 3.3 Performance design
- **Instant first image**: decode the requested file before scanning the folder; scan in the background.
- **Preload ring**: the next 2 and previous 1 images are decoded and uploaded to the GPU ahead of time, so Next feels instant.
- **Memory budget** (default 1 GB, configurable) with LRU eviction.
- **Large images**: images bigger than the GPU max texture size (16384) are split into tiles; a downscaled preview shows first.
- **Adjustments pipeline** (GPU, per frame, only when something changes):
  `decode → linearize (ICC→sRGB→linear) → exposure / WB / tone → curves (1D LUT texture) → clarity (large-radius blur, mid-tone mask) → sharpness (small-radius unsharp mask) → saturation / vibrance → vignette → display`
  The blur passes are computed once per image and radius and cached in textures, so slider drags stay at 60 fps or more.
- **Histogram** computed with a wgpu compute shader on the adjusted output.

### 3.4 Formats in v1
JPEG, PNG/APNG, GIF, WebP, BMP, ICO/CUR, TIFF (multi-page), TGA, PNM, QOI, DDS, HDR, EXR, **AVIF, JXL, HEIC/HEIF, SVG, PSD**, and **camera RAW** (CR2/CR3/NEF/ARW/DNG/ORF/RW2/RAF…), plus anything else WIC can decode.

---

## 4. Milestones
| # | Milestone | Done when |
|---|---|---|
| M0 | Project skeleton | Workspace, CI build, `cargo-deny` network ban, themed empty window with logo, icon embedded in the exe |
| M1 | Core viewer | Open file/folder, Next/Prev in natural order, Fit/100%/zoom/pan, JPEG/PNG/GIF/WebP/BMP, square-button bar, auto-hide |
| M2 | Speed | Preload ring, background decoding, memory budget, folder watcher, large-image tiling |
| M3 | All formats | Animation, multi-page, SVG, AVIF, JXL, RAW, PSD, HEIC + WIC fallback, ICC, EXIF orientation |
| M4 | Adjust panel | GPU pipeline: light/color sliders, sharpness, clarity, curves editor, histogram, before/after, presets |
| M5 | Save adjustments | Leave/close prompt, Save a copy (`name-copy-HHMMSS`), Replace (Recycle Bin backup + atomic swap), full-res render, metadata kept |
| M6 | Polish | Slideshow, info panel, file actions + undo delete, settings window, remappable keys, fullscreen/frameless, single instance, portable mode |
| M7 | Finalize | Performance pass, testing on a big set of sample images. Runs from this folder via `cargo run --release` / `target\release\uniview.exe` |
| — | Installer | Inno Setup: `installer/build-installer.ps1` → `installer/Output/UniView-Setup-<version>.exe` |

---

## 5. Decisions log
| Date | Decision |
|---|---|
| 2026-11-23 | Windows only; Rust first, non-Rust only where Rust would limit the app (WIC for HEIC/fallback) |
| 2026-11-23 | Images only in v1; video deferred |
| 2026-11-23 | No editing tools; live adjustments with a save prompt (copy `name-copy-HHMMSS` / replace / don't save) on leaving or closing |
| 2026-11-23 | No sorting; natural filename order |
| 2026-11-23 | Minimal UI with square buttons; dark green + golden yellow |
| 2026-11-23 | Slideshow included in v1 |
| 2026-11-23 | English only |
| 2026-11-23 | Mouse wheel = zoom at the pointer (not navigation) |
| 2026-11-23 | Installer (Inno Setup), publisher "Neowave": all users (Program Files, default) or only me; folder is choosable; Start menu + optional desktop shortcut; every image type ticked for "Open with" registration, then offer to open Windows Default Apps (Windows blocks setting defaults silently) |
| 2026-11-23 | No installer for now; run from the project folder |
