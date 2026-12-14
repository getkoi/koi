// The one-prompt install: a short message the user pastes into their coding
// agent, and the guide at /install.md that the agent reads and follows.
// The landing page, the docs (<InstallPrompt />), the READMEs and llms.txt all
// carry the same prompt; scripts/content.ts writes the guide.
import { origin, repo, words, type Language } from "./site";

export const installGuideUrl = origin + "/install.md";

export const installPrompt: Record<Language, string> = {
  pt: `Instale o koi nesta máquina: leia ${installGuideUrl} e siga os passos.`,
  en: `Install koi on this machine: read ${installGuideUrl} and follow it.`,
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
shell on the user's machine. Run only the commands on this page, and ask the user nothing unless a
step says to stop.

koi is a command-line program that installs the Junji skill into coding agents. Source:
${repo}. The same steps for a human reader: ${origin}/en/docs/koi/install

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

## 3. Install the Junji skill

\`\`\`bash
koi setup --yes --no-yokai --no-helper-skill
\`\`\`

This installs the Junji skill for every coding agent koi detects on the machine, without
questions.

If it stops with \`no coding agent detected\`, run it again naming the agent you are, for example
\`koi setup --yes --no-yokai --no-helper-skill --agent claude\`. The known names are \`claude\`,
\`codex\`, \`cursor\`, \`opencode\` and \`gemini\`. If you are none of them, stop and show the user
that message.

Done when the command exits 0 and lists at least one agent that received the skill.

## 4. Check the install

\`\`\`bash
koi doctor
\`\`\`

Done when it exits 0 and its report shows koi ${version} and the Junji skill. \`yokai\` showing as
not installed is expected. If the report names a fix, run that fix once and run \`koi doctor\`
again; if it still fails, stop and show the user the report.

## 5. Tell the user

Reply with:

- the koi version installed and the agents that received the Junji skill;
- that an agent that was already open, this one included, must be restarted or have its skills
  reloaded before \`/junji\` works;
- the next step: open a project in the agent and send \`/junji begin\`. First run:
  ${origin}/en/guides/first-run
- that Yokai, the optional driver that runs phases unattended, was left out, and that
  \`koi setup --yes\` installs it with its helper skill.
`;
}

const escape = (s: string) =>
  s.replace(/&/g, "&amp;").replace(/</g, "&lt;").replace(/"/g, "&quot;");
const icon = (d: string) =>
  `<svg aria-hidden="true" width="15" height="15" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.65" stroke-linecap="round" stroke-linejoin="round"><path d="${d}"/></svg>`;

// The prompt as a copy box for Markdown pages: the markup of ui/CopyBox.tsx.
// The button stays hidden until ui/copy-boxes.ts wires it.
export function installPromptHtml(lang: Language) {
  const w = words[lang];
  return (
    `<section class="copy-box" data-copy data-copied="${w.copied}" data-fail="${escape(w.copyFail)}">` +
    `<div class="code-bar"><span>${icon("m4 6 5 5-5 5m8 1h7")}${installPromptLabel[lang]}</span>` +
    `<button type="button" hidden>${icon("M8 8h12v13H8zM16 8V3H3v13h5")}<span aria-live="polite">${w.copy}</span></button></div>` +
    `<pre tabindex="0"><code>${escape(installPrompt[lang])}</code></pre></section>`
  );
}

const tag = /^<InstallPrompt \/>$/gm;
// <InstallPrompt /> on its own line becomes the prompt: a copy box on the
// page, a text block in the Markdown feeds.
export const withInstallPrompt = (
  source: string,
  lang: Language,
  as: "html" | "text" = "html",
) =>
  source.replace(tag, () =>
    as === "html"
      ? installPromptHtml(lang)
      : "```text\n" + installPrompt[lang] + "\n```",
  );
