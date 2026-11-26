# retroGG — design notes

## Brief

- **Subject:** retroGG, a personal retro game library and RetroArch launcher.
- **Audience:** one person on a Steam Deck, holding it at arm's length, thumbs on the D‑pad.
- **Job:** open, see the collection as artwork, pick a game, press A, play. Saves and
  achievements are handled in the background.
- **Constraints:** a 1280×800 landscape display, controller first (touch and mouse too), offline
  first, low memory, SteamOS (Linux). This is a desktop app, not a website, so the web‑only parts
  of the award checklist (SEO, sitemap, OG, phone layout) don't apply. Design, usability,
  motion, accessibility and performance all do.

## Concept

Three candidates from different territories:

| | Idea | Anchor | Signature | O / F / Fe / P |
|---|---|---|---|---|
| A. Material | **The slot.** Every game is a cartridge waiting to be seated. Focus pulls one forward out of the shelf, and PLAY pushes it down into the slot while the screen powers on | Retro games were physical media you pushed into a slot. Each console's media had its own colour and shape | the PLAY "insert": the cover drops into a slot line and a power‑on line opens the screen | 4 / 5 / 5 / 2 |
| B. Process | Memory card: the library is laid out in "blocks" like a console memory card manager | how players actually saved progress | blocks fill as saves appear | 3 / 3 / 4 / 3 |
| C. Name | "GG" means "good game": every screen ends as a match result | the name | a results card after each session | 3 / 3 / 4 / 4 |

**Picked: A, the slot.** It's the strongest fit for a launcher, and it gives every screen its rules.
From C, the session summary toast after RetroArch closes ("GG · 42 min") is kept as a detail.

```
Idea:        Your games are cartridges on a shelf. Focus pulls one out, PLAY seats it.
Metaphor:    a console's cartridge slot, plus the label strip on each game's physical media
Signature:   PLAY: the cover drops into the slot line, the power LED lights, and a horizontal
             power-on line opens to white and fades (CRT power-on) as RetroArch launches.
Emotion:     the quiet click of a cartridge seating. Calm, physical, a little ceremonial
Motion verb: "seat": things slide along a rail and settle with a firm stop, with no bounce.
             Focus lifts a card 6px out of the shelf, and its slot line lights in its console colour.
Screenshot:  the home shelf with one cover lifted and its console-coloured slot line glowing
             under it, over a large dim cover backdrop
```

Rules the concept gives us:
- **Slot line:** every focusable card or row has a 3 px "slot" under it, lit in its console's
  **media colour** when focused. It's the focus indicator, so it's always visible and
  controller‑first.
- **Media colour:** each console has one label colour, taken from its era's media (cartridge
  plastic, disc label), and it's the only colour that appears on a card. The interface itself
  stays monochrome, and the colour comes from the games.
- **Power LED:** the one accent (#ff5a36). It appears only for "ready to play" and "playing".
- **Missing art:** a game without a cover gets a designed blank cartridge label: its media colour,
  a handwritten-style title in the wide display face, and the file name in mono. It's honest and
  on concept, so no game is ever left as an empty grey box.
- **Mono carries real data:** CRC32 hashes, file sizes, core names and save timestamps.
  Mono is never used for decoration.

## System

**Palette** (smoked console plastic and label paper):

| Role | Hex | Use |
|---|---|---|
| ground | `#0f1012` | app background (smoked plastic) |
| raised | `#17181b` | sheets, rows, inputs |
| ink | `#ecebe6` | primary text (label paper) |
| muted | `#9a9ca3` | secondary text (7.1:1 on ground) |
| line | `rgba(236,235,230,.12)` | hairlines |
| led | `#ff5a36` | power LED accent: PLAY, playing state |

Media colours (one per console, used for slot lines, label strips and blank labels): NES
`#c8c4bc`, SNES `#8a7fd1`, N64 `#55a36b`, GB `#a3b86a`, GBC `#d9a43b`, GBA `#6c6fe0`, NDS
`#b9c0cc`, 3DS `#d1495b`, SMS `#e2533f`, MD `#4a90e2`, GG `#e8a33d`, Saturn `#9aa0ad`, DC `#f08a3c`, PS1
`#b0b6c3`, PS2 `#3f6fd8`, PSP `#d6d9e0`, Other `#8f8f8f`.

**Type**
- Display: **Panchang** (Fontshare), an ultra-wide face like cartridge-label logos. Used for
  game titles, section titles and the wordmark only. Tracking −0.02 to −0.04em, leading 0.95.
- Text and UI: **General Sans** (Fontshare), 15 to 18 px at handheld distance, and never below 13 px.
- Data: **Azeret Mono** (Fontshare), used for hashes, sizes, cores and timestamps, in tabular figures.

**Grid:** a 1280×800 frame, a 232 px rail on the left, and a 40 px content gutter. The library grid has 6
columns at 1280 and adapts down to 4 or up to 8 with `auto-fill`. Section rhythm alternates between the hero,
shelf rows and dense grids.

**Shape:** 10 px radius on covers and sheets, 999 px on chips and buttons, and 0 on slot lines.

**Motion:** one family, `cubic-bezier(.2,.8,.2,1)` ("seat"), 160 to 220 ms for focus and
420 to 600 ms for page and sheet moves. No bounce. Big things move slower than small things. Under reduced
motion, everything except colour is instant.

**Idle:** the home backdrop (the cover of the focused or last played game, enlarged and blurred)
drifts slowly on one clock, and the focused slot line breathes at about 4 s. Both pause when the window is
hidden or a game is running.

## Composition

```
HOME                                       GAME
┌────┬──────────────────────────────┐     ┌────┬──────────────────────────────┐
│rail│ [backdrop: blurred cover]    │     │rail│ ┌──────┐ TITLE (Panchang)     │
│    │ ┌────┐  CONTINUE             │     │    │ │cover │ ▌SNES · 1991 · Dev    │
│ ●  │ │cover│ TITLE IN PANCHANG    │     │    │ │      │ [▶ PLAY] [★] [MANAGE] │
│    │ └────┘  ▌SNES  last played…  │     │    │ └──────┘ About / Saves / Achv  │
│    │         [▶ PLAY]             │     │    │ hash·size·core   ...scroll... │
│    │ Recently added ─────────────▶│     │    │                              │
│    │ [▢][▢][▢][▢][▢][▢]           │     └────┴──────────────────────────────┘
│    │ Favorites ─────────────────▶ │     LIBRARY: filter strip + count, then a
└────┴──────────────────────────────┘     dense 6-col grid (or list rows)
 hint bar: Ⓐ Select  Ⓑ Back  Ⓨ Favorite  Ⓧ Search   LB/RB Section
```

## Genericness test

- A generic model would build "Steam clone: blue accent, gradient header, cards with shadows". **Changed:**
  the interface is monochrome and the colour comes only from per-console media colours, focus is a
  lit slot line instead of a blue glow ring, and PLAY is a ceremony instead of a button press.
- A generic model would use Inter. **Changed:** Panchang wide display paired with General Sans.
- A generic model would leave unknown games as grey placeholder boxes. **Changed:** a designed blank cartridge label.
