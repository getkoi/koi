// CLI tests for skills/junji/scripts/junji-tools.cjs (the JSON board).
'use strict';

const test = require('node:test');
const assert = require('node:assert/strict');
const fs = require('node:fs');
const os = require('node:os');
const path = require('node:path');
const { spawnSync } = require('node:child_process');

const script = path.resolve(__dirname, '../../skills/junji/scripts/junji-tools.cjs');

function cli(args, options = {}) {
  return spawnSync(process.execPath, [script, ...args], { encoding: 'utf8', ...options });
}

function board(boardPath, args) {
  return cli(['board', '--board', boardPath, ...args]);
}

function tempdir(t) {
  const dir = fs.mkdtempSync(path.join(os.tmpdir(), 'junji-board-'));
  t.after(() => fs.rmSync(dir, { recursive: true, force: true }));
  return dir;
}

test('moves preserve card content and finish the run', (t) => {
  const dir = tempdir(t);
  const boardPath = path.join(dir, 'BOARD.json');
  const tasks = [
    { id: 'P0', title: 'Start', status: 'todo', description: 'Scope' },
    { id: 'P1', title: 'Finish', status: 'todo', gated: true, yokai: { 'model-tier': 'high' } },
  ];
  const original = JSON.stringify({ nextAction: '/junji next', tasks });
  fs.writeFileSync(boardPath, original);
  const response = (args) => {
    const out = board(boardPath, args);
    assert.equal(out.status, 0, out.stderr);
    return JSON.parse(out.stdout);
  };
  assert.deepEqual(response(['status']).phase, tasks[0]);
  assert.equal(fs.readFileSync(boardPath, 'utf8'), original);
  for (const status of ['planning', 'building', 'sealing']) {
    assert.equal(response(['move']).phase.status, status);
  }
  assert.notEqual(board(boardPath, ['move']).status, 0);
  response(['move', '--outcome', 'Verified']);
  fs.mkdirSync(path.join(dir, 'phases'));
  fs.writeFileSync(path.join(dir, 'phases/phase-01-finish.md'), 'plan');
  assert.notEqual(board(boardPath, ['move']).status, 0);
  assert.equal(response(['move', '--allow-gated']).phase.status, 'building');
  response(['move', '--allow-gated']);
  const done = response(['move', '--allow-gated', '--outcome', 'Verified']);
  assert.deepEqual(done.phase.yokai, tasks[1].yokai);
  assert.equal(done.nextAction, '/junji consolidate');
  assert.equal(response(['status']).phase, null);
  assert.deepEqual(fs.readdirSync(dir).sort(), ['BOARD.json', 'phases']);
});

test('refuses missing, malformed, conflicting and paused boards without writing', (t) => {
  const dir = tempdir(t);
  const boardPath = path.join(dir, 'BOARD.json');
  const failure = (args) => {
    const out = board(boardPath, args);
    assert.equal(out.status, 1, out.stderr);
    return out.stderr;
  };
  assert.match(failure(['status']), /Opening/);
  fs.writeFileSync(boardPath, '{"nextAction": ');
  failure(['status']);
  const paused = JSON.stringify({ nextAction: '/junji refine', tasks: [{ id: 'P0', title: 'A', status: 'todo' }] });
  fs.writeFileSync(boardPath, paused);
  assert.match(failure(['move']), /\/junji refine/);
  const two = JSON.stringify({
    nextAction: '/junji next',
    tasks: [
      { id: 'P0', title: 'A', status: 'building' },
      { id: 'P1', title: 'B', status: 'sealing' },
    ],
  });
  fs.writeFileSync(boardPath, two);
  assert.match(failure(['move']), /Multiple phases/);
  fs.writeFileSync(path.join(dir, 'BACKLOG.md'), '# legacy\n');
  assert.match(failure(['status']), /BACKLOG\.md/);
  assert.equal(fs.readFileSync(boardPath, 'utf8'), two);
});

test('writes the board as pretty JSON with a trailing newline and keeps its mode', (t) => {
  const dir = tempdir(t);
  const boardPath = path.join(dir, 'BOARD.json');
  fs.writeFileSync(boardPath, '{"nextAction":"/junji next","tasks":[{"id":"P0","status":"todo","x":"é"}]}');
  fs.chmodSync(boardPath, 0o640);
  const out = board(boardPath, ['move']);
  assert.equal(out.status, 0, out.stderr);
  assert.equal(out.stdout, '{"nextAction":"/junji next","phase":{"id":"P0","status":"planning","x":"é"}}\n');
  assert.equal(
    fs.readFileSync(boardPath, 'utf8'),
    '{\n  "nextAction": "/junji next",\n  "tasks": [\n    {\n      "id": "P0",\n      "status": "planning",\n      "x": "é"\n    }\n  ]\n}\n',
  );
  if (process.platform !== 'win32') assert.equal(fs.statSync(boardPath).mode & 0o777, 0o640);
});

test('reports board errors like the former Rust binary', (t) => {
  const dir = tempdir(t);
  const boardPath = path.join(dir, 'BOARD.json');
  const missing = path.join(dir, 'missing.json');
  assert.equal(
    board(missing, ['status']).stderr,
    `Error: Opening ${missing}\n\nCaused by:\n    No such file or directory (os error 2)\n`,
  );
  const cases = [
    [{ nextAction: '/junji next', tasks: [{ id: 'P0', status: 'todo', gated: 1 }] }, ['move'], 'Expected gated to be a boolean'],
    [{ nextAction: '/junji next', tasks: [{ id: 'P0', status: 'todo', gated: true }] }, ['move'], 'Gated phase requires explicit authorization'],
    [{ nextAction: '/junji next', tasks: [{ id: 'Px', status: 'todo' }] }, ['move'], 'Expected a numeric phase ID, got Px'],
    [{ nextAction: '/junji next', tasks: [{ id: 'P0', status: 'weird' }] }, ['status'], 'Unknown status on P0'],
    [{ nextAction: '/junji next', tasks: [{ id: 'P0' }, { id: 'P0' }] }, ['status'], 'Unknown status on P0'],
    [{ nextAction: '/junji next', tasks: [{ id: 'P0', status: 'done' }, { id: 'P0', status: 'done' }] }, ['status'], 'Duplicate phase ID P0'],
    [{ nextAction: '/junji next', tasks: [{ status: 'todo' }] }, ['status'], 'Missing phase ID'],
    [{ nextAction: '/junji next', tasks: {} }, ['status'], 'Expected a tasks array'],
    [{ tasks: [] }, ['status'], 'Missing nextAction'],
    [{ nextAction: '/junji next', tasks: [] }, ['move'], 'No unfinished phase'],
    [{ nextAction: '/junji next', tasks: [{ id: 'P0', status: 'sealing' }] }, ['move'], 'Supply the verified outcome with --outcome'],
    [{ nextAction: '/junji next', tasks: [{ id: 'P0', status: 'sealing' }] }, ['move', '--outcome', ' '], 'Outcome cannot be empty'],
    [{ nextAction: '/junji next', tasks: [{ id: 'P0', status: 'building' }] }, ['move', '--outcome', 'x'], '--outcome applies only when marking a phase done'],
  ];
  for (const [content, args, message] of cases) {
    const text = JSON.stringify(content);
    fs.writeFileSync(boardPath, text);
    const out = board(boardPath, args);
    assert.equal(out.status, 1, `${text} ${args}`);
    assert.equal(out.stderr, `Error: ${message}\n`);
    assert.equal(fs.readFileSync(boardPath, 'utf8'), text);
  }
});

test('a pending phase with one saved plan enters building; two plans are refused', (t) => {
  const dir = tempdir(t);
  const boardPath = path.join(dir, 'BOARD.json');
  const text = JSON.stringify({ nextAction: '/junji next', tasks: [{ id: 'P3', status: 'todo' }] });
  fs.mkdirSync(path.join(dir, 'phases'));
  fs.writeFileSync(path.join(dir, 'phases/phase-3.md'), 'no title dash, ignored');
  fs.mkdirSync(path.join(dir, 'phases/phase-03-dir.md'));
  fs.writeFileSync(boardPath, text);
  assert.equal(JSON.parse(board(boardPath, ['status']).stdout).phase.status, 'todo');
  fs.writeFileSync(path.join(dir, 'phases/phase-03-a.md'), 'plan');
  fs.writeFileSync(path.join(dir, 'phases/phase-3-b.md'), 'plan');
  assert.equal(board(boardPath, ['move']).stderr, 'Error: Multiple saved plans match P3\n');
  fs.rmSync(path.join(dir, 'phases/phase-3-b.md'));
  assert.equal(JSON.parse(board(boardPath, ['move']).stdout).phase.status, 'building');
});

test('a stale lock from a dead process is taken over', (t) => {
  const dir = tempdir(t);
  const boardPath = path.join(dir, 'BOARD.json');
  fs.writeFileSync(boardPath, JSON.stringify({ nextAction: '/junji next', tasks: [{ id: 'P0', status: 'todo' }] }));
  const dead = spawnSync(process.execPath, ['-e', 'process.stdout.write(String(process.pid))'], { encoding: 'utf8' });
  fs.writeFileSync(`${boardPath}.move.lock`, dead.stdout);
  const out = board(boardPath, ['move']);
  assert.equal(out.status, 0, out.stderr);
  assert.equal(fs.existsSync(`${boardPath}.move.lock`), false);
});

test('usage errors match clap and exit 2', () => {
  const usage = (args, message, line) => {
    const out = cli(args);
    assert.equal(out.status, 2);
    const usageLine = line ? `\nUsage: ${line}\n` : '';
    assert.equal(out.stderr, `error: ${message}\n${usageLine}\nFor more information, try '--help'.\n`);
  };
  usage(['foo'], "unrecognized subcommand 'foo'", 'junji-tools <COMMAND>');
  usage(['board', 'move', '--bogus'], "unexpected argument '--bogus' found", 'junji-tools board move [OPTIONS]');
  usage(['board', 'move', '--outcome'], "a value is required for '--outcome <OUTCOME>' but none was supplied");
  usage(['board', 'move', '--outcome', '-x'], "unexpected argument '-x' found", 'junji-tools board move [OPTIONS]');
  usage(
    ['board', 'move', '--outcome', 'a', '--outcome', 'b'],
    "the argument '--outcome <OUTCOME>' cannot be used multiple times",
    'junji-tools board move [OPTIONS]',
  );
  usage(['board', 'status', '--board', 'x'], "unexpected argument '--board' found", 'junji-tools board status');
  usage(['board', '--board'], "a value is required for '--board <BOARD>' but none was supplied");
  const bare = cli(['board']);
  assert.equal(bare.status, 2);
  assert.match(bare.stderr, /^Inspect a JSON board/);
  const helpText = cli(['board', 'move', '--help']);
  assert.equal(helpText.status, 0);
  assert.match(helpText.stdout, /--allow-gated/);
  assert.match(cli(['--version']).stdout, /^junji-tools \d+\.\d+\.\d+(-[0-9A-Za-z.]+)?\n$/);
});

test('defaults to .koi/run/BOARD.json in the working directory', (t) => {
  const dir = tempdir(t);
  fs.mkdirSync(path.join(dir, '.koi/run'), { recursive: true });
  fs.writeFileSync(path.join(dir, '.koi/run/BOARD.json'), JSON.stringify({ nextAction: '/junji plan', tasks: [] }));
  const out = cli(['board', 'status'], { cwd: dir });
  assert.equal(out.status, 0, out.stderr);
  assert.deepEqual(JSON.parse(out.stdout), { nextAction: '/junji plan', completed: 0, total: 0, phases: [], phase: null });
});
