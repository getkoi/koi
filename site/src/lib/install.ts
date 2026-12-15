// The prompts a user pastes into their coding agent, and the guides the agent
// reads and follows: /install.md installs koi, /start.md goes from nothing to
// a running project in one conversation. The landing page carries the start
// prompt; the docs (<InstallPrompt />) and the READMEs carry the install
// prompt; llms.txt links both guides. scripts/content.ts writes the guides.
import { origin, repo, words, type Language } from "./site";

export const installGuideUrl = origin + "/install.md";

export const installPrompt: Record<Language, string> = {
  pt: `Instale o koi nesta máquina: leia ${installGuideUrl} e siga os passos.`,
  en: `Install koi on this machine: read ${installGuideUrl} and follow it.`,
};

export const startGuideUrl = origin + "/start.md";

export const startPrompt: Record<Language, string> = {
  pt: `Configure o koi e rode o meu projeto com ele: leia ${startGuideUrl} e siga os passos.`,
  en: `Set up koi and run my project with it: read ${startGuideUrl} and follow it.`,
};

export const installPromptLabel: Record<Language, string> = {
  pt: "Cole no seu agente",
  en: "Paste into your agent",
};

// The installer command the install page pins (release-please keeps it on the
// current release), so the guide never names a version of its own.
export function pinnedInstaller(installPage: string) {
  const command = installPage.match(
    /^curl .*\/releases\/download\/v([^/\s]+)\/koi-installer\.sh \| sh$/m,
  );
  if (!command)
    throw new Error("the install page no longer pins koi-installer.sh");
  return { command: command[0], version: command[1] };
}

// What an agent reads at /install.md. Every step ends on something it can check.
export function installGuide(installPage: string) {
  const { command, version } = pinnedInstaller(installPage);
  return `# Install koi

You are a coding agent installing koi ${version} for the user. Run the steps below in order, in a
shell on the user's machine. Run only the commands on this page. Ask the user only where a step
says to ask or to stop.

koi is a command-line program that installs the Junji skill into coding agents, and Yokai, the
optional driver that runs prepared phases unattended. Source: ${repo}. The same steps for a
human reader: ${origin}/en/docs/koi/install

## 1. Check the machine

Run \`uname -s\`. Continue on \`Darwin\` or \`Linux\`. On anything else, stop and tell the user that
koi supports macOS and Linux.

Run \`koi --version\`.

- It prints \`koi ${version}\` or newer: go to step 3.
- It prints an older version: run \`koi update\`, then go to step 3.
- The command is not found: go to step 2.

## 2. Install the koi command

\`\`\`bash
${command}
\`\`\`

The installer puts \`koi\` in \`\${CARGO_HOME:-$HOME/.cargo}/bin\`. If your shell does not find
\`koi\` afterwards, call it by that full path in the next steps, and tell the user at the end to
add that directory to \`PATH\`.

Done when \`koi --version\` prints \`koi ${version}\`.

## 3. Ask what to install

Ask the user these two questions in one message, and wait for the reply:

1. **Yokai too?** Yokai runs the planned phases on its own and checks each one. Recommend yes.
   Without it, the user runs each phase from the agent with \`/junji next\`.
2. **Which coding agents get the skills?** Recommend every agent koi detects.

A reply such as "the defaults" means yes to Yokai, for every detected agent.

Done when you hold both answers.

## 4. Install the skills

Build the command from the answers:

| Answer | Command |
| --- | --- |
| Yokai, every detected agent | \`koi setup --yes\` |
| No Yokai | add \`--no-yokai --no-helper-skill\` |
| Named agents | add \`--agent <name>\` once per agent |

If it stops with \`no coding agent detected\`, its message lists the names koi knows: run it
again with \`--agent\` naming the agent you are. If you are none of them, stop and show the
user that message.

Done when the command exits 0 and lists at least one agent that received the skills. Keep the
folders it printed: each \`✓ koi … → <folder>\` line names where the entry skill was copied.

## 5. Check the install

\`\`\`bash
koi doctor
\`\`\`

Done when it exits 0 and its report shows koi ${version} and the Junji skill. If the report names
a fix, run that fix once and run \`koi doctor\` again; if it still fails, stop and show the user
the report.

## 6. Tell the user

Reply with:

- the koi version installed, whether Yokai was installed, and the agents that received the
  skills;
- that \`/koi\` becomes a command in an agent once it restarts or reloads its skills, and that
  this conversation can use it now: you read \`SKILL.md\` in the \`koi\` folder from step 4 and
  follow it;
- one question: start a project now? On a yes, follow ${startGuideUrl} from its step 2.
`;
}

// What an agent reads at /start.md: install, then hand the task to the koi
// entry skill, all in the conversation the prompt was pasted into. The
// routing (Junji first, Yokai by choice) lives in skills/koi/SKILL.md.
export function startGuide() {
  return `# Start a project with koi

You are a coding agent taking the user from nothing to a project that runs phase by phase, in
this conversation. The user decides; you ask in chat, run the commands, and report. Run the
steps in order. Ask one decision at a time, with the option you recommend marked.

For a question about koi this page does not answer, read ${origin}/llms.txt

## 1. Install

Run \`koi --version\` and \`koi doctor\`. If koi is missing, or doctor does not list the \`koi\`
and \`junji\` skills for the agent you are, follow ${installGuideUrl} through its step 6 and
return here.

Done when \`koi doctor\` exits 0 and lists both skills.

## 2. Open the repository

Work at the root of the Git repository the user wants to change. With no repository, ask where
the project lives, or whether to create one here with \`git init\`.

Done when \`git rev-parse --show-toplevel\` prints the project root and \`git status\` is clean,
or the user accepted the uncommitted changes you listed.

## 3. Ask what to build

Ask the user what they want to change and what result they expect to see.

Done when you hold the problem and the expected result in the user's words.

## 4. Follow the entry skill

Read \`SKILL.md\` in the \`koi\` skill folder; \`koi doctor\` prints that folder next to each
agent, for example \`~/.claude/skills/koi\`. Follow it with the user's task. It routes the work:
a plan with Junji, the first phase in this conversation as a sample, then the user's choice of
who runs the rest, with Yokai's setup when they choose Yokai.

Done when the entry skill's route reports its stop.

## 5. Report while a run is in the background

When the route launched a Yokai run: each time you check on it, run \`koi board status\` and
tell the user every phase that finished since your last message.

Done when the run exited and the user has every phase that finished, every stop with its
reason, and the next step as the board states it.
`;
}

const escape = (s: string) =>
  s.replace(/&/g, "&amp;").replace(/</g, "&lt;").replace(/"/g, "&quot;");
const icon = (d: string) =>
  `<svg aria-hidden="true" width="15" height="15" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.65" stroke-linecap="round" stroke-linejoin="round"><path d="${d}"/></svg>`;

// A prompt as a copy box for Markdown pages: the markup of ui/CopyBox.tsx.
// The button stays hidden until ui/copy-boxes.ts wires it.
export function promptHtml(text: string, lang: Language) {
  const w = words[lang];
  return (
    `<section class="copy-box" data-copy data-copied="${w.copied}" data-fail="${escape(w.copyFail)}">` +
    `<div class="code-bar"><span>${icon("m4 6 5 5-5 5m8 1h7")}${installPromptLabel[lang]}</span>` +
    `<button type="button" hidden>${icon("M8 8h12v13H8zM16 8V3H3v13h5")}<span aria-live="polite">${w.copy}</span></button></div>` +
    `<pre tabindex="0"><code>${escape(text)}</code></pre></section>`
  );
}

const tag = /^<(Install|Start)Prompt \/>$/gm;
// <InstallPrompt /> or <StartPrompt /> on its own line becomes that prompt: a
// copy box on the page, a text block in the Markdown feeds.
export const withInstallPrompt = (
  source: string,
  lang: Language,
  as: "html" | "text" = "html",
) =>
  source.replace(tag, (_, which: string) => {
    const text = (which === "Start" ? startPrompt : installPrompt)[lang];
    return as === "html" ? promptHtml(text, lang) : "```text\n" + text + "\n```";
  });
