# Usage videos

The short terminal recordings on the site (`site/public/media/`) come from the
[VHS](https://github.com/charmbracelet/vhs) tapes in this folder, run against the demo repository in
[`../demo-orders-export/`](../demo-orders-export/): a tiny sales-orders service with a prepared
`.koi/` (the weekly CSV export from the Harvest Engineering story, refined into three phases).
The site's rules for them are in [`site/DESIGN.md`](../../site/DESIGN.md) › Media.

## Re-record

Needs `vhs` (and `ttyd`), `ffmpeg`, `jq`, `bun` and `expect` (part of macOS):

```bash
brew install vhs ffmpeg jq           # vhs pulls in ttyd
bash scripts/record-videos.sh        # every tape
bash scripts/record-videos.sh home-plan yokai-setup
```

The script works in a temporary directory with a throwaway `HOME`: it installs `koi` from the
release in `.release-please-manifest.json` (override with `KOI_VIDEO_VERSION`), runs
`koi setup --yes` (which installs `yokai`), copies the demo repository and makes it its own Git
repository, then runs each tape and writes `<name>.webm`, `<name>.mp4` and `<name>.webp` into
`site/public/media/`. It prints each video's length and sizes; keep every file under 1.5 MB. Your
real `HOME`, agent logins and this checkout's history are never touched.

Re-record after a release that changes what `koi` or `yokai` print, and look at the result before
committing: a tape waits for text on screen (`Wait+Screen`), so a renamed button makes it time out
rather than record the wrong thing.

## Tapes

| Tape | Shown on | What it records |
| --- | --- | --- |
| `home-plan` | not on the site (the Home page has no videos: they competed with the koi and the glass for the GPU) | The plan on disk: `.koi/run/`, `koi board status`, the verification bar |
| `home-build` | not on the site (tab 2 waits for a real agent run) | The board steps and checks `/junji next` takes, typed by hand |
| `yokai-setup` | docs › Yokai | `yokai setup` up to Start run and the cockpit opening on P0 |
| `getting-started` | Getting started | The koi installer, `koi setup --yes`, `koi doctor` |
| `koi-setup` | docs › Install | The interactive `koi setup`: welcome, agents, options, install, summary |
| `koi-setup-failure` | docs › Install | `koi setup` when the yokai installer cannot be downloaded (its URL points at a release that does not exist) |
| `koi-status` | docs › Install | Bare `koi` with one skill copy behind, `koi setup --sync`, then bare `koi` again |
| `yokai-run` | not yet on the site (meant for Cockpit and headless, Run on its own, Terminal dashboard, goal and the Harvest story) | A full run of the three phases with a real agent |
| `settings` | none | Shared size, font and ink-on-paper theme |

To record something the released `koi` does not have yet, run with `KOI_VIDEO_LOCAL=1`: the script
builds `koi` from this checkout and puts it over the released one; skills and `yokai` still come
from the release. The `koi-*` tapes set their own `PATH`, so the agents they detect are the folders
the tape creates, not what the recording machine has installed.

Each tape's header comments tell the script what it needs (`# home:`, `# agent:`) and how
to encode it (`# poster:`, `# speed:`, `# fit:`); `scripts/record-videos.sh` documents them.

## What needs an agent

Everything above except `yokai-run` runs without a coding agent, so the recordings stop where an
agent would start: `yokai-setup` ends as Start run hands the first phase to the agent, and
`home-build` shows the board commands without the code an agent would write. `yokai-run` (untested)
needs a working agent in the throwaway `HOME`; the script records it only when `ANTHROPIC_API_KEY`
is set, and skips it otherwise. Never copy an agent login into the throwaway `HOME`.

To embed a new recording, add its caption and description in both languages to
`site/src/lib/clips.ts`, then write `<Clip name="…" />` on its own line in both the English `.mdx`
and the Portuguese `.md` page, or use `<Clip name="…" lang={lang} />` in a page component.
