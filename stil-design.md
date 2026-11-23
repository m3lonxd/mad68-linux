# MAD68 HE Studio — `/stil` Craft UI Design Specification

**Style Name:** *Obsidian Photo-Studio Console × Pearl PBT Under-Glow*  
**Target App:** `mad68-linux` — Native Rust `eframe`/`egui` (`egui::Painter`) desktop controller for the White MAD68 HE RGB Hall-Effect keyboard (`/home/omarchy/.gemini/antigravity/scratch/mad68-rs`)  
**Scope:** Complete visual language, material physics, typography, composition, exact `egui::Painter` recipes, and prioritized visual fixes derived via `/stil` methodology from pixel-sampled & cropped inspection of all four user reference images + the live app codebase/screenshot.

> **HARD USER CONSTRAINTS (NON-NEGOTIABLE)**
> 1. **Zero switch illustration / zero radar dial / zero decorative clutter** (per board #7: *"switch i sen modelleme ya hatta switch e gerek bile yok koyma gereksiz şeyleri kaldır"*). Never draw any 2D/3D switch, circular tick ring, fake radar, warning-triangle filler copy, or decorative badge icons.
> 2. **Authentic White MAD68 HE RGB hardware hero** (Photos 1 & 2): satin-matte white PBT keycaps with side-printed (south-facing lower bevel) legends, seamless 45°-chamfered left strap ear, beveled white-silver lower chin with delicately debossed `M A D L I O N S` wordmark, embedded kitsune lanyard on the left, and Photo 2's soft, multi-layer warm-amber → rose-magenta → violet → sapphire-blue under-keycap diffused RGB bleed.
> 3. **Native `eframe`/`egui` speed & zero bloat:** 100% deterministic `egui::Painter` & `egui::Mesh` procedural rendering (zero extra heavy crates, low idle CPU/RAM, zero missing glyphs `□`).

---

## 1. Visual Language & Exact Pixel-Sampled Palette

Every color below was directly sampled via Python/PIL from the four reference images and compared against the current app (`step_256_media_0.jpg` and `src/ui/theme.rs`).

### 1.1 The Chromatic Neutrality Discovery (`B - R = 0`)

Pixel sampling revealed the single biggest reason our current UI still feels like a generic dark web app rather than Photo 3's anodized hardware studio:

| Surface | Photo 3 (Sampled) | Current `theme.rs` | Diagnosis |
|---|---|---|---|
| Studio Canvas | `#0C0C0C` (`12,12,12`, `B-R = 0`) | `#0D0E10` (`13,14,16`, `B-R = +3`) | Cool blue-slate cast breaks obsidian warmth |
| Top/Bottom Bar | `#0C0C0C` (seamless, **no divider**) | `#121418` (`18,20,24`, `B-R = +6`) + `1px` border | Heavy boxed header/footer strips break depth |
| Card Surface | `#202021`–`#222222` (`B-R = 0`, `ΔL = +20`) | `#17191D` (`23,25,29`, `B-R = +6`, `ΔL = +10`) | Too flat & too blue; relies on harsh borders |
| Inset / Well | `#141415` (`B-R = 0`) | `#121418` (`B-R = +6`) | Needs neutral recessed carbon well |
| Border Stroke | `rgba(255,255,255, 0.055)` + **1px top hairline** `0.09` | Solid `#262930` (`B-R = +10`) on all 4 sides | Harsh wireframe boxes instead of studio rim light |
| Muted Text | `#78787C` (`B-R = +4`) | `#868D99` (`B-R = +19`) | Excess blue cast weakens contrast elegance |

**Rule:** All dark UI surfaces MUST be **achromatic carbon-obsidian** (`|B - R| <= 2`). The white PBT keyboard and its pastel-vivid RGB bleed supply all chromatic richness; the UI chrome stays razor-neutral so the hardware pops like a Leica product photograph on matte black velvet.

### 1.2 Master Token Table (Exact HEX & `Color32`)

#### A. Obsidian Studio Architecture (88%–91% of viewport area)
- `BG_STUDIO_EDGE` — `#09090A` (`Color32::from_rgb(9, 9, 10)`): Outer viewport vignette corners & recessed seams.
- `BG_STUDIO_CORE` — `#0C0C0C` (`Color32::from_rgb(12, 12, 12)`): Primary seamless canvas covering **topbar + keyboard hero stage + gaps** (Photo 3 sampled `#0C0C0C`).
- `BG_STAGE_SPOT` — `#161618` (`Color32::from_rgba_unmultiplied(255, 255, 255, 9)` radial/layered soft overhead studio pool centered directly behind the White MAD68 HE).
- `BG_CARD` — `#1B1B1D` (`Color32::from_rgb(27, 27, 29)`): Primary bottom studio dock cards (clean `ΔL = +15` lift off `#0C0C0C` — Photo 3 card body is neutral carbon `#1E1E1F`–`#222222` under studio glare; `#1B1B1D` gives rich obsidian presence without looking washed out on desktop monitors).
- `BG_CARD_RAISED` — `#242427` (`Color32::from_rgb(36, 36, 39)`): Active tab pill (`Photo 3 sampled #282828`), compact icon buttons, hoverable controls.
- `BG_CARD_HOVER` — `#2C2C30` (`Color32::from_rgb(44, 44, 48)`): Interactive button hover fill.
- `BG_INSET` — `#121214` (`Color32::from_rgb(18, 18, 20)`): Recessed metric readout wells, oscilloscope plot interior, list scroll wells, `DragValue` fields.
- `HAIRLINE_TOP` — `rgba(255, 255, 255, 0.09)` (`Color32::from_rgba_unmultiplied(255, 255, 255, 23)`): **Signature 1px top specular bevel highlight** along the upper horizontal edge of every card and active tab pill.
- `BORDER_SUBTLE` — `rgba(255, 255, 255, 0.06)` (`Color32::from_rgba_unmultiplied(255, 255, 255, 15)`): Card & control perimeter hairline (replaces harsh `#262930`).
- `BORDER_DASHED` — `rgba(255, 255, 255, 0.14)` (`Color32::from_rgba_unmultiplied(255, 255, 255, 36)`): Photo 3's signature dashed precision frame around the live oscilloscope canvas.
- `DIVIDER_HAIRLINE` — `rgba(255, 255, 255, 0.05)` (`Color32::from_rgba_unmultiplied(255, 255, 255, 13)`): Internal horizontal section dividers.

#### B. Typography Ink Ramp (6%–8% of viewport area)
- `TEXT_PRIMARY` — `#F0F0F2` (`Color32::from_rgb(240, 240, 242)`): Card titles, hero numeric readouts, active nav tab, brand wordmark.
- `TEXT_SECONDARY` — `#B4B5BA` (`Color32::from_rgb(180, 181, 186)`): Secondary labels, slider labels, non-focused telemetry values (Photo 3 sampled `#B4B4B4`).
- `TEXT_MUTED` — `#73757C` (`Color32::from_rgb(115, 117, 124)`): Inactive top tabs (Photo 3 sampled `#595959`–`#727272`), micro-captions, axis ticks, device path.
- `TEXT_DISABLED` — `#4B4D54` (`Color32::from_rgb(75, 77, 84)`): Disabled slider readouts and inactive controls.

#### C. Signal & Instrument Accents (**STRICT `<= 2.5%` OF UI CHROME AREA!**)
Photo 3 uses green on only **1.62%** of UI chrome pixels. That scarcity is why it looks like an expensive laboratory instrument instead of a neon gaming template.

- `ACCENT_MINT` — `#2CE07F` (`Color32::from_rgb(44, 224, 127)`): Unified studio emerald-mint bridging Photo 3's crisp oscilloscope green (`#27B848`–`#3CE56E`) and Photo 4's refined mint slider track (`#40B896`–`#5AD4A6`). Slightly smoother, less acid than `#22E568`.
- `ACCENT_MINT_BRIGHT` — `#6AF0A8` (`Color32::from_rgb(106, 240, 168)`): Specular waveform tip core and micro-sparkle highlights only.
- `ACCENT_MINT_SUBTLE` — `rgba(44, 224, 127, 0.12)` (`Color32::from_rgba_unmultiplied(44, 224, 127, 30)`): Soft fill for active preset pill / subtle active badge (NEVER solid dark-green `#133822` + loud `#22E568` outline everywhere!).
- `ACCENT_MINT_BORDER` — `rgba(44, 224, 127, 0.45)` (`Color32::from_rgba_unmultiplied(44, 224, 127, 115)`): Calm refined mint border when focused/active.
- `SLIDER_TRACK_WHITE` — `#DCDEE4` (`Color32::from_rgb(220, 222, 228)`): Photo 4's signature crisp off-white unfilled slider track (`Photo 4 sampled #DAD5D9`).
- `ACCENT_WARN` — `#EAB308` (`Color32::from_rgb(234, 179, 8)`): Disconnected / warning state only.
- `ACCENT_ERR` — `#EF4444` (`Color32::from_rgb(239, 68, 68)`): Permission denied (`udev`) / error state only.

#### D. Strict Accent Usage Rules (Where Green IS and IS NOT Allowed)

| Element | Accent Mint Allowed? | Exact Visual Treatment |
|---|---|---|
| Topbar `MAD68 HE` subtitle | **NO** | Neutral muted `#73757C` beside crisp `#F0F0F2` `MADLIONS` |
| Topbar Connection Badge | **DOT ONLY** | Neutral dark glass pill `#161618` + `BORDER_SUBTLE` + `#D4D5DA` text + **1 glowing `3.5px` mint dot** |
| Topbar `Flash Kaydet` CTA | **SUBTLE ONLY** | High-contrast neutral studio CTA (`#F0F0F2` text on `#242427` with `ACCENT_MINT_BORDER` on hover, OR crisp monochrome pill `#E8E9EC` fill with `#0C0C0C` bold text — **never** a heavy neon-green rectangle competing with the keyboard!) |
| Topbar Active Tab Pill | **NO** | Photo 3 neutral elevated pill `#262629` + 1px top hairline + `#F0F0F2` text |
| Top-Left `WASD` Quick Cluster | **HOVER/ACTIVE ONLY** | Floating frameless dark keycaps `#1A1A1D` + `rgba(255,255,255,0.14)` border + `#9A9CA4` labels; mint border **only** on hover or when WASD is active |
| Keyboard 68 Keycap Faces | **NO TEXT/DOT SPAM** | Pure satin-white PBT! Mint **only** on: (1) focused/selected key outline, (2) live pressed travel bar, (3) ultra-subtle `3×1.5px` top-right micro-dash on RT-enabled keys |
| Metric Readout Pills (Top of Perf Card) | **MICRO-DOT ONLY** | Recessed `#121214` wells with `BORDER_SUBTLE`; big crisp `#F0F0F2` tabular numbers; 1 tiny `4px` mint status dot next to `RAPID TRIGGER` when ON |
| Sliders (Actuation, RT, Lighting) | **YES (PRIMARY)** | Photo 4 signature: `#2CE07F` left active track + `#DCDEE4` off-white right track + white-core mint-ring thumb |
| Rapid Trigger Toggle | **YES (PRIMARY)** | Custom painter-drawn pill toggle (`32×17px`): `#22C56A` when ON, `#2C2C30` when OFF, crisp white `13px` thumb |
| `Uygula` / `RT Uygula` / `Kaydet` | **NO** | Calm secondary studio buttons (`#242427`, `BORDER_SUBTLE`, `#D4D5DA`); mint rim only on hover |
| Live Oscilloscope Waveform & Threshold | **YES (PRIMARY)** | Vertical alpha-gradient emerald fill + `#2CE07F` 2px trace + live vertical playhead drop line + dashed threshold |

#### E. White MAD68 HE Physical Material Palette (Sampled Directly from Photos 1 & 2)
- `KB_BEZEL_TOP` — `#F3F3F5` (`243, 243, 245`): Top satin-white chassis bezel (Photo 1 sampled `#F3F3F2`).
- `KB_BEZEL_EDGE` — `#D4D5DC` (`212, 213, 220`): Outer chassis chamfer stroke.
- `KB_CHIN_UPPER` — `#DCDCE0` → `KB_CHIN_MID` `#C6C6CA` → `KB_CHIN_LOWER` `#B8B8BC`: 3-step beveled front chin slope (Photo 1 vertical scan: `#C3C3C3` → `#C8C8C8` → `#B8B8B8` → `#BDBDBD`).
- `KB_CHIN_GROOVE` — `#2E2E32` (`46, 46, 50`): Deep 1.5px shadow seam separating the bottom keycap row from the front chin (Photo 1 `y=639..641`).
- `KB_PLATE_WELL_OFF` — `#54565E` (`84, 86, 94`): Deep recessed crevice shadow between keys when RGB is OFF (Photo 1 `y=440, 490` sampled `#474749`–`#49494B` — **not** pale `#D4D9E1`!).
- `KB_PLATE_WELL_ON` — `#EAEBF0` (`234, 235, 240`): Reflective white switch plate catching diffused RGB glow when RGB is ON (Photo 2).
- `PBT_TOP_DISH` — `#F1F0F5` (`241, 240, 245`): Concave satin-white PBT keycap top face (Photo 1 sampled `#F0EFF4`–`#F2F1F6`).
- `PBT_BEVEL_TOP` — `#F8F8FA` (`248, 248, 250`): North keycap slope catching overhead studio light.
- `PBT_BEVEL_SIDE` — `#DCDCE1` (`220, 220, 225`): East/West sculpted keycap flanks (Photo 1 horizontal scan `#C9C9CB`–`#DCDBE0`).
- `PBT_BEVEL_SOUTH` — `#C8C8CE` (`200, 200, 206`): South-facing front wall housing the side-printed legend (Photo 1 `y=486` sampled `#CDCDCF`).
- `PBT_LEGEND_INK` — `#545863` (`84, 88, 99`): Crisp, subtle matte-graphite side-printed legend ink.
- **Photo 2 Authentic Under-Keycap RGB Spectrum (NO harsh green band!):**
  Sampled across 10 horizontal columns of Photo 2 (`x = 0.21 .. 0.90`):
  - `t = 0.00`: `#E89238` (Warm golden amber — `Esc..4`)
  - `t = 0.26`: `#F28A54` (Soft peach-amber — `5..6`)
  - `t = 0.48`: `#F254BF` (Luminous rose-magenta — `7..8 / T..U`)
  - `t = 0.70`: `#9B5EE8` (Electric lavender-violet — `9..0 / I..O`)
  - `t = 1.00`: `#2074F4` (Crisp sapphire-sky blue — `-..Del / P..→`)

---

## 2. Material & Surface Physics

A great `/stil` interface is built from **physical materials behaving under one consistent light source**, never flat fills with arbitrary outlines.

### 2.1 Single Studio Light Source (Top-Center Overhead Softbox)
Assume a wide, soft overhead studio diffuser positioned slightly above top-center (`x = 50%`, `y = -15%`):
- **Every horizontal top edge** facing upward catches a delicate **1px specular rim** (`rgba(255,255,255, 0.09)` on dark obsidian cards, `#FFFFFF` on the white MAD68 HE top bezel and keycap north bevels).
- **Every downward-facing skirt/chin** falls into soft ambient occlusion (`#C8C8CE` on keycap south walls, `#B8B8BC` on keyboard chin, layered dark ambient shadows beneath the chassis and lanyard).
- **The studio backdrop itself (`CentralPanel`)** is NOT a dead flat fill: paint a subtle deterministic **3-band radial overhead pool** behind the keyboard stage (`#0C0C0C` base + 2 huge soft concentric ellipses centered behind the keyboard at `alpha = 7` and `alpha = 5` white) plus a subtle bottom-corner vignette (`rgba(0,0,0, 0.28)`).

### 2.2 Obsidian Matte-Glass Cards (Bottom Dock)
Cards behave like **micro-bead-blasted dark anodized aluminum under smoked glass**:
1. **Body fill:** `BG_CARD` (`#1B1B1D`), corner radius `12px`.
2. **Subtle ambient elevation shadow:** 1 soft shadow rect offset `(0, 3px)`, expanded `1px`, `rgba(0,0,0, 0.42)` behind the card.
3. **Perimeter hairline:** `1.0px` `BORDER_SUBTLE` (`rgba(255,255,255, 0.06)`), `StrokeKind::Inside`.
4. **Top specular hairline (Signature Material Detail):** A `1.0px` horizontal line spanning `[rect.left() + 12.0, rect.right() - 12.0]` at `rect.top() + 0.8` in `HAIRLINE_TOP` (`rgba(255,255,255, 0.095)`). This single pixel is what separates a flat dark rectangle from Photo 3's hardware-console aesthetic.
5. **Recessed inset wells (`BG_INSET = #121214`):** Metric boxes and the oscilloscope plot sit *inside* the card surface, with a tiny `1px` dark inner top edge (`rgba(0,0,0,0.45)`) and `BORDER_SUBTLE` perimeter.

### 2.3 Satin-Matte White PBT Keycap Sculpting (Photo 1 & Photo 2)
Real PBT keycaps have **four sloped bevel walls** converging toward a slightly concave top dish shifted slightly upward (north) because of the taller south-facing legend wall (`crop_p1_chin_zoom.png`, `crop_p2_keys_zoom.png`).

- **Avoid the "double-stroked rectangle" shortcut!** A flat rectangle with a `0.8px` gray stroke and a smaller flat rectangle inside with a `0.65px` stroke looks like a wireframe diagram, not molded PBT.
- **Physical 4-Face Bevel Construction:**
  - Outer keycap footprint: `cap_outer` (`r = 4.0`).
  - Inner top dish (`cap_top`): shrunk horizontally by `3.6px` each side, top inset `2.0px`, **bottom inset `7.8px`** (creating the authentic taller south-facing legend skirt seen in `crop_p1_chin_zoom.png`!).
  - Draw the 4 trapezoidal bevel walls (`Shape::convex_polygon` with `Stroke::NONE`) connecting `cap_outer` corners to `cap_top` corners:
    - **North wall:** `#F8F8FB` (brightest, catching overhead light)
    - **West & East walls:** `#DFDFE4` (satin mid-tone; when RGB is ON, blend `20% * bri` of local LED color into the lower half/skirt!)
    - **South wall (legend face):** `#CBCBD2` (warm-cool sculpted shadow wall; when RGB is ON, blend `24% * bri` of local LED color so light visibly bounces up across the front skirt like `crop_p2_keys_zoom.png`!)
  - Draw `cap_top` (`r = 3.0`) in pure satin `#F2F1F5` (when RGB is ON, blend only **`4% * bri`** subtle ambient bounce so key tops remain luminous porcelain white, NOT tinted candy squares!). Add a delicate `0.8px` specular highlight along the top edge of `cap_top` (`rgba(255,255,255, 0.85)`).
  - **Tiny concave shadow line** at the bottom edge of `cap_top` (`rgba(155, 160, 172, 0.35)`): gives the unmistakable molded scoop feel without drawing an ugly dark box outline around the dish!

### 2.4 Soft Diffused Under-Keycap RGB Bleed (Photo 2 Physics)
Compare `crop_p2_keys_zoom.png` carefully: light originates from **south-facing PCB LEDs beneath each keycap**, reflects off the white switch plate, intensifies in the narrow crevices between keycaps, softly bleeds up onto the translucent PBT lower skirts, and casts a faint atmospheric glow onto the obsidian desk just outside the white bezel.

- **4-Layer Soft Falloff Stack (Pass 1, clipped inside `well_rect`):**
  1. **Wide plate diffusion:** `b.rect.expand(8.5)`, `r = 10.0`, `alpha = (20.0 * bri) as u8`
  2. **Mid atmospheric bloom:** `b.rect.expand(4.8)`, `r = 7.0`, `alpha = (48.0 * bri) as u8`
  3. **Tight gap halo:** `b.rect.expand(2.3).translate((0.0, 0.4))`, `r = 4.5`, `alpha = (108.0 * bri) as u8`
  4. **South-facing crevice core:** `b.rect.expand(1.0).translate((0.0, 0.85))`, `r = 3.5`, `alpha = (178.0 * bri) as u8`
- **Desk Ambient Bounce (Pass 0, outside `chassis_rect` onto obsidian backdrop):**
  Before drawing the chassis drop shadow, paint 5 wide, super-soft elliptical/rounded-rect pools (`height = chassis_h + 26px`, `r = 28px`, `alpha = (14.0 * bri) as u8`) sampling the 5 horizontal zones of the active RGB spectrum right behind the keyboard. This physically anchors the glowing white board onto the dark studio table!
- **Multi-Pass Chassis Drop Shadow (between Pass 0 bounce and Chassis body):**
  - Layer 1 (far penumbra): `chassis_rect.expand2((14.0, 10.0)).translate((0.0, 11.0))`, `r = 18.0`, `rgba(0,0,0, 62)`
  - Layer 2 (mid shadow): `chassis_rect.expand2((6.0, 5.0)).translate((0.0, 6.0))`, `r = 13.0`, `rgba(0,0,0, 115)`
  - Layer 3 (tight contact occlusion): `chassis_rect.expand(1.5).translate((0.0, 2.5))`, `r = 9.0`, `rgba(0,0,0, 165)`

### 2.5 Seamless Strap Ear, Embossed Chin & Fabric Lanyard Integration
- **Left Strap Ear (`crop_p1_lanyard_ear.png`):** Draw as a **single unified polygon** seamlessly merging with the left bezel edge (NO vertical seam line between ear and chassis!), with a crisp **45° lower chamfer** connecting back into the left side wall below the `Tab` row. Inside the ear, punch the vertical slot with `BG_STUDIO_CORE` (`#0C0C0C`) + a `1px` inset light bevel on the right edge (`#FFFFFF`) and dark shadow on the left edge (`#B4B6BE`) so it reads as a milled cutout.
- **Embossed `M A D L I O N S` Chin (`crop_p1_chin_zoom.png`):**
  - 3-band beveled chin slope (`#DCDCE0` top lip → `#C6C6CA` main slope → `#B8B8BC` bottom chamfer) with a crisp `1.5px` `#2E2E32` shadow recess separating it from the key well.
  - Debossed wordmark: draw 3 micro-offset passes of `M A D L I O N S` (`8.5px`, tracked):
    1. `(0.0, -0.7)` top recessed shadow: `rgba(110, 114, 124, 130)`
    2. `(0.0, +0.8)` bottom catch-light: `rgba(255, 255, 255, 190)`
    3. `(0.0, 0.0)` molded body fill: `#B2B5BD` (only 1 shade darker than chin — reads as molded plastic, never ink!).
- **Kitsune Lanyard (`assets/lanyard.png`):**
  - 2-layer ambient shadow (`expand(4.0) + (2, 7)` `alpha=70`; `expand(1.0) + (1, 3)` `alpha=130`).
  - Draw `lanyard.png` texture, then overlay a delicate `1.5px` subtle fabric edge shading (`Stroke::new(1.0, rgba(0,0,0, 48))` inside + subtle `rgba(255,255,255, 35)` top-left edge) so the bright white fabric sits naturally in the dark studio instead of looking pasted on.

---

## 3. Typography, 8px Spacing Rhythm & Visual Hierarchy

### 3.1 Font Stack & Tabular Numeric Discipline
`theme.rs` already loads `NotoSans-Regular`, `DejaVuSans`, `NotoSansSymbols`, `NotoSansSymbols2`, `LiberationSans`, and `NotoSans-Bold`. Extend this with:
- **Tabular Monospace family (`FontFamily::Monospace`):** Explicitly register `DejaVuSansMono.ttf` or `NotoSansMono-Regular.ttf` (with `DejaVuSans.ttf` fallback) at index `0` of `FontFamily::Monospace`.
- **Rule — Every live or tabular number MUST use `FontFamily::Monospace`:**
  - Slider value readouts (`0.90 mm`, `0.15 mm`, `180`)
  - Hero metric pill values (`0.90 mm`, `0.15 / 0.15`, `0.00 / 0.00`)
  - Live depth readout (`Derinlik: 0.00 mm`), threshold (`0.90 mm`), Hz/ms (`77 Hz · 4.7 ms`), and graph Y-axis ticks (`0.0` .. `3.5`)
  - Device PID & `/dev/hidraw5` in the status footer
  This guarantees **zero horizontal jitter** during 60–120Hz live telemetry!

### 3.2 Typographic Scale (Strict 6-Step Ladder)
| Role | Size | Weight / Family | Color | Usage |
|---|---|---|---|---|
| Brand Wordmark | `14.0px` | Bold Proportional, slight letter tracking | `#F0F0F2` | `MADLIONS` top-left |
| Hero Metric Readout | `17.5px` | Bold Monospace | `#F0F0F2` | The 3 metric summary pills (`0.90 mm`) |
| Card Title | `13.5px` | Semibold/Bold Proportional | `#ECECEF` | `Tetikleme & Rapid Trigger`, `Canlı Test`, etc. |
| Nav Tab & Body Control | `12.0px` | Regular Proportional | `#F0F0F2` active / `#73757C` inactive | Topbar tabs, slider labels, buttons |
| Micro-Label / Pill Tag | `10.5px` | Regular/Medium Proportional | `#73757C` / `#B4B5BA` | Metric overlines (`TETİKLEME`), pills, presets |
| Telemetry Axis / Key Legend | `8.0px`–`9.5px` | Monospace / Proportional | `#6B6D75` / `#545863` | Y-axis `0.0–3.5`, keycap side-printed legends |

### 3.3 8px Spatial Rhythm & Breathing Room
- **Outer window padding:** `20px` horizontal, `12px` vertical (generous obsidian frame around the two bottom cards so they breathe like Photo 3).
- **Card internal margin:** `16px` (`Margin::same(16)`) — up from cramped `14px`.
- **Inter-card gutter:** `14px` between left and right bottom cards (explicit `item_spacing.x = 14.0` inside `ui.columns(2, ...)`).
- **Row vertical spacing:** `8px` between related controls (e.g., `Basma` / `Bırakma`), `14px` between logical sections (metric summary → sliders → presets).
- **Zero visual redundancy:** Never repeat an active green box for something already communicated by a slider or toggle.

### 3.4 Visual Hierarchy (3-Beat Reading Order)
1. **Beat 1 — The Hardware Hero (Top 44%):** The luminous White MAD68 HE RGB floating on pure `#0C0C0C` obsidian with kitsune lanyard and soft under-keycap glow. Zero text clutter on the keycaps.
2. **Beat 2 — Live Data & Precision Controls (Bottom 48%):** Two perfectly balanced matte-obsidian cards with 1px top rim light: left card = calm numeric summary + Photo-4 mint/white sliders + presets; right card = Photo-3 dashed oscilloscope frame + emerald vertical-gradient live curve.
3. **Beat 3 — Whisper-Quiet Chrome (Top 5% & Bottom 3%):** Seamless borderless top navigation with **truly centered** 6 tabs and a quiet connection pill; ultra-thin bottom telemetry line.

---

## 4. Composition Habits & Signature Devices (Adapted from Photo 3 & Photo 4)

Without copying any switch artwork, circular radar dial, or Chinese UI layout clutter, we carry over **five unmistakable signature devices** that make a viewer believe the same senior designer authored both Photo 3/4 and `MAD68 HE Studio`:

1. **Seamless Obsidian Topbar with Visually Centered Pill Nav (Photo 3):**
   - No boxed header panel or horizontal separator line beneath the topbar — the topbar floats directly on `#0C0C0C`.
   - Left zone: Clean `MADLIONS` (`#F0F0F2`) + `MAD68 HE` (`#73757C`, **not green!**).
   - Center zone: **Mathematically centered** relative to full window width (`painter`/layout centered strip) with the 6 tabs; active tab sits in a soft elevated `#262629` capsule (`r = 14`, `1px` top hairline, `#F0F0F2` text), inactive tabs are quiet borderless `#73757C` text (`#B4B5BA` on hover).
   - Right zone: Quiet dark glass connection pill (`#161618` + glowing `3.5px` mint dot + `MAD68 HE · v9` in `#D4D5DA`), compact ghost refresh icon/button (`Yenile`), and one crisp, restrained `Flash Kaydet` studio CTA (`#242427` + subtle `ACCENT_MINT_BORDER` or monochrome `#EAEBEF` button with dark text).
2. **Floating Frameless Top-Left `WASD` Micro-Cluster (Photo 3):**
   - Directly adapted from `crop_p3_topbar.png`: 4 tiny floating dark keycap outlines (`W` above `A S D`, `11×11px`, `r = 2.5`, fill `#18181A`, stroke `rgba(255,255,255,0.16)`, label `#9A9CA4`) with **NO heavy outer card box and NO neon green strokes when idle**. Hover or active WASD lights the strokes gently to `ACCENT_MINT`.
   - Beneath it, two whisper-quiet ghost micro-pills (`Tümü`, `Temizle`) plus a subtle `mm` toggle pill (off by default!) so users who *want* to inspect all 68 actuation numbers can toggle it on demand without polluting the default Photo 2 pure-white look.
3. **Centered Minimal Chevron Stage Divider (Photo 3):**
   - Between the keyboard stage and bottom cards sits Photo 3's signature tiny upward double/single hairline chevron (`^`) centered in negative space — no text box when expanded, soft hover glow.
4. **Photo-4 High-Contrast Two-Tone Thin Sliders (`3.5px` Mint / Saten-White):**
   - Active left segment in `#2CE07F` (with whisper-soft `alpha = 32` aura), unfilled right segment in crisp satin off-white `#DCDEE4` (`3.5px` height, `r = 1.75`), circular handle (`r = 5.5` rest, `r = 6.5` hover/drag, `#F8FAFC` core + `1.8px` `#2CE07F` ring), right-aligned monospace value.
5. **Photo-3 Dashed Oscilloscope Frame + Vertical Gradient Emerald Curve + Playhead:**
   - Inside the `Canlı Test` card, the recessed `#121214` plot is framed by a crisp `1.0px` rounded **dashed** border (`rgba(255,255,255,0.13)`, dash `4.5px`, gap `4.0px`, `r = 10px`).
   - Horizontal grid lines (`0.0` .. `3.5 mm`) are fine dashed hairlines (`rgba(255,255,255,0.065)`), waveform uses a **real GPU vertex-colored vertical fade `egui::Mesh`** (`alpha 105 → 6`), and the right-most live sample drops a crisp vertical green playhead stem down to the `0.0 mm` baseline with glowing top & bottom anchor dots (`crop_p3_right_card.png`).
   - Card header right-side controls use Photo 3's signature **clean `26×26px` rounded square icon buttons** (`r = 7`, `#222225`, `BORDER_SUBTLE`, `1.3px` stroke Play/Pause & Reset icons with Turkish tooltips) instead of cramped text+icon pill buttons.

---

## 5. Concrete `egui` / Rust `Painter` Implementation Recipes

These recipes are ready for `ui-polisher` to implement directly in `src/ui/` with zero external dependencies.

### 5.1 Recipe A — Studio Obsidian Backdrop & Top-Hairline Glass Card (`theme.rs`)

```rust
// Exact neutral obsidian palette (B - R <= 2 everywhere)
pub const BG_STUDIO_EDGE: Color32 = Color32::from_rgb(9, 9, 10);       // #09090A
pub const BG_OUTER: Color32       = Color32::from_rgb(12, 12, 12);     // #0C0C0C
pub const BG_SURFACE: Color32     = Color32::from_rgb(18, 18, 20);     // #121214 (recessed inset)
pub const BG_CARD: Color32        = Color32::from_rgb(27, 27, 29);     // #1B1B1D (elevated card)
pub const BG_CARD_ALT: Color32    = Color32::from_rgb(36, 36, 39);     // #242427 (raised control)
pub const BG_CARD_HOVER: Color32  = Color32::from_rgb(44, 44, 48);     // #2C2C30
pub const BORDER: Color32         = Color32::from_rgba_unmultiplied(255, 255, 255, 15);
pub const HAIRLINE_TOP: Color32   = Color32::from_rgba_unmultiplied(255, 255, 255, 23);
pub const BORDER_DASHED: Color32  = Color32::from_rgba_unmultiplied(255, 255, 255, 36);
pub const ACCENT_MINT: Color32    = Color32::from_rgb(44, 224, 127);   // #2CE07F
pub const ACCENT_MINT_DIM: Color32 = Color32::from_rgba_unmultiplied(44, 224, 127, 28);
pub const ACCENT_MINT_RING: Color32 = Color32::from_rgba_unmultiplied(44, 224, 127, 115);
pub const TEXT_PRIMARY: Color32   = Color32::from_rgb(240, 240, 242);  // #F0F0F2
pub const TEXT_SECONDARY: Color32 = Color32::from_rgb(180, 181, 186);  // #B4B5BA
pub const TEXT_MUTED: Color32     = Color32::from_rgb(115, 117, 124);  // #73757C
```

**Studio Card with Shadow + 1px Top Specular Hairline (`studio_card` in `theme.rs`):**
Draw the frame with `Frame::NONE.fill(BG_CARD).stroke(Stroke::new(1.0, BORDER)).corner_radius(CornerRadius::same(12)).inner_margin(Margin::same(16))`, capture `let resp = frame.show(ui, add_contents).response;`, then paint on `ui.painter()`:
```rust
let r = resp.rect;
// 1px overhead studio specular hairline along top edge (stops cleanly inside corner radius)
ui.painter().line_segment(
    [Pos2::new(r.left() + 12.0, r.top() + 0.8), Pos2::new(r.right() - 12.0, r.top() + 0.8)],
    Stroke::new(1.0, HAIRLINE_TOP),
);
```
*(Optionally paint a subtle outer ambient drop shadow in a lower `LayerId` or `Frame::shadow(egui::Shadow { offset: [0, 4], blur: 14, spread: 0, color: Color32::from_rgba_unmultiplied(0, 0, 0, 95) })` — egui's built-in `Frame::shadow` renders hardware-accelerated blurred shadows in 1 line!)*

### 5.2 Recipe B — Overhead Studio Spot Lighting behind Keyboard (`keyboard_widget.rs` / `app.rs`)

Before drawing the keyboard chassis in `keyboard_widget.rs`:
```rust
// Deterministic overhead studio softbox pool behind keyboard stage
let spot_c = chassis_rect.center() + Vec2::new(0.0, -8.0);
for &(rx, ry, a) in &[
    (chassis_rect.width() * 0.64, chassis_rect.height() * 0.85, 6u8),
    (chassis_rect.width() * 0.48, chassis_rect.height() * 0.65, 8u8),
] {
    p.add(Shape::ellipse_filled(
        spot_c,
        Vec2::new(rx, ry),
        Color32::from_rgba_unmultiplied(255, 255, 255, a),
    ));
}
```
And when `light_on` is true, add a 5-zone **obsidian desk ambient RGB bounce** behind `chassis_rect` (before the drop shadow):
```rust
for z in 0..5 {
    let t = (z as f32 + 0.5) / 5.0;
    let col_idx = ((t * (state.cols.saturating_sub(1)) as f32).round() as usize).min(state.cols - 1);
    let (rgb, bri) = self.compute_led_rgb(state, 2, col_idx, time_s);
    if bri > 0.05 {
        let zx = chassis_rect.left() + t * chassis_rect.width();
        p.add(Shape::ellipse_filled(
            Pos2::new(zx, chassis_rect.center().y + 4.0),
            Vec2::new(chassis_rect.width() * 0.16, chassis_rect.height() * 0.62),
            Color32::from_rgba_unmultiplied(rgb[0], rgb[1], rgb[2], (14.0 * bri) as u8),
        ));
    }
}
```

### 5.3 Recipe C — 4-Face Sculpted White PBT Keycap & Clean Legend Rule (`keyboard_widget.rs`)

Replace the flat double-stroked keycap rectangles with physically shaded 4-trapezoid PBT bevels:
```rust
let cap_top = Rect::from_min_max(
    Pos2::new(cap_outer.left() + 3.5, cap_outer.top() + 2.0),
    Pos2::new(cap_outer.right() - 3.5, cap_outer.bottom() - 7.6),
);

// Outer keycap base (fills rounded corners cleanly)
let skirt_tint = if light_on { 0.22 * bri } else { 0.0 };
let base_col = blend_rgb([214, 214, 220], rgb, skirt_tint);
p.rect_filled(cap_outer, CornerRadius::same(4), base_col);

// 4 physically-lit bevel faces (North=bright, West/East=mid satin, South=legend shadow wall)
let c_n = blend_rgb([248, 248, 251], rgb, if light_on { 0.06 * bri } else { 0.0 });
let c_s = blend_rgb([202, 203, 210], rgb, if light_on { 0.26 * bri } else { 0.0 });
let c_lr = blend_rgb([222, 223, 229], rgb, if light_on { 0.16 * bri } else { 0.0 });

let (ol, ot, or_, ob) = (cap_outer.left() + 1.0, cap_outer.top() + 1.0, cap_outer.right() - 1.0, cap_outer.bottom() - 1.0);
let (il, it, ir, ib)  = (cap_top.left(), cap_top.top(), cap_top.right(), cap_top.bottom());

// North bevel
p.add(Shape::convex_polygon(vec![Pos2::new(ol, ot), Pos2::new(or_, ot), Pos2::new(ir, it), Pos2::new(il, it)], c_n, Stroke::NONE));
// West bevel
p.add(Shape::convex_polygon(vec![Pos2::new(ol, ot), Pos2::new(il, it), Pos2::new(il, ib), Pos2::new(ol, ob)], c_lr, Stroke::NONE));
// East bevel
p.add(Shape::convex_polygon(vec![Pos2::new(or_, ot), Pos2::new(or_, ob), Pos2::new(ir, ib), Pos2::new(ir, it)], c_lr, Stroke::NONE));
// South bevel (south-facing side-printed legend wall)
p.add(Shape::convex_polygon(vec![Pos2::new(il, ib), Pos2::new(ir, ib), Pos2::new(or_, ob), Pos2::new(ol, ob)], c_s, Stroke::NONE));

// Concave satin-white PBT top dish (ZERO harsh gray box border!)
let dish_base = if triggered {
    [224, 250, 236]
} else if is_focus && is_sel {
    [244, 252, 248]
} else {
    [242, 241, 245]
};
let dish_col = blend_rgb(dish_base, rgb, if light_on && !triggered { 0.045 * bri } else { 0.0 });
p.rect_filled(cap_top, CornerRadius::same(3), dish_col);

// Overhead specular catch-light along top of dish + whisper-soft concave bottom lip
p.line_segment(
    [Pos2::new(cap_top.left() + 2.5, cap_top.top() + 0.7), Pos2::new(cap_top.right() - 2.5, cap_top.top() + 0.7)],
    Stroke::new(0.8, Color32::from_rgba_unmultiplied(255, 255, 255, 215)),
);
p.line_segment(
    [Pos2::new(cap_top.left() + 2.5, cap_top.bottom() - 0.5), Pos2::new(cap_top.right() - 2.5, cap_top.bottom() - 0.5)],
    Stroke::new(0.7, Color32::from_rgba_unmultiplied(150, 155, 166, 75)),
);
```

**Clean Keycap Top-Face Policy (Kills the "Excel Spreadsheet" Look):**
- **Default (`show_key_values == false`):**
  - `CanvasMode::Lighting`: Pure satin-white PBT top dish (zero text).
  - `CanvasMode::Performance`: Top dish stays **100% pure white PBT** on unselected keys! Show `format!("{act:.2}")` in crisp `8.0px` monospace **ONLY on selected, focused, or hovered keys** (or all keys if the user explicitly toggles the small `mm` chip under `WASD`). For RT-enabled keys, replace the loud circular green dot with a whisper-clean `4.0 × 1.5px` horizontal micro-dash at `(cap_top.right() - 6.0, cap_top.top() + 2.5)` in `rgba(44, 224, 127, 175)`.
  - `CanvasMode::Keymap`: Do NOT stamp `L0` onto all 68 keys! Only badge keys on `active_layer > 0` or currently selected/focused keys.
  - **Selection Cue:** Selected keys get a crisp `1.8px` `ACCENT_MINT` outer frame (`StrokeKind::Outside` or `Inside`) and the focused key adds a soft `rgba(44, 224, 127, 55)` 1.5px outer halo. Unselected keys have **NO dark wireframe stroke** — their 4 beveled edges plus the recessed plate crevice define their silhouette naturally just like Photo 1 & Photo 2!

### 5.4 Recipe D — Seamless 45°-Chamfered Left Strap Ear (`keyboard_widget.rs`)

Draw the ear *before* `chassis_rect` OR merge its top/bottom into the chassis fill without an inner vertical stroke:
```rust
let ear_x = chassis_rect.left() - 10.5;
let ear_top = chassis_rect.top() + 4.0;
let ear_mid = ear_top + 46.0;
let ear_bot = ear_mid + 11.0; // 45-degree chamfer back into chassis left wall!
let ear_poly = vec![
    Pos2::new(chassis_rect.left() + 2.0, ear_top),
    Pos2::new(ear_x + 3.0, ear_top),
    Pos2::new(ear_x, ear_top + 3.0),
    Pos2::new(ear_x, ear_mid),
    Pos2::new(chassis_rect.left() + 2.0, ear_bot),
];
p.add(Shape::convex_polygon(ear_poly, Color32::from_rgb(240, 241, 244), Stroke::NONE));
// Outer ear rim only on exposed left/top/chamfer edges (no seam against chassis!)
p.add(Shape::line(
    vec![
        Pos2::new(chassis_rect.left(), ear_top),
        Pos2::new(ear_x + 2.5, ear_top),
        Pos2::new(ear_x, ear_top + 2.5),
        Pos2::new(ear_x, ear_mid),
        Pos2::new(chassis_rect.left(), ear_bot),
    ],
    Stroke::new(1.0, Color32::from_rgb(208, 210, 218)),
));
// Milled strap slot showing obsidian studio background through the hole
let slot = Rect::from_min_size(Pos2::new(ear_x + 3.2, ear_top + 5.5), Vec2::new(3.8, 35.0));
p.rect_filled(slot, 1.9, BG_OUTER);
p.rect_stroke(slot, 1.9, Stroke::new(0.8, Color32::from_rgb(176, 180, 188)), egui::StrokeKind::Outside);
```

### 5.5 Recipe E — Custom Minimalist Pill Toggle Switch (`theme.rs`)

Replace egui's bulky default `ui.checkbox` on `Rapid Trigger` (and hardware switches) with a tactile hardware pill switch:
```rust
pub fn mint_toggle(ui: &mut Ui, on: &mut bool) -> egui::Response {
    let (rect, mut resp) = ui.allocate_exact_size(Vec2::new(32.0, 17.0), Sense::click());
    if resp.clicked() {
        *on = !*on;
        resp.mark_changed();
    }
    let how_on = ui.ctx().animate_bool_responsive(resp.id, *on);
    let p = ui.painter();
    let track_col = if *on {
        Color32::from_rgb(34, 197, 106)
    } else if resp.hovered() {
        Color32::from_rgb(56, 56, 62)
    } else {
        Color32::from_rgb(42, 42, 46)
    };
    p.rect(
        rect,
        CornerRadius::same(9),
        track_col,
        Stroke::new(1.0, if *on { ACCENT_MINT } else { BORDER }),
        egui::StrokeKind::Inside,
    );
    let r = 6.2;
    let cx = egui::lerp((rect.left() + 8.5)..=(rect.right() - 8.5), how_on);
    p.circle_filled(Pos2::new(cx, rect.center().y), r, Color32::from_rgb(248, 249, 251));
    resp
}
```

### 5.6 Recipe F — GPU Vertex-Gradient Waveform + Dashed Frame + Live Playhead (`travel_graph.rs`)

**1. Rounded Dashed Precision Frame (Photo 3 `crop_p3_right_card.png`):**
Restore a clean `draw_dashed_rounded_rect(p, box_rect, 10.0, 4.5, 4.0, Stroke::new(1.0, BORDER_DASHED))` around `box_rect` (on top of `BG_SURFACE` fill, ZERO warning triangle, ZERO filler text).

**2. Dashed Horizontal Grid Lines (`0.0` .. `3.5 mm`):**
Draw `0.5 .. 3.5` as subtle dashed hairlines (`dash = 3.0`, `gap = 3.5`, `rgba(255,255,255, 18)` for major integer mm, `rgba(255,255,255, 9)` for half-mm), keeping `0.0` as a clean solid baseline (`rgba(255,255,255, 34)`). Render Y-axis labels in `FontId::monospace(9.5)`.

**3. True Vertical Alpha-Fade Area Fill via `egui::Mesh`:**
```rust
let mut mesh = egui::Mesh::default();
let top_col = Color32::from_rgba_unmultiplied(44, 224, 127, 102);
let bot_col = Color32::from_rgba_unmultiplied(44, 224, 127, 4);
let base_y = graph_rect.bottom();
for w in line_pts.windows(2) {
    if (base_y - w[0].y).abs() < 0.3 && (base_y - w[1].y).abs() < 0.3 {
        continue;
    }
    let idx = mesh.vertices.len() as u32;
    mesh.colored_vertex(w[0], top_col);
    mesh.colored_vertex(w[1], top_col);
    mesh.colored_vertex(Pos2::new(w[1].x, base_y), bot_col);
    mesh.colored_vertex(Pos2::new(w[0].x, base_y), bot_col);
    mesh.add_triangle(idx, idx + 1, idx + 2);
    mesh.add_triangle(idx, idx + 2, idx + 3);
}
if !mesh.indices.is_empty() {
    p.add(Shape::mesh(mesh));
}
```

**4. Photo-3 Live Vertical Playhead Drop Line (rightmost active sample):**
```rust
if let Some(&last) = line_pts.last() {
    let base_pt = Pos2::new(last.x, graph_rect.bottom());
    p.line_segment(
        [last, base_pt],
        Stroke::new(1.2, Color32::from_rgba_unmultiplied(44, 224, 127, 190)),
    );
    // Base anchor dot (matches Photo 3's oscilloscope drop anchor)
    p.circle_filled(base_pt, 4.5, Color32::from_rgba_unmultiplied(44, 224, 127, 50));
    p.circle_filled(base_pt, 2.3, ACCENT_MINT);
    // Waveform tip dot with white-mint core
    p.circle_filled(last, 6.0, Color32::from_rgba_unmultiplied(44, 224, 127, 55));
    p.circle_filled(last, 3.2, ACCENT_MINT);
    p.circle_filled(last, 1.3, Color32::from_rgb(236, 255, 245));
}
```

**5. Photo-3 `26×26px` Square Header Icon Buttons (`travel_graph.rs`):**
Replace wide text-plus-icon `Duraklat` / `Sıfırla` pills with crisp `26×26px` rounded square (`r = 7`) icon buttons (`#222225` fill, `BORDER` stroke, hover `#2C2C30` + `ACCENT_MINT_RING`) carrying painter-drawn Pause/Play and Reset icons + `.on_hover_text("Canlı İzlemeyi Duraklat")` / `.on_hover_text("Grafiği Sıfırla")`.

### 5.7 Recipe G — Truly Centered Top Navigation Bar (`app.rs`)

Instead of left-packing the 6 tabs right after `MADLIONS MAD68 HE` (which leaves them skewed left on wide screens):
- Allocate a single borderless top bar (`Frame::NONE.fill(BG_OUTER).inner_margin(Margin::symmetric(20, 12))` — **NO bottom `BORDER` line!**).
- Paint/place the **left brand** (`MADLIONS` + `MAD68 HE`), **right action cluster** (quiet connection badge + `Yenile` + `Flash Kaydet`), and place the **6 navigation tabs centered horizontally against the full topbar rect** using `ui.allocate_new_ui(egui::UiBuilder::new().max_rect(centered_nav_rect), ...)` (or compute exact tab strip width and insert dynamic spacer `((total_w - nav_w) * 0.5 - left_w).max(16.0)`!).
- Active tab pill: `fill = Color32::from_rgb(38, 38, 41)`, `r = 14`, `1px` `HAIRLINE_TOP` shimmer along top edge, `TEXT_PRIMARY`; inactive tabs: `TRANSPARENT`, `TEXT_MUTED`, hover `TEXT_SECONDARY`.

---

## 6. Six Cheap Shortcuts to Avoid (Audited Against Our Current Screenshot & Code)

Comparing `step_256_media_0.jpg` + current `src/ui/*.rs` side-by-side against Photos 1–4 exposes six exact visual traps. `ui-polisher` must eliminate all six:

1. **Shortcut 1 — "Excel Spreadsheet" Keycap Clutter (68× `1.52` + 68× Neon Dots):**
   - *Current flaw:* `keyboard_widget.rs:791-810` prints `1.52` and a bright green RT dot on top of *every single* white keycap in Performance mode (and `L0` on all 68 keys in Keymap mode). It destroys Photo 1 & 2's iconic serene porcelain-white PBT look.
   - *Fix:* Keep all unselected keycap top dishes **100% clean satin-white PBT** by default. Show actuation mm *only* on selected/focused/hovered keys (plus an optional muted `mm` toggle pill under `WASD` for power users), and replace the green dot with a tiny `4×1.5px` micro-dash only when RT is enabled.

2. **Shortcut 2 — Cool Blue-Slate Palette & Heavy Boxed Borders Everywhere:**
   - *Current flaw:* `theme.rs` uses blue-shifted darks (`#121418`, `#17191D`, `#1D2026`, `#262930` with `B-R = +6..+10`) plus hard `1px` borders around the topbar, statusbar, cards, pills, and buttons. It reads as a generic web template instead of Photo 3's seamless `#0C0C0C` obsidian studio.
   - *Fix:* Switch all darks to achromatic obsidian (`#0C0C0C` seamless canvas/topbar, `#1B1B1D` cards, `#121214` recessed wells, `B-R <= 2`), remove topbar/statusbar box strokes, replace solid card borders with `rgba(255,255,255,0.06)` + the signature **1px `rgba(255,255,255,0.09)` top specular hairline**, and add soft `Frame::shadow`.

3. **Shortcut 3 — Neon-Green Spray-Paint Across Chrome (Violating the `<= 2.5%` Accent Budget):**
   - *Current flaw:* Bright `#22E568` + `#133822` borders scream from `MAD68 HE`, the entire connection pill, `Flash Kaydet`, all 4 `WASD` mini-keys, `Tetikleme` pill, `Rapid Trigger` pill, `Uygula`, `RT Uygula`, `Rapid Trigger` label, active preset, focus pill, and threshold text simultaneously.
   - *Fix:* Confine `#2CE07F` strictly to live signal/data channels: the `3.5px` connection dot, Photo-4 slider active tracks, the custom pill toggle when ON, the oscilloscope gradient trace, and the focused/pressed keycap cue. Calm every secondary pill, badge, and apply button to neutral obsidian-graphite.

4. **Shortcut 4 — Flat Wireframe Keycaps & Plastic-Sticker RGB Strips:**
   - *Current flaw:* Keycaps are drawn as two nested flat stroked rectangles with a pale `#D4D9E1` plate well, a pasted-on rectangular strap ear with a visible vertical seam, and an artificial cyan-green stop injected into `photo2_cyclic_gradient`.
   - *Fix:* Render 4-trapezoid physically lit PBT bevel faces (north bright, east/west satin, deeper south legend wall), deepen plate well shadow when RGB is off (`#54565E`), use a 4-pass soft south-weighted RGB bleed in Photo 2's true amber → peach → rose-magenta → violet → sapphire-blue spectrum + subtle desk ambient bounce behind the chassis, and merge the 45°-chamfered strap ear seamlessly with zero vertical seam.

5. **Shortcut 5 — Flat Transparent Polygon Fill on the Oscilloscope Graph:**
   - *Current flaw:* `travel_graph.rs:257` fills the area under the waveform with a single flat `rgba(34,229,104,62)` polygon and solid dark-gray horizontal lines. Next to `crop_p3_right_card.png`, it looks flat and unfinished.
   - *Fix:* Use an `egui::Mesh` vertex-colored vertical gradient (`alpha 102 → 4`), enclose the plot in Photo 3's rounded dashed precision frame (`rgba(255,255,255,0.13)`), dash the horizontal grid lines, add Photo 3's vertical live playhead drop stem with top/bottom glowing dots, and switch header controls to `26×26px` square icon buttons.

6. **Shortcut 6 — Skewed Navigation, Cramped Checkbox & Jittering Proportional Numbers:**
   - *Current flaw:* Top tabs sit off-center to the left; `Rapid Trigger` uses egui's clunky default checkbox; `0.90 mm` / `77 Hz` / `Derinlik: 0.00 mm` use proportional fonts that horizontally jitter during live polling; metric pills duplicate the slider readouts with loud green borders.
   - *Fix:* Center the 6 nav tabs horizontally across the topbar; introduce a smooth animated painter-drawn `mint_toggle` pill switch; bind `FontFamily::Monospace` (`DejaVuSansMono`) to every numeric readout and axis tick; style the 3 top metric wells as serene recessed `#121214` hero readouts (`17.5px` crisp white tabular digits + uppercase `9.5px` muted overlines, zero green box borders).

---

## 7. Prioritized Implementation Checklist for `ui-polisher`

Apply in this exact order across `src/ui/` (keep all backend/API signatures untouched and zero compiler warnings):

1. **`src/ui/theme.rs`**:
   - Migrate palette constants to achromatic obsidian (`#0C0C0C`, `#121214`, `#1B1B1D`, `#242427`, `#2C2C30`, `rgba` subtle borders, `#2CE07F` mint).
   - Register `DejaVuSansMono.ttf` / `NotoSansMono-Regular.ttf` first in `FontFamily::Monospace` (keeping full glyph fallback chain).
   - Upgrade `studio_card` with `CornerRadius::same(12)`, `Margin::same(16)`, subtle `Frame::shadow`, `BORDER` hairline, and **1px `HAIRLINE_TOP` specular line**.
   - Add `mint_toggle` (animated `32×17px` pill switch) and `draw_dashed_rounded_rect` (for Photo 3 oscilloscope frame).
   - Refine `mint_slider` to `3.5px` track height, `#2CE07F` active + `#DCDEE4` satin-white track, `r = 5.5`/`6.5` thumb, and right-aligned **monospace** numeric readout.
2. **`src/ui/app.rs`**:
   - Make topbar seamless on `BG_OUTER` (`#0C0C0C`, **no bottom divider border**), `MAD68 HE` in `TEXT_MUTED`, **truly centered** 6 nav tabs with Photo-3 `#262629` active pill + 1px top hairline.
   - Calm the right connection badge to neutral dark glass `#161618` + `BORDER` + glowing `3.5px` mint dot + `#D4D5DA` text; restyle `Flash Kaydet` to a refined studio CTA (no loud green box clash).
   - Subtle borderless statusbar with only a faint `rgba(255,255,255,0.05)` top hairline and monospace PID/path.
   - Increase `CentralPanel` horizontal margin to `20px` and column gutter to `14px`.
3. **`src/ui/keyboard_widget.rs`**:
   - Add overhead studio softbox pool + 5-zone obsidian desk RGB bounce + 3-layer ambient drop shadow.
   - Upgrade strap ear to seamless 45°-chamfered polygon; refine 3-band beveled chin + 3-pass debossed `M A D L I O N S`; add subtle edge shading + 2-layer shadow to kitsune lanyard.
   - Implement 4-trapezoid physically lit PBT keycaps with concave satin-white top dish (`#F2F1F5`, zero wireframe box stroke), crisp south-facing side-printed legends, and 4-pass south-weighted Photo 2 RGB bleed (amber → peach → rose-magenta → violet → sapphire-blue — remove artificial cyan-green stop).
   - Clean up keycap clutter: pure white top faces by default (values shown only on selected/focused/hovered keys or when optional `mm` chip is toggled), minimalist `4×1.5px` RT micro-dash, and frameless Photo-3 floating `WASD` cluster top-left.
4. **`src/ui/switch_dial.rs`** *(zero switch illustration / zero dial!)*:
   - Restyle top 3 metric pills as serene recessed `#121214` hero readouts (`9.5px` uppercase muted overline + `17.5px` crisp white monospace digits, tiny mint dot for RT ON).
   - Replace `Rapid Trigger` checkbox with `mint_toggle`; calm `Uygula`, `RT Uygula`, `Kaydet` to neutral `#242427` studio buttons; refine the 4 FPS preset segmented buttons (`ACCENT_MINT_SUBTLE` + tiny mint dot when matched).
   - Generous `8px`/`12px` vertical rhythm matching `Canlı Test` card height cleanly.
5. **`src/ui/travel_graph.rs`**:
   - Replace header text+icon pills with Photo 3's crisp `26×26px` rounded square icon buttons (with hover tooltips) and monospace `Hz · ms` readout.
   - Restore Photo 3's rounded **dashed precision frame** around the `#121214` plot (zero filler text, zero warning triangle).
   - Implement dashed horizontal grid lines, monospace Y-axis labels, **`egui::Mesh` vertical alpha-gradient emerald area fill**, and Photo 3's live vertical playhead drop line with top/bottom glowing dots.
6. **`src/ui/tabs.rs`**:
   - Harmonize all 5 secondary tabs (`Aydınlatma`, `Tuş Atama`, `Gelişmiş Tuşlar`, `Makro & Donanım`, `Profiller`) with the new obsidian tokens, `mint_toggle` for hardware switches, and restrained green discipline so every tab shares identical visual DNA.

---

## 8. Side-by-Side `/stil` Verification Rubric (For `@verifier`)

When reviewing live screenshots of `Performans` and `Aydınlatma` side-by-side against Photos 1–4, judge strictly against the `/stil` gold standard — **"Would a discerning designer believe the same studio made both?"**:

- [ ] **Zero switch/radar/clutter:** No 2D/3D switch art, no circular tick dial, no warning-triangle filler copy.
- [ ] **Achromatic Obsidian Coherence:** Topbar blends seamlessly into the `#0C0C0C` canvas; cards sit cleanly as `#1B1B1D` matte-glass surfaces with visible `1px` top specular hairlines and zero harsh blue-gray box outlines.
- [ ] **Strict Green Discipline (`<= 2.5%` chrome):** No green box spam in the topbar or cards; `#2CE07F` reads like an intentional laser accent on sliders, toggle, oscilloscope curve, connection dot, and selected/active key only.
- [ ] **Authentic White MAD68 HE (Photos 1 & 2):** Keycaps look like sculpted satin-white PBT (zero `1.52` spreadsheet noise across unselected keys!), soft south-weighted amber→rose→violet→sapphire RGB bleed glows smoothly between keys, strap ear merges seamlessly with 45° chamfer, `M A D L I O N S` chin looks debossed, and kitsune lanyard sits naturally with soft shadow.
- [ ] **Photo 3 & 4 Signature Fidelity:** Centered pill nav, frameless floating `WASD` cluster, crisp `3.5px` mint/white sliders with monospace readouts, dashed oscilloscope frame with smooth vertical emerald gradient + playhead drop line, `26×26px` square icon buttons, and **zero missing glyphs (`□`)** anywhere.
