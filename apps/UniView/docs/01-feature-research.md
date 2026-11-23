# UniView — Feature Research & Planning (Step 1)

> Goal: a fast, **fully offline** (zero network code) image & video viewer written in **pure Rust**,
> where **ease of use and flexibility** come first.
>
> Sources studied: **ImageGlass 9**, **IrfanView 4.x**, plus ideas from FastStone Image Viewer,
> XnView MP, nomacs, qView, Honeyview, and the Windows Photos app.

Priority tags used below:
- **[MVP]**: first usable version
- **[V1]**: the first "complete" release
- **[LATER]**: nice to have / advanced
- **[?]**: depends on your answers (see the questions at the end of the chat)

---

## 1. File format support

### 1.1 Raster images
| Format | Notes | Pure-Rust option | Tag |
|---|---|---|---|
| JPEG / JPG / JFIF | incl. progressive, CMYK, EXIF orientation | `zune-jpeg`, `image` | MVP |
| PNG / APNG | APNG = animated | `png`, `image` | MVP |
| GIF (animated) | | `gif` | MVP |
| WebP (still + animated) | | `image-webp` | MVP |
| BMP / DIB / ICO / CUR | ICO: pick the largest size or browse its sizes | `image` | MVP |
| TIFF (multi-page) | page navigation | `tiff` | MVP |
| TGA, PNM/PBM/PGM/PPM, QOI, DDS, Farbfeld | | `image` | MVP |
| HDR (Radiance), OpenEXR | tone-mapping / exposure control | `image`, `exr` | V1 |
| AVIF | still + animated | `rav1d` (Rust port of dav1d) | V1 |
| JPEG XL (JXL) | | `jxl-oxide` (pure Rust) | V1 |
| HEIC / HEIF | iPhone photos; **no mature pure-Rust decoder yet** | OS codec (WIC) or libheif | [?] |
| PSD / PSB | flattened composite | `psd` crate | V1 |
| SVG / SVGZ | vector, re-render on zoom | `resvg` (pure Rust) | MVP |
| Camera RAW (CR2, CR3, NEF, ARW, DNG, ORF, RW2, RAF…) | show embedded preview fast, full decode optional | `rawler` / `rawloader` | V1 |
| JPEG 2000 (JP2/J2K) | | `jpeg2k` (C) or OS codec | LATER |
| PCX, XCF, KRA, ORA, WBMP, XPM, SGI, PIC… | legacy and editor formats | various / custom | LATER |
| PDF / EPS (first page or pages as images) | IrfanView supports this via plugin | `pdfium` (C) / skip | LATER [?] |

### 1.2 Animated / multi-frame
- Play/pause, step frame by frame (← →), speed control, loop on/off **[MVP]**
- Frame counter and per-frame delay shown in the status bar **[V1]**
- Export one frame or all frames as images **[V1]** (ImageGlass)
- Browse multi-page TIFF and multi-size ICO pages **[MVP]**

### 1.3 Video & audio
| Container / codec | Notes | Tag |
|---|---|---|
| MP4, MKV, WebM, MOV, AVI, M4V | containers | [?] |
| H.264, H.265/HEVC, VP8, VP9, AV1 | AV1 is the only one with a real Rust decoder (`rav1d`) | [?] |
| Audio tracks (AAC, MP3, Opus, Vorbis, FLAC) | `symphonia` = pure-Rust audio decoding | [?] |

> ⚠️ **Key technical decision:** no pure-Rust H.264/HEVC/VP9 decoders are mature. Realistic options:
> 1. **OS decoders via Rust bindings** (Windows Media Foundation through `windows-rs`): the code is all
>    Rust, there's no C in our dependencies, decoding is hardware-accelerated, and it works offline. Windows only.
> 2. **FFmpeg via `ffmpeg-next`**: decodes every format, cross-platform, but brings in a C library.
> 3. **libmpv** (C): an excellent player engine, but heavy.
> 4. **AV1/WebM only, in pure Rust**: very limited.

Video player features (ImageGlass/IrfanView have only basic playback; we can do better):
- Play/pause (Space), seek bar, ±5s / ±1 frame stepping, volume, mute **[MVP-video]**
- Playback speed 0.25×–4×, A-B loop, loop the whole file **[V1]**
- Save the current frame as an image (snapshot) **[V1]**
- Embedded subtitle tracks and audio track switching **[LATER]**
- Thumbnails on the seek bar when hovering **[LATER]**

---

## 2. Viewing & navigation (the core experience)

### 2.1 Opening
- Open from the command line / "Open with" / double-click on a file **[MVP]**
- Drag & drop files or folders onto the window **[MVP]**
- Paste an image from the clipboard (Ctrl+V), which opens it as an unsaved image **[MVP]**
- Open a folder, which loads every supported file in it **[MVP]**
- Recent files and recent folders list **[V1]**
- Open multiple files and folders as one "playlist" **[V1]**
- Include subfolders (recursive) as a toggle **[V1]**
- Startup: open the last session or folder again **[V1]**

### 2.2 Navigation
- Next/previous with ← → / PageUp / PageDown / mouse wheel / mouse side buttons **[MVP]**
- First/last with Home / End **[MVP]**
- Go to image # (Ctrl+G) **[V1]**
- Loop at the end of the folder, or stop **[MVP]**
- Random image (shuffle) **[V1]**
- Jump to the next/previous **folder** (IrfanView) **[V1]**
- Sort by name (natural sort: `img2 < img10`), date modified/created, date taken (EXIF), size, type, random; ascending/descending **[MVP]**
- Filter by type (images only / videos only / specific extensions) **[V1]**
- Auto-reload when the file changes on disk; follow new files added to the folder (file watcher) **[V1]** (ImageGlass)

### 2.3 Zoom & pan
- Zoom modes: **Auto** (fit if larger, 100% if smaller), **Fit to window**, **Fill/crop to window**,
  **Fit width**, **Fit height**, **Actual size 100%**, **Lock zoom level** across images **[MVP]**
- Ctrl+wheel or plain wheel zoom (configurable), zoom toward the cursor **[MVP]**
- Fixed zoom steps plus free zoom; zoom % box you can type into **[V1]**
- Pan by drag, arrow keys when zoomed, and scrollbars (optional) **[MVP]**
- "Keep zoom & position" when switching images, which is useful for comparing **[V1]** (FastStone)
- Magnifier loupe on hold (e.g. hold Z) **[LATER]**
- Interpolation choice: nearest (pixel art), bilinear, high-quality (Lanczos/Mitchell); auto-switch to nearest above 400% **[MVP]**
- GPU rendering, smooth zoom animation **[MVP]**

### 2.4 Orientation
- Rotate 90° CW/CCW, 180°; flip horizontal/vertical: view only, or saved **[MVP]**
- Auto-rotate from EXIF orientation **[MVP]**
- **Lossless JPEG rotate/crop** (IrfanView's signature feature) **[V1]**

### 2.5 Window modes
- Normal window, **fullscreen** (F11 / double-click), **frameless/borderless** (ImageGlass) **[MVP]**
- Window fits to the image size (auto-resize window) **[V1]**
- Always on top **[V1]**
- Slideshow mode (see §4) **[MVP]**
- Remember window size, position and monitor **[MVP]**
- Multiple windows or instances vs. a single instance (configurable) **[V1]**

### 2.6 Background & display
- Background: theme color, custom color, black, white, **checkerboard for transparency** **[MVP]**
- Show/hide every UI element: toolbar, thumbnail strip, status bar, menus (a "zen" mode) **[MVP]**
- Color management: apply the embedded ICC profile to sRGB or the monitor profile **[V1]** (`qcms`/`lcms2`)
- View individual color channels (R, G, B, A) **[V1]** (ImageGlass)
- HDR / exposure slider for EXR and HDR **[LATER]**

---

## 3. Thumbnails & browsing

- **Thumbnail strip** (bottom or side, resizable, can hide) **[MVP]** (ImageGlass gallery)
- **Full thumbnail browser / grid** (IrfanView Thumbnails, XnView): folder tree, multi-select, sort **[V1]**
- Video thumbnails (first frame or a middle frame) **[V1/?]**
- Thumbnail cache on disk (local only, can be cleared, location configurable) **[V1]**
- Select multiple files to copy, move, delete or batch process **[V1]**
- Contact sheet / print index **[LATER]** (IrfanView)

---

## 4. Slideshow
- Start/pause with a configurable interval **[MVP]**
- Order: sorted / random; loop **[MVP]**
- Transitions (fade, none) **[V1]**
- Show/hide the overlay (file name, counter) **[V1]**
- Videos in a slideshow play to the end, or for N seconds **[V1/?]**
- Per-folder recursive slideshow **[V1]**

---

## 5. Information panels
- **Status bar**: name, index (12/340), resolution, file size, zoom %, color depth, date **[MVP]**
- **Info / properties panel**: full path, size, dimensions, DPI, bit depth, format, created/modified dates **[MVP]**
- **EXIF / IPTC / XMP viewer** (camera, lens, ISO, shutter, aperture, GPS coordinates shown as text only, never a map) **[V1]**
- **Histogram** (RGB + luminance) **[V1]** (IrfanView)
- **Color picker**: hover/click a pixel and show its color as HEX/RGB/HSL/CMYK, then copy it **[V1]** (ImageGlass)
- Pixel grid overlay at high zoom **[LATER]**
- Ruler / selection-size readout **[LATER]**
- Video info: codec, bitrate, fps, duration, tracks **[MVP-video]**

---

## 6. File management
- Rename (F2, inline) **[MVP]**
- Delete to Recycle Bin (Del), permanent delete (Shift+Del), with confirmation configurable **[MVP]**
- Copy to / Move to folder, with "favorite destinations" hotkeys (e.g. 1–9 to move to a preset folder), which suits **sorting photos** **[V1]**
- Copy the file / copy the image data / copy the path to the clipboard **[MVP]**
- Open the containing folder in Explorer, with the file selected **[MVP]**
- Set as desktop wallpaper (centered/stretched/fill) **[V1]**
- Open with / edit in an external app (configurable list) **[V1]** (ImageGlass)
- Print (with fit/size options) **[LATER]**
- Undo the last delete or move **[V1]** (a safety net matters for ease of use)
- File associations: register as the default viewer for chosen types **[V1]**

---

## 7. Basic editing (IrfanView territory)
Kept light: this is a viewer first.

- **Crop** (free / fixed aspect ratio / exact pixels) **[V1]** (ImageGlass crop tool)
- **Resize / resample** (by %, pixels, keep aspect; Lanczos etc.) **[V1]**
- Canvas size / add border **[LATER]**
- Rotate by an arbitrary angle / straighten **[LATER]**
- Adjust brightness, contrast, gamma, saturation, hue **[V1]**
- Auto-adjust colors / auto levels **[LATER]**
- Grayscale, sepia, negative/invert **[V1]**
- Sharpen, blur **[LATER]**
- Red-eye removal **[LATER]**
- Text / watermark overlay **[LATER]**
- Reduce color depth / palette **[LATER]**
- Undo/redo for edits **[V1]**
- **Save / Save As / Convert** to another format with quality options (JPEG quality, PNG compression, WebP lossless/lossy) **[V1]**
- Strip metadata on save (privacy) **[V1]**

---

## 8. Batch tools (IrfanView's power feature)
- **Batch convert** (format + options) **[V1]**
- **Batch rename** with patterns (`photo_###`, date taken, counters) **[V1]**
- Batch resize / rotate / apply adjustments **[LATER]**
- Preview the results before running; progress bar; cancel **[V1]**
- Optional: run from the command line without the GUI **[LATER]**

---

## 9. Compare mode
- Two to four images side by side with **synchronized zoom & pan** **[V1]** (FastStone, nomacs)
- Flicker toggle between two images (A/B) **[LATER]**
- Difference overlay **[LATER]**

---

## 10. Customization & ease of use (the main differentiator)
- **Fully remappable keyboard shortcuts** plus mouse actions (wheel, double-click, middle-click, side buttons) **[MVP]**
- Sensible defaults that work immediately with **zero configuration** **[MVP]**
- **Command palette** (Ctrl+Shift+P / Ctrl+K): search any action by name, which makes every feature discoverable without menus **[V1]**
- Right-click context menu with the most common actions **[MVP]**
- Customizable toolbar (pick buttons, choose its position, hide it) **[V1]**
- Themes: dark / light / follow the system; accent color; custom theme file **[MVP → V1]**
- UI scaling / high-DPI support **[MVP]**
- Settings stored in a single human-readable **TOML** file plus a settings window **[MVP]**
- **Portable mode** (settings next to the exe) or installed mode **[V1]**
- Languages / localization (incl. RTL such as Arabic) **[LATER/?]**
- Help overlay listing the shortcuts (F1 or `?`) **[MVP]**
- First-run hint, kept minimal **[V1]**

---

## 11. Performance (all of these viewers live or die by speed)
- Starts instantly (target: under 150 ms to the first pixel for a normal JPEG) **[MVP]**
- **Preloads next/previous images** in the background (ImageGlass "ImageBooster") **[MVP]**
- Decodes on background threads; the UI never freezes **[MVP]**
- Memory budget for the image cache (configurable) **[V1]**
- Tiled / downscaled decoding for huge images (e.g. 20000×20000, gigapixel) **[V1]**
- Shows the embedded preview first for RAW and large JPEGs, then swaps in the full image **[V1]**
- Small binary, low idle CPU **[MVP]**

---

## 12. Offline & privacy guarantee
- **No networking crates at all** (`reqwest`, `hyper`, `ureq`, `tokio-net`… are banned and checked by `cargo-deny` in CI) **[MVP]**
- No update checker, telemetry, crash upload or online help links **[MVP]**
- No remote resources in SVG (`resvg` with external loading disabled) **[MVP]**
- All caches and settings are local, and you can see and clear them **[MVP]**
- Optional: a "Privacy" section in About that states this plainly **[V1]**

---

## 13. Extras worth considering
- Screen capture (IrfanView) **[LATER/?]**
- Scanner import (TWAIN/WIA) **[LATER/?]**
- Archive browsing: view images inside ZIP/CBZ/RAR/7z (comics), plus **manga/comic reading mode**: two-page spread, right-to-left **[LATER/?]**
- Panorama / 360° viewer **[LATER]**
- Tagging / star ratings / favorites (saved in XMP sidecars or a local DB) **[LATER/?]**
- Duplicate finder **[LATER]**
- OCR (fully offline) **[LATER]**

---

## 14. Rust technology candidates (for the next planning step)
| Area | Candidates |
|---|---|
| GUI | `egui/eframe` (fast to build, immediate mode), `iced` (Elm-style, polished), `slint` (declarative), custom `winit` + `wgpu` |
| Rendering | `wgpu` (GPU textures, zoom, filters in shaders) |
| Image decoding | `image`, `zune-*`, `jxl-oxide`, `resvg`, `rawler`, `psd`, `rav1d` |
| Metadata | `kamadak-exif`, `little_exif`, `img-parts` |
| Color management | `qcms` (pure Rust), `lcms2` |
| Video | Media Foundation via `windows-rs`, or `ffmpeg-next` / libmpv |
| Audio | `symphonia` + `cpal` |
| File watching | `notify` |
| Trash | `trash` crate |
| Clipboard | `arboard` |
| Settings | `serde` + `toml`, `directories` |
| Offline enforcement | `cargo-deny` bans list |
