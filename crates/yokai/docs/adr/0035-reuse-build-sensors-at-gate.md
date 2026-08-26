# Reuse green Build sensors at the supervisor gate

After tengu Build converges, the supervisor may reuse that sensor pass for the
phase gate when Seal left the **product tree** unchanged: the worktree product
fingerprint captured after the green Build sense equals HEAD’s product
fingerprint after Seal (volatile `.koi/run/` excluded from both). Otherwise
sensors re-run. Backlog `[done]`, commit-made, and clean-tree checks stay mandatory.
Cuts a duplicate cargo (etc.) pass on the common path (Seal commits the already-
sensed product + working-folder bookkeeping) without letting Seal mutate product
code unnoticed.
