# gh clones owner/repo caches

`sj add owner/repo` runs `gh repo clone owner/repo <dest> -- --bare` so GitHub
auth, SSH vs HTTPS, and GH Enterprise follow the user's `gh` config. Local
paths and non-shorthand URLs (`https://…`, `git@…`) stay `git clone --bare`.
Fetch, worktrees, and status stay git. Missing `gh` fails with an install /
`gh auth login` hint. Override the binary with `SHINJU_GH`.
