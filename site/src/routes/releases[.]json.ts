import { createFileRoute } from "@tanstack/react-router";
import { releasesResponse } from "../lib/releases";

// The release list `koi update` reads; see src/lib/releases.ts.
export const Route = createFileRoute("/releases.json")({
  server: {
    handlers: {
      GET: () => releasesResponse(process.env.GITHUB_TOKEN),
    },
  },
});
