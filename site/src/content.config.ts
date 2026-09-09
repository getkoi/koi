import { defineCollection } from "astro:content";
import { glob } from "astro/loaders";
import { z } from "astro/zod";

const docs = defineCollection({
  loader: glob({ pattern: "**/*.{md,mdx}", base: "./src/content/docs" }),
  schema: z.object({
    title: z.string(),
    navLabel: z.string(),
    description: z.string(),
    section: z.enum([
      "start",
      "junji",
      "yokai",
      "orihon",
      "sensors",
      "sandbox",
      "reference",
    ]),
    kind: z.enum(["hub", "tutorial", "how-to", "explanation", "reference"]),
    order: z.number(),
  }),
});

const blog = defineCollection({
  loader: glob({ pattern: "**/*.{md,mdx}", base: "./src/content/blog" }),
  schema: z.object({
    title: z.string(),
    description: z.string(),
    publishedAt: z.coerce.date(),
    author: z.enum(["matheusps"]),
    coverImage: z.string(),
    coverAlt: z.string(),
    ogImage: z.string(),
    tags: z.array(z.string()).default([]),
    draft: z.boolean().default(false),
  }),
});

export const collections = { docs, blog };
