// Check the packaged junji skill: templates, and the verbs that quote them.
// Run from anywhere: `node --test tests/junji/`.
'use strict';

const test = require('node:test');
const assert = require('node:assert/strict');
const fs = require('node:fs');
const path = require('node:path');

const skill = path.resolve(__dirname, '../../skills/junji');

function read(relative) {
  return fs.readFileSync(path.join(skill, relative), 'utf8').replace(/\r\n/g, '\n').replace(/\r/g, '\n');
}

// Rust's `str::lines`: no trailing empty line after a final newline.
function lines(text) {
  const all = text.split('\n');
  if (all.at(-1) === '') all.pop();
  return all;
}

function stripTag(line, tags) {
  const tag = tags.find((candidate) => line.startsWith(candidate));
  return tag === undefined ? null : line.slice(tag.length).trimStart();
}

// Mirrors yokai's legacy BACKLOG.md phase-heading parser. Yokai accepts a Unicode decimal or
// digit after `P`; `\p{No}` is a superset of the digit class, so this check is never looser.
function isPhaseHeading(line) {
  const trimmed = line.trimStart();
  if (!trimmed.startsWith('###')) return false;
  let rest = trimmed.slice(3).trimStart();
  for (const tags of [['[gated]'], ['[plain]', '[swarm]'], ['[low]', '[medium]', '[high]', '[ultra]']]) {
    rest = stripTag(rest, tags) ?? rest;
  }
  const after = stripTag(rest, ['[todo]', '[planning]', '[building]', '[sealing]', '[done]']);
  if (after === null || !after.startsWith('P')) return false;
  const first = [...after.slice(1)][0];
  return first !== undefined && /^[\p{Nd}\p{No}]$/u.test(first);
}

function markdownFiles(directory, found = []) {
  for (const entry of fs.readdirSync(directory, { withFileTypes: true })) {
    const full = path.join(directory, entry.name);
    if (entry.isDirectory()) markdownFiles(full, found);
    else if (entry.name.endsWith('.md') && fs.statSync(full).isFile()) found.push(full);
  }
  return found;
}

function compareComponents(a, b) {
  const left = a.split(path.sep);
  const right = b.split(path.sep);
  for (let i = 0; i < Math.min(left.length, right.length); i += 1) {
    if (left[i] !== right[i]) return left[i] < right[i] ? -1 : 1;
  }
  return left.length - right.length;
}

const FENCE = '```context-file';

// Returns { 'verbs/begin.md': [span, ...], ... } for every markdown file in the skill.
function contextQuotes(template) {
  const files = markdownFiles(skill).map((file) => path.relative(skill, file)).sort(compareComponents);
  const quotes = new Map();
  let count = 0;
  let hasIndented = false;
  for (const relative of files) {
    const origin = path.join(skill, relative);
    const all = lines(read(relative));
    const spans = [];
    for (let i = 0; i < all.length; i += 1) {
      const line = all[i];
      if (line.trimStart() !== FENCE) continue;
      const indentation = [...line].length - FENCE.length;
      const prefix = ' '.repeat(indentation);
      const raw = [];
      const body = [];
      for (;;) {
        i += 1;
        assert.ok(i < all.length, `${origin}: unclosed context-file fence`);
        const inner = all[i];
        if (inner.trimStart() === '```') break;
        raw.push(inner);
        if (inner === '') {
          body.push('');
        } else {
          assert.ok(
            inner.startsWith(prefix),
            `${origin}: context-file line is indented less than its fence: ${JSON.stringify(inner)}`,
          );
          body.push(inner.slice(prefix.length));
        }
      }
      const span = body.join('\n');
      assert.ok(span.trim() !== '', `${origin} has an empty context-file block`);
      assert.ok(template.includes(span), `${origin} quotes a CONTEXT span that begin does not copy:\n${span}`);
      if (indentation > 0) {
        hasIndented = true;
        const rawBody = raw.join('\n');
        assert.ok(
          !template.includes(rawBody),
          `${origin} list indent is not an oldString; the raw fence body must miss:\n${rawBody}`,
        );
      }
      count += 1;
      spans.push(span);
    }
    quotes.set(relative.split(path.sep).join('/'), spans);
  }
  assert.ok(hasIndented, 'expected a list-indented context-file fence');
  assert.ok(count >= 11, `expected the verb placeholders that begin copies, found ${count}`);
  return quotes;
}

test('skill manifest exists', () => {
  assert.ok(fs.statSync(path.join(skill, 'SKILL.md')).isFile(), `missing ${path.join(skill, 'SKILL.md')}`);
});

test('a new board starts at /junji plan with empty tasks', () => {
  assert.deepEqual(
    JSON.parse(read('templates/BOARD.template.json')),
    { nextAction: '/junji plan', tasks: [] },
    'New board must start at /junji plan with empty tasks',
  );
});

test('the notes template preserves the legacy carry-forward text', () => {
  const legacy = read('templates/BACKLOG.template.md');
  const notes = read('templates/NOTES.template.md');
  const head = legacy.indexOf('## Carry-forward decisions');
  assert.ok(head >= 0, 'Missing carry-forward section in backlog template');
  const tail = legacy.slice(head + '## Carry-forward decisions'.length);
  const end = tail.indexOf('\n## Tasks');
  assert.ok(end >= 0, 'Missing carry-forward section in backlog template');
  assert.equal(
    notes.trimEnd(),
    `## Carry-forward decisions${tail.slice(0, end).trimEnd()}`,
    'Notes template must preserve the legacy carry-forward text',
  );
});

test('the backlog template has no headings yokai would parse as phases', () => {
  for (const [sample, expected] of [
    ['### [todo] P0 - Port the CLI entrypoint', true],
    ['### [gated] [swarm] [high] [todo] P2 - Rewrite adapters', true],
    ['### [swarm] [todo] P1 - migrate handlers', true],
    ['### [weird] [todo] P0 - nope', false],
    ['## Verification bar', false],
    ['### Notes', false],
  ]) {
    assert.equal(isPhaseHeading(sample), expected, `phase parser mismatch for ${JSON.stringify(sample)}`);
  }
  const hits = lines(read('templates/BACKLOG.template.md')).filter(isPhaseHeading);
  assert.deepEqual(
    hits,
    [],
    `BACKLOG.template.md must not contain ### headings yokai would parse as phases:\n${hits.join('\n')}`,
  );
});

test('verbs quote the CONTEXT template spans that begin copies', () => {
  const template = read('templates/CONTEXT.template.md');
  const quotes = contextQuotes(template);
  for (const [start, end, verbs] of [
    ['- **Port / change from:**', '\n\n## Deliverable spec model', ['begin', 'plan']],
    ['**<Canonical term>**:\n<Definition.>', '\n\n## Locked decisions', ['begin', 'grill']],
    ['- **Format:**', '\n\n## Standing overrides', ['begin', 'plan']],
    ["<Point to the repo's style guide", '\n', ['plan']],
    ['- **<Area, e.g. Architecture>:**', '\n\n## Design contract', ['grill']],
    ['- `<path>` (`<name>`) — <when as the docs state', '\n', ['grill']],
    ['- **design:**', '\n\n## Toolchain', ['grill']],
    ['- **Language gates:**', "\n\nWire the project's", ['grill']],
    ['- **Branch:**', '\n\n## Code style', ['grill']],
  ]) {
    const at = template.indexOf(start);
    assert.ok(at >= 0, `missing ${JSON.stringify(start)}`);
    const stop = template.indexOf(end, at);
    assert.ok(stop >= 0, `missing end after ${JSON.stringify(start)}`);
    const span = template.slice(at, stop);
    for (const verb of verbs) {
      const spans = quotes.get(`verbs/${verb}.md`);
      assert.ok(spans, `missing verbs/${verb}.md`);
      assert.ok(
        spans.some((quoted) => quoted === span.trimEnd()),
        `${verb} does not quote this template span:\n${span}`,
      );
    }
  }
});

test('the CONTEXT template keeps its sections and grill keeps its illustration', () => {
  const template = read('templates/CONTEXT.template.md');
  const grill = read('verbs/grill.md');
  assert.ok(
    !template.includes('**Term**:') && !grill.includes('**Term**:'),
    'grill names a term marker missing from the template contract',
  );
  for (const heading of [
    '## What this is',
    '## Language',
    '## Locked decisions',
    '## Design contract',
    '## Skills',
    '## Toolchain',
    '## Verification bar',
    '## File map',
    '## Deliverable spec model',
    '## Standing overrides',
    '## Code style & commits',
  ]) {
    assert.ok(template.includes(heading), `CONTEXT.template.md is missing ${heading}`);
  }
  const illustration = '**Turn**:\nOne prompt→stop exchange with an agent';
  assert.ok(grill.includes('It is not text already in `.koi/run/CONTEXT.md`'), 'grill illustration note is missing');
  assert.ok(grill.includes(illustration), 'grill illustration is missing');
  assert.ok(
    !template.includes(illustration),
    "the grill illustration must not be copied into a project's CONTEXT.md",
  );
});

test('the skill asks for koi with a version-pinned installer when it is missing', () => {
  const skill = read('SKILL.md');
  const skillVersion = /version: "([^"]+)"/.exec(skill)[1];
  assert.ok(skill.includes('## Requires koi'), 'SKILL.md must state the koi requirement');
  assert.ok(
    skill.includes(
      `https://github.com/getkoi/koi/releases/download/v${skillVersion}/koi-installer.sh | sh`,
    ),
    'the koi install command must pin the skill version',
  );
  assert.ok(skill.includes('explicitly declines'), 'hand edits need an explicit decline');
  assert.ok(!fs.existsSync(path.join(skill, 'scripts/junji-tools.cjs')), 'the Node board script is gone');
});
