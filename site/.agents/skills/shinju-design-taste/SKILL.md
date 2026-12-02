---
name: shinju-design-taste
description: Design Koi-style editorial product sites and documentation with Caixa-inspired grayscale layouts, engraved playing cards and organic ambient motion. Also create Japanese painterly pixel scenes and compact pixel emblems.
---

# Shinju design taste

Choose the direction by deliverable. A website can combine a quiet editorial interface with one expressive illustrated interaction.

- **Product site, landing page or handbook:** read [Editorial sites](references/editorial-sites.md) for voice, composition, type, navigation, transitions and acceptance checks.
- **Illustrated deck or verb cards:** read [Engraved cards](references/engraved-cards.md). Use the bundled ace for the print treatment and the complete deck to judge consistency.
- **Living ambient illustration:** read [Swimming motion](references/swimming-motion.md) for head-led articulation, propulsion, intermittent wakes and rendering.
- **Painterly pixel scene or emblem:** use the workflow below. Its landscape crop, pixel edges and lighting belong to this illustration mode.

## Motion: the background never flashes

- Change light, gradients, glass and blur only through opacity, over 600–900ms on a symmetric curve. Never animate a blur radius and never swap such a class abruptly. Keep the blur on a fixed layer and fade only that layer.
- Never fade or move frosted glass, or an element that contains it: below opacity 1 the glass loses its backdrop and snaps back at the end, and a translating or fading backdrop-filter makes WebKit re-render the blur on every frame. Keep the pane still at full opacity and animate only the content inside it.
- Ambient effects that stop (paused fish, wakes, rings) dissolve over about 600ms. They never vanish between two frames.
- Replace a still with live drawing only after the first drawn frame is on screen, with a 400ms crossfade. Start optional rendering after load, first paint and an idle period.
- Usage recordings (real terminal runs, never staged) are the one moving image besides ambient scenes: monochrome, muted, 15–60s, a fixed aspect ratio, playing only while in view, with a visible Pause button, and only the poster under reduced motion or Save-Data. Koi's rules are in the site's `DESIGN.md` › Media.
- Scroll entrances: each block fades and rises 8–12px over roughly 200ms, once, with at most one short stagger step and no blur. Start the entrance before the block reaches the viewport (a positive bottom root margin), so it is finished as it arrives. Hide only blocks that start below the viewport, so content is never hidden before or without JavaScript. With reduced motion, fade without moving.

## Painterly pixel illustration

The scene should read twice: **a painting at thumbnail size, deliberate pixel clusters at full size**. The Japanese references establish a way of drawing. Keep the user's subject, place, and period: a radio repair can look like this without becoming a shrine scene.

## Choose one reference

Open the closest image below and attach the actual image to the generation request. Paths are relative to this `SKILL.md`; resolve them from the skill folder regardless of the working directory. Choose by framing and light, not by which picture contains the closest object.

- [Lamplit interior](assets/lamplit-interior.png) — for a decision or an action at arm's length. The figure, fingertip, and bright route form one sightline. Behind them, the room is barely lit.
- [Daylit figure](assets/daylit-figure.png) — for a single expressive subject. Backlight catches the crane's crown and wrist; rows of overlapping feather tips describe the wing even on its shadow side.
- [Terraced valley](assets/terraced-valley.png) — when the place carries the story. Water and banks pull the eye past the foreground worker into successive ridges. Near soil has clods; distant hills resolve into silhouettes.
- [Night landscape](assets/night-landscape.png) — when several pools of activity share one setting. Cool moonlight connects the water across the scene; lamplight reaches only the person and timber beside it.
- **Only for a logo, stamp, or avatar:** use the [pixel mask](assets/pixel-mask.png). Draw an isolated contour on a transparent grid, using contiguous square clusters of slate, blue-gray, pale ivory, and vermilion. Check the requested icon size and export with hard pixel edges. The scene workflow below is for painted illustrations.

## Direct the image

1. **Stage a moment.** Choose what the viewer should notice first. For a verb, show contact and consequence: the potter's thumb presses into the clay and a lip rises behind it. For a place, choose a foreground shape that leads to the activity. For a sequence, carry two landmarks between frames and change the visible state of the work.
2. **Write the brief in two parts.** Describe the new shot first: subject, viewpoint, focal object, setting, light source, and crop. Then tell the generator what to take from the attachment: pixel scale, modeling, edge treatment, and falloff. Give it two materials in the **new** scene to render differently. Use the requested aspect ratio; default to a full-bleed 3:2 landscape. Keep labels in the surrounding layout unless the brief calls for lettering.
3. **Render.** Use a reference-capable image generator when available. With a text-only generator, spell out the visual cues in the next example and adapt them to the subject. If rendering is unavailable, deliver the ready-to-run prompt and the reference file together, labeled **unrendered**. A coded scene or enlarged sprite does not test this painted finish.

**Example — an independent radio station.** Attach *Lamplit interior*:

> Inside a late-night radio booth, seen over the engineer's shoulder. She eases one brass fader upward; the illuminated needle beside her fingertips has just lifted. Frame her cuff, hand, and console as one diagonal; leave the racks behind her a quiet blue-black. The meter is the warm source. Its light picks out the weave on the turned cuff and a thin hard glint on the metal slot, then dies away across the desk. Full-bleed 3:2 illustration, no lettering.
>
> Use the attachment for its rendering, not its contents. Make this a miniature painting built out of fine, irregular pixel clusters. Turn the cuff through several close shadow colors before its lit edge; keep the metal glints short and sharp. Soften the distant racks by reducing contrast and detail. At viewing size the forms have weight; up close the color steps are visible.

## Compare before delivery

View the generated image beside the reference, first small and then at equal pixel size. **Small:** is the intended action or place readable without a caption? **Full size:** follow the light across one curved surface. Does it turn through midtones before reaching shadow? Can you tell two materials apart by their marks alone? Compare a foreground edge with a distant one: the eye should settle at the intended subject.

If the silhouette works but the interior looks cut from flat paper, keep the composition and regenerate for that surface: *“Keep the hand and fader in place. Under the cuff, break the broad violet shadow into curved folds; reserve the sharpest warm pixels for the metal.”* If everything looks equally gritty, ask for quiet shadow masses and concentrate the smallest marks at the point of contact. Deliver the rendered image after inspecting it; distinguish the checks it passed from any remaining mismatch.
