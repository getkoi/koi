// Check the packaged junji skill: templates, and the rules its verbs rely on.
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

test('the CONTEXT edit rule lives in one place and verbs point at it', () => {
  const rule = 'Read `.koi/run/CONTEXT.md` immediately before the edit.';
  const pointer = '`references/docs.md` › Editing';
  assert.ok(read('references/docs.md').includes(rule), 'docs.md must state the CONTEXT edit rule');
  for (const verb of ['begin', 'plan', 'grill', 'design', 'iterate']) {
    const text = read(`verbs/${verb}.md`).replace(/\s+/g, ' ');
    assert.ok(text.includes(pointer), `${verb} must point at the CONTEXT edit rule`);
  }
  for (const file of markdownFiles(skill)) {
    const text = fs.readFileSync(file, 'utf8');
    assert.ok(!text.includes('```context-file'), `${file} quotes a template span; point at the rule instead`);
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
