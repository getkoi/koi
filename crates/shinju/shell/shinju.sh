# Shinju shell helpers — source this file so `shinju` / `sj` cd into the new worktree.
# The binary prints the absolute worktree path on stdout; diagnostics go to stderr.
#
#   source ~/.cargo/bin/shinju.sh

shinju() {
  local dir
  dir="$(command shinju "$@")" || return
  cd "$dir" || return
}

sj() {
  shinju "$@"
}
