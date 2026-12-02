# demo-orders-export

A tiny sales-orders service, used to record the usage videos on the koi site
(see [`../videos/`](../videos/)). It has the weekly CSV export from the Harvest Engineering story
prepared as a Junji run: `.koi/run/` holds the plan, the context, the method and a board with three
phases, and `.koi/sensors/` holds the one check (`npm test`).

The `.koi/` files were written by hand to match what `/junji begin`, `plan` and `refine` produce, so
the recordings can start from a refined plan without an agent. `scripts/record-videos.sh` copies this
folder elsewhere and makes it its own Git repository before running anything; nothing runs here.

```bash
npm test   # node --test, Node 18+
```
