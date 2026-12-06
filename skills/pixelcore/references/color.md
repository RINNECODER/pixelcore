# Colour — how to decide a palette for this scene

Nothing here is a palette. It is how to reason toward one from the brief, and how to check the result. Every hue,
step count and contrast below is an outcome of the scene's subject, light and mood: write down why for each choice in
`DECISIONS.md`. If you catch yourself reaching for the same colours as the last scene, stop and re-derive them.

`scripts/color.mjs` is mechanism only: OKLCH maths, a ramp builder whose every input is an argument, and `measure`,
which reports what a frame does (value spread, temperature of lit vs shaded px, chroma by value, hue clusters). It
never proposes colours.

## 1. Decide in this order

1. **Value first.** Squint at the plan: which 3–5 value bands carry the composition, where the darkest dark and the
   lightest light sit (usually at the focal point, next to each other). A palette that fails in greyscale fails in
   colour. Decide the value range of each depth plane before any hue.
2. **The light's colour, then the shade's.** Every visible colour is a material under a light. Name each light source
   and its colour from the subject (sodium lamp, overcast sky, candle, neon, moon, fire, screen). Shade is not "darker":
   it is the surface lit by whatever is left — the sky, a bounce, a neighbouring emitter. So the shade's hue comes from
   the fill, and its temperature usually opposes the key's. Which way it opposes depends on the scene; there is no
   default direction.
3. **Local colour of each material.** What the thing is (rusted steel, wet tar, painted wood, skin) sets its hue family
   and how saturated it may be. Light and shade then bend that hue toward their own colours.
4. **Harmony as a decision, not a rule.** Pick the relationship from the mood and say it: analogous (calm, unified,
   one-light scenes), complementary or split (tension, two competing sources), triadic (playful, busy), monochrome plus
   one accent (isolation, focus). The harmony governs the big areas; it does not forbid a small foreign accent.
5. **Accent and rarity.** The most saturated colour is the rarest. Decide which one thing earns it and how much of the
   frame it may take; everything else steps down in chroma.
6. **Air.** Distance pulls value, chroma and hue toward the air's colour (fog, haze, night sky, dust). Decide the air's
   colour from the scene, then how fast each plane gives in to it.

## 2. Ramps

- **A ramp is a path, not a line.** Along a material's ramp, hue moves (toward the light colour as it brightens, toward
  the fill colour as it darkens), chroma usually rises toward the middle and falls at both ends, and value steps are
  even to the eye (use OKLCH lightness, not RGB). How far hue moves is a decision: a lot for stylised, saturated
  scenes; little for muted, naturalistic ones.
- **Step count follows size and importance**: a big, slowly curving surface needs more steps; a small prop reads with
  three. Too many steps on a small object turns into noise; too few on a big one bands.
- **Emitters are ramps too.** A glowing core approaches the light's colour at very high value with chroma falling
  away; its surroundings take the light's hue at lower value. A light that is pure saturated colour at its core reads
  as paint, not as light.
- **Shared steps tie the scene together.** Where two materials meet in the same light, let their darks (or their
  lights) converge on shared or near-shared entries. A palette where every ramp is isolated reads as stickers.
- **The palette must contain what the light makes.** If a pink neon lights blue steel, the steel ramp needs the
  steps of steel-under-pink, or the snap will invent foreign hues or rings.

## 3. Smoothness without blur

- Light falloff is shown as **steps plus a transition**, not as hard rings: an ordered dither or an authored cluster
  edge between two neighbouring steps, 2–3 px wide, only where two steps meet. Rings come from too few steps, from
  steps of unequal perceived spacing, or from a missing in-between hue.
- Dither within one ramp or between ramps that share a value; dithering across a large value jump reads as texture.
- A gradient across a big flat area (sky) gets more steps, not more dither.

## 4. Checks (run `node scripts/color.mjs measure frame.png`)

| question | what to look at | when it is wrong |
|---|---|---|
| does it read in greyscale? | value histogram, value of the focal region vs surroundings | the focal point is not the extreme; bands merge |
| do light and shade differ in temperature? | mean hue/temperature of lit px vs shaded px | identical: shade is just "darker", the scene looks grey and flat |
| is chroma organised? | chroma by value band | max chroma everywhere: garish; flat chroma: muddy |
| is the accent rare? | share of px within the most saturated hue cluster | the accent covers a large share: it stops being an accent |
| does distance recede? | per-plane value range and chroma | far planes as contrasty as near ones: no depth |
| is it the brief's world? | your own words, without the brief | you could describe last scene's palette the same way |

Write the measured numbers and your call into `DECISIONS.md`; change the decision, not the check, when they disagree.
