# UniApps Design Language

**Reference app: UniView.** Every UniApps app should match this look when it is redesigned.
The values here come from UniView's code ([`apps/UniView/src/theme.rs`](../apps/UniView/src/theme.rs)) and its logo files.
If UniView's theme changes, update this file and [`shared/design/tokens.json`](../shared/design/tokens.json) along with it.

---

## 1. The core idea

> **Dark green holds the structure. Golden yellow marks what is active or interactive.**

- **Green** is used for backgrounds, panels, bars and buttons. It should feel calm and stay in the background.
- **Gold** is used sparingly: for the current item, the hovered or focused control, slider thumbs and highlights. Gold always means *"this is on"* or *"this is where you are"*. If gold is everywhere, it stops meaning anything.
- **Text** is a warm ivory, not pure white.
- **Red** is only for destructive actions (Delete, Erase, Remove). Never use it for decoration.
- **Dark theme only.** There is no light theme.

---

## 2. Color palette

### 2.1 Interface colors

| Token | Hex | Swatch | Use |
|---|---|---|---|
| `bg.canvas` | `#0A1F19` | near-black green | The deepest layer: behind content (image, video, list area), text fields |
| `bg.surface` | `#0F3D2E` | dark green | Title bar, side panels, dialogs, toasts, floating bars |
| `bg.raised` | `#145A42` | green | Buttons and controls at rest, alternating rows |
| `bg.hover` | `#1C6E51` | lighter green | Buttons and controls on hover |
| `gold` | `#D4A72C` | golden yellow | Main accent: hover outline, focus ring, current item, links, slider thumb, dialog titles |
| `gold.bright` | `#F2C94C` | bright gold | Highlights: primary button label, pressed glow, keyboard-shortcut text, checkmarks |
| `gold.deep` | `#9C7A1E` | dark gold | Pressed state, selected-text background, borders of panels and dialogs |
| `text` | `#F3EBD3` | warm ivory | Main text |
| `text.muted` | `#8FAE9E` | gray-green | Secondary text, details, inactive icons, taglines |
| `danger` | `#A8402E` | brick red | Destructive confirm button (idle) |
| `danger.hover` | `#C0503A` | lighter red | Destructive confirm button (hover) |

Layer order, from deepest to highest: **canvas → surface → raised → hover**. Each step is a little lighter.

### 2.2 Brand gradients (icons and logos only)

| Name | From → To | Direction | Use |
|---|---|---|---|
| Tile green | `#17634A` → `#0A2A20` | top-left → bottom-right | App icon background tile |
| Gold | `#F6D365` → `#C9961E` | top → bottom | The golden letter/shape in icons, "Uni" in wordmarks |
| Leaf green | `#3FA57A` → `#1E6B4E` | top → bottom | Secondary shapes inside an icon |
| Wordmark background | `#0B2B22` | flat | Behind the wordmark banner |

Gradients are for branding only. The app interface uses the flat colors in 2.1.

### 2.3 Overlays and transparency

| Use | Value |
|---|---|
| Dim the screen behind a dialog | black at 55–60% opacity (`#000000` alpha 140–150) |
| Dim behind a drop zone ("Drop to open") | black at 47% (alpha 120) |
| Floating bar / status pill over content | `bg.surface` at 84–90% opacity (alpha 215–230) |
| Fading controls | multiply the color's opacity; never switch to another color |

### 2.4 Contrast (readability)

Contrast ratios checked against the WCAG guideline (4.5 or more for normal text, 3 or more for large text and icons):

| Text color | on canvas | on surface | on raised | on hover |
|---|---|---|---|---|
| `text` | 14.4 ✅ | 10.2 ✅ | 6.9 ✅ | 5.2 ✅ |
| `gold.bright` | 10.8 ✅ | 7.7 ✅ | 5.1 ✅ | 3.9 large only |
| `gold` | 7.7 ✅ | 5.4 ✅ | 3.6 large only | 2.8 ❌ |
| `text.muted` | 7.1 ✅ | 5.0 ✅ | 3.4 large only | 2.6 ❌ |

Rules that follow from this:
- On buttons (`bg.raised`), write labels in `text` or `gold.bright`, not `gold` or `text.muted`.
- Use `text.muted` only on canvas or surface.
- `text` on `gold.deep` is 3.4, so selected-text highlight is fine but don't put body text on gold.deep.
- `text` on `danger` is 5.1 ✅.

---

## 3. Component states

| State | Background | Border | Label / icon |
|---|---|---|---|
| Idle | `bg.raised` | none | `text` |
| Hover | `bg.hover` | 1 px `gold` | `text` |
| Pressed / active | `gold.deep` | — | `text` |
| Current / selected (e.g. the open tab, the toggled-on button) | `bg.raised` or `bg.hover` | 1.5 px `gold` | `gold.bright` |
| Disabled | `bg.raised` | none | `text.muted` at 45% opacity |
| Primary action (e.g. "Open image…") | `bg.raised` → `bg.hover` on hover | 1 px `gold` | `gold.bright` |
| Destructive confirm | `danger` → `danger.hover` on hover | 1.5 px `gold.bright` when focused | `text` |
| Unsaved-changes marker | small `gold` dot on the button | — | — |

Panels and dialogs: `bg.surface` fill with a 1 px `gold.deep` border. Dialog titles in `gold`, body in `text`, details in `text.muted`.

More rules, so the other apps' controls follow UniView too:

| Element | Look |
|---|---|
| Tabs, chips, list rows: selected | `bg.raised` fill, 1.5 px `gold` outline, label in `gold.bright` (a list row may use a 3 px `gold` bar on its left edge instead of the outline) |
| Tabs, chips, list rows: hover | `bg.hover` fill, `text` label (chips also get a 1 px `gold` outline) |
| Round play / pause button | Same as primary action: `bg.raised` circle, 1.5 px `gold` ring, `gold.bright` icon |
| Slider | Empty track `bg.hover`, filled part `gold`, knob `gold.bright` |
| Progress bar | Track `bg.hover` (or canvas at 40% on a button), fill `gold` / `gold.bright` |
| "LIVE", "NEW", current-time badges | `gold` fill with `bg.canvas` text (live means "on") |
| Info badges over pictures (rating, duration, PAUSED) | `bg.surface` at 85–90% opacity, `text` label |
| Finished / saved | `gold.deep` fill, `text` label |
| Failed, error messages | `gold.bright` text; a failed button is `bg.raised` with a `gold.deep` outline. Errors are not red: red is only for destructive actions |
| Text over pictures | `text` (ivory), on a fade to `bg.canvas`, never pure white |
| Video area | Pure black is allowed behind video, like UniView's neutral photo backgrounds |
| Loading placeholders | `bg.raised` / `bg.hover`, never other hues |
| Third-party brand colours (TikTok, YouTube…) | Not used. Platform dots and labels use `gold` |

---

## 4. Shape and spacing

| Element | Corner radius | Notes |
|---|---|---|
| Checkbox | 3 px | 1 px `gold` border, `gold.bright` checkmark |
| Buttons | 6 px | Square icon buttons are 40 × 40 px, icon only, with a tooltip showing the shortcut |
| Toasts / notices | 8 px | `bg.surface`, 1 px `gold` border, 16 px side padding |
| Panels, dialogs, floating bars | 10 px | Floating bar border is `gold.deep` at 60% |
| Drop-zone outline | 12 px | 3 px `gold` border, 16 px inset |
| App icon tile | 56 / 256 (about 22%) | 8 px margin on a 256 canvas |

Dialog content starts 24 px from the panel's left edge.

---

## 5. Typography

| Role | Size | Color |
|---|---|---|
| Wordmark in the app | 40 px | "Uni" in `gold`, the rest in `text` |
| Drop-zone message | 26 px | `gold.bright` |
| Empty-state title | 20 px | `gold` |
| Dialog title | 18 px | `gold` |
| Primary button, file names | 15 px | `gold.bright` / `text` |
| Body, buttons, details | 14 px | `text` / `text.muted` |
| Status line, small notes, shortcuts | 13 px | `text` / `gold.bright` (monospace for keys) |

Fonts:
- **Rust/egui apps:** egui's built-in **Ubuntu Light** for UI text, with the bundled **Hack** font as fallback for arrows and symbols and for monospace.
- **Logo and wordmark:** Segoe UI (or Inter) semibold, letter-spacing −1. The tagline under the name is uppercase, 24 px, `text.muted`, letter-spacing 6.
- **Web and iOS apps:** use the system font (Segoe UI / SF Pro) or Inter, in a light or regular weight, with the same sizes and colors.
- **UniSafe's main background** is very dark green, `#06120E` instead of `#0A1F19` (your choice).
- **UniTV has its own look** (your choice): its original dark-gray design (near-black `#0E0F12` and charcoal grays, white text) with **green** accents (`#3FA57A`, selected `#12301F` / `#23573C`) instead of the original pink and purple, on Windows and iPad. Its logo still follows the family style.
- **Exceptions kept on purpose:** UniTV uses Segoe UI (with Tahoma / Arial as fallbacks) instead of Ubuntu Light, because it must show Arabic channel names. UniDown's wordmark keeps Space Grotesk.

---

## 6. Layout and behavior

- **Content first.** The main content (image, video, list) fills the window on `bg.canvas`. Controls float on top of it.
- **Minimal chrome.** A thin custom title bar in `bg.surface`, then a small set of square icon buttons instead of big menus and toolbars.
- **Controls get out of the way.** Floating bars and status text fade out after about 2 seconds without mouse movement and fade back in when the mouse moves.
- **Panels slide in from the right** as overlays, so the content doesn't jump.
- **Offline and quiet.** No ads, no banners, no bright colors outside the palette.

---

## 7. Branding across the apps

Every app shares the same family look:

- **Name:** "Uni" + a word. In wordmarks and on the start screen, **"Uni" is gold** and the rest is ivory (**Uni**View, **Uni**Down, **Uni**TV, **Uni**Erase, **Uni**Safe).
- **Icon:** the same dark-green gradient tile (rounded 22%, or full-bleed for iOS, which rounds it itself), a **golden symbol** in the logo gold gradient, and an optional secondary detail in leaf green or faint gold. The colours are shared; **each app keeps its own symbol**.
- **Current logos:**

  | App | Symbol | Wordmark |
  |---|---|---|
  | UniView | Golden **U** framing a small landscape, viewfinder corners | "Uni" gold, "View" ivory |
  | UniTV | Bold golden **play button** with a **U** cut into it | "Uni" gold, "TV" ivory |
  | UniDown | Golden **ring with a download arrow**, soft gold glow (its original design, recoloured) | "UNIDOWN" in Space Grotesk: "UNI" and the download "O" gold, "D" and "WN" ivory |

- **Files:** an app's logo files live in its own `assets/logo/` folder (UniView: `uniview-icon.svg`, `uniview-icon-small.svg` for 16–32 px, `uniview-wordmark.svg`).

---

## 8. Using the palette in each technology

The values live in [`shared/design/tokens.json`](../shared/design/tokens.json). Copy them into each app; don't invent new shades.

**Rust / egui** (UniView, UniTV): copy [`apps/UniView/src/theme.rs`](../apps/UniView/src/theme.rs) as the starting point.

**Web / CSS** (UniDown web):
```css
:root {
  --bg-canvas:  #0A1F19;
  --bg-surface: #0F3D2E;
  --bg-raised:  #145A42;
  --bg-hover:   #1C6E51;
  --gold:        #D4A72C;
  --gold-bright: #F2C94C;
  --gold-deep:   #9C7A1E;
  --text:        #F3EBD3;
  --text-muted:  #8FAE9E;
  --danger:       #A8402E;
  --danger-hover: #C0503A;
}
```

**Swift / SwiftUI** (iPad and iPhone apps):
```swift
extension Color {
    static let uniCanvas     = Color(hex: 0x0A1F19)
    static let uniSurface    = Color(hex: 0x0F3D2E)
    static let uniRaised     = Color(hex: 0x145A42)
    static let uniHover      = Color(hex: 0x1C6E51)
    static let uniGold       = Color(hex: 0xD4A72C)
    static let uniGoldBright = Color(hex: 0xF2C94C)
    static let uniGoldDeep   = Color(hex: 0x9C7A1E)
    static let uniText       = Color(hex: 0xF3EBD3)
    static let uniMuted      = Color(hex: 0x8FAE9E)
    static let uniDanger     = Color(hex: 0xA8402E)
}
// Color(hex:) is a small helper each app defines once.
```

---

## 9. Checklist when redesigning an app

- [ ] Only colors from section 2 are used.
- [ ] Gold appears only on active, hovered, focused or current things.
- [ ] Red appears only on destructive actions.
- [ ] Button states follow section 3.
- [ ] Corner radii follow section 4.
- [ ] Text contrast follows the rules in 2.4.
- [ ] The wordmark shows "Uni" in gold.
- [ ] The icon uses the shared tile, gold and style from section 7.
