# One agent turn (`yokai turn`)

`yokai turn <agent> [prompt]` hands one prompt to another coding agent and prints what it
does. The other agent starts **cold**: it sees none of this conversation. It acts without
asking and may edit the repository, and nothing checks its work. You are the check.

## Steps

1. **Name the recipe** the request fits: image, code task, review, or free prompt (below).
2. **Settle the agent and the model.** Take what the user named. For the rest, look:
   `yokai turn --list` prints the agents, `yokai turn --list <agent>` prints that agent's
   models with the default marked `*`. Reuse the choice already made in this conversation
   for the same recipe. Ask the user only for what is still open, in one question whose
   options are the installed agents (and the models, when the user cares which). Done when
   you hold one installed agent, and a model or the decision to use its default.
3. **Write a cold prompt.** State the task, the files it touches, what done looks like and
   what to report back. Give paths relative to the repository root. Done when a reader with
   only that prompt could do the task.
4. **Run it** from the repository root. A turn can take minutes: give the command a long
   timeout or run it in the background. Send a long prompt on stdin (`-`); stdin is then
   the whole prompt, so the instructions go in it, ahead of the material.
5. **Verify with the recipe's check**, then tell the user what the agent did and what you
   checked. Done when the check ran, or you said plainly that it could not.

```bash
yokai turn <agent> [--model <id>] [--wait-for <file>] "<prompt>"
{ echo "<instructions>"; git diff; } | yokai turn <agent> -   # stdin is the whole prompt
```

## Recipes

**Image, generate or edit.** Put the output path in the prompt and pass the same path to
`--wait-for`: some agents finish the image after their turn, and the flag keeps them alive
until the file exists. State the size or aspect ratio. Ask for the agent's own image tool,
so it does not draw with code. For an edit, name the reference image and a *different*
output file. Check: open the file and look at it.

**Code task.** Start from a clean `git status`, so the diff afterwards is the agent's.
Check: read `git diff`, then run the project's own checks. The result is yours to stand
behind.

**Review or second opinion.** Send the instructions and then the material on stdin. Say
what to look for, and say "do not edit any file".
Check: `git status` shows no change. Relay the findings as that agent's opinion, next to
your own.

**Free prompt.** Any other request. Check what the prompt asked for.

## Reading the result

| Exit status | Meaning |
| --- | --- |
| `0` | The agent ended its turn. Read its text: a refusal or an account error arrives as text |
| `1` | The turn failed: agent not installed, not logged in, crashed, timed out |
| `2` | The agent stopped early, or the `--wait-for` file did not appear |
| `141` | The reader of stdout went away; the turn was cancelled |

- **The default model can be unusable on the user's account.** The turn then ends `0` with
  the provider's error as text. Pick another model from `--list` and run again.
- **Image tools vary by agent and account.** An agent may have none, or its provider may
  refuse. The agent's text says which; try another agent from `--list`.
- **Work an agent leaves running dies with the turn**, unless the agent reports it as a
  subagent or `--wait-for` names its output file.
