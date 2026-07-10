# Oni and Tengu are independent implementation harnesses

The yokai Driver now delegates each phase to one of two method-agnostic
implementation harnesses over the shared tori Connector: **oni** executes exactly
one agent Turn, while **tengu** runs its bounded self-correction loop inside the
Plan → Build → Seal Flow. The user-facing selector is a hard cut to
`flow: oni | tengu`; `single-turn` is not retained as an alias. A missing config
still falls back to oni, while `yokai init` still recommends tengu.

Both harnesses are independent `lib + bin` crates. Neither depends on the other,
reads `.junji/`, commits, marks a Phase done, or replaces yokai's post-Flow
Contract verification. Oni returns a Turn summary rather than a correctness
verdict; Tengu's convergence Verdict remains only an input to the Contract.
Yokai owns Junji-specific prompting and persists the selected harness in its
audit records. No shared harness trait or common type crate is introduced: the
compile-time Flow dispatch is the only integration seam, and tori remains the
only genuinely shared port.
