# Story illustrations

Prompts for the story plates, in the same taste as the verb cards in `public/art/verbs/`: a
Japanese animal doing careful hand work, drawn as a fine pen-and-ink engraving on white.

## Style line

Put this before every scene:

> Fine pen-and-ink engraving in the style of a natural-history plate, dense cross-hatching and
> stippling, black ink on a pure white ground, no background wash, no colour, no border, no text.
> The subject sits on a small patch of ground with a soft hatched shadow. Japanese animals and
> Japanese hand tools, drawn with accurate anatomy and calm, absorbed expressions. Landscape,
> 3:2.

## The Paths of Koi (`public/blog/koi-paths/`)

| File | Scene |
|---|---|
| `00-three-paths.webp` | Seen from above, a stream forks into three channels between mossy stones; one koi swims down each channel. |
| `01-quiet-engineer.webp` | A tanuki sits on a low wooden dock with a bamboo fishing rod, its tool bag closed beside it, watching the float. A teapot and a cup rest on the planks. |
| `02-productivity.webp` | A Japanese macaque tends four small water wheels set in a row on parallel channels, adjusting one sluice gate while the others turn on their own. |
| `03-diversification.webp` | A rabbit kneels in a small garden of five different potted plants (a bonsai pine, bamboo, a chrysanthemum, a gourd vine, a sapling), watering one with a ladle. |

## Harvest Engineering (`public/blog/harvest-engineering/`)

Keep the file names, so the article and its Portuguese twin need no change.

| File | Scene |
|---|---|
| `01-fertile-soil.webp` | A rabbit in a straw hat works the soil of a terraced rice bed with a long hoe; a row of small stakes marks the plot. |
| `02-walk-the-field.webp` | A rabbit crouches by a paper lantern and studies a small field map, with a few paper markers pinned beside the planting rows. |
| `03-plant-the-seeds.webp` | An otter presses seedlings into ordered rows while a rabbit checks the order against an unrolled scroll. |
| `04-let-it-grow.webp` | A fox sits upright at the edge of the rows at night, watching the young plants; behind it, the rabbit writes at a low desk inside a small open pavilion. |
| `05-harvest.webp` | A rabbit inspects a bound rice sheaf, grain by grain, beside a stack of sheaves tagged with small paper seals. |
| `06-care-for-the-field.webp` | A rabbit repairs a wooden irrigation gate with a mallet, a notebook open on a stone beside it. |

## After generating

1. Save each plate as a 768 × 512 WebP under the file name above. The plates are greyscale; add a
   new raster in grey or the page shows it in colour (`DESIGN.md`, section 2).
2. For The Paths of Koi, change the four `.svg` links to `.webp` in
   `src/content/pt/koi-paths.md` and `src/content/blog/koi-paths.mdx`, and the teaser image in
   `src/ui/StoryTeaser.tsx`. Then delete the `.svg` files.
3. Build the 480 px copies and the placeholders:
   `npm i --no-save sharp@0.35.4` and `pnpm tsx scripts/image-variants.ts`.
4. Update the image alt text in both languages to match the new scene.
5. `pnpm test` fails while a copy or placeholder is missing.
