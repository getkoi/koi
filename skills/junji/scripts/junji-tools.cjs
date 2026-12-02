#!/usr/bin/env node
// Inspect a JSON board or move its selected phase one step.
//
//   node <junji-skill>/scripts/junji-tools.cjs board [--board <BOARD>] status
//   node <junji-skill>/scripts/junji-tools.cjs board [--board <BOARD>] move [--outcome <OUTCOME>] [--allow-gated]
//
// Zero dependencies; Node 18 or newer. Prints one compact JSON object on success (exit 0),
// "Error: ..." on a board error (exit 1), and a usage error on bad arguments (exit 2).
'use strict';

const fs = require('node:fs');
const path = require('node:path');

const VERSION = '1.0.0-alpha.1'; // x-release-please-version
const BIN = 'junji-tools';
const DEFAULT_BOARD = '.koi/run/BOARD.json';

// A clap-style usage error. `text` replaces the message when clap would print help instead.
class UsageError extends Error {
  constructor(message, usage, text) {
    super(message || '');
    this.usage = usage;
    this.text = text;
  }
}

class BoardError extends Error {
  constructor(message, cause) {
    super(message);
    this.chain = cause ? [osMessage(cause)] : [];
  }
}

const OS_ERRORS = {
  ENOENT: ['No such file or directory', 2],
  EACCES: ['Permission denied', 13],
  EPERM: ['Operation not permitted', 1],
  ENOTDIR: ['Not a directory', 20],
  EISDIR: ['Is a directory', 21],
  ELOOP: ['Too many levels of symbolic links', 40],
};

function osMessage(error) {
  const known = error && OS_ERRORS[error.code];
  return known ? `${known[0]} (os error ${known[1]})` : String((error && error.message) || error);
}

function ensure(condition, message) {
  if (!condition) throw new BoardError(message);
}

const HELP = {
  root: `Junji tools: JSON board

Usage: ${BIN} <COMMAND>

Commands:
  board  Inspect a JSON board or move its selected phase one step
  help   Print this message or the help of the given subcommand(s)

Options:
  -h, --help     Print help
  -V, --version  Print version
`,
  board: `Inspect a JSON board or move its selected phase one step

Usage: ${BIN} board [OPTIONS] <COMMAND>

Commands:
  status  Show progress, the ordered phase list, the next action, and the full selected phase
  move    Select the current phase and record one workflow step per call
  help    Print this message or the help of the given subcommand(s)

Options:
      --board <BOARD>  [default: ${DEFAULT_BOARD}]
  -h, --help           Print help
`,
  status: `Show progress, the ordered phase list, the next action, and the full selected phase

Usage: ${BIN} board status

Options:
  -h, --help  Print help
`,
  move: `Select the current phase and record one workflow step per call

Usage: ${BIN} board move [OPTIONS]

Options:
      --outcome <OUTCOME>  Verified outcome to record when sealing a phase
      --allow-gated        Use only when the run already has human authorization
  -h, --help               Print help
`,
};

const USAGE = {
  root: `${BIN} <COMMAND>`,
  board: `${BIN} board [OPTIONS] <COMMAND>`,
  status: `${BIN} board status`,
  move: `${BIN} board move [OPTIONS]`,
};

// Read one option value the way clap does: `--name=value`, or the next argument unless it looks like a flag.
function optionValue(args, index, arg, name, placeholder, usage) {
  const label = `'${name} <${placeholder}>'`;
  if (arg.startsWith(`${name}=`)) return [arg.slice(name.length + 1), index];
  const next = args[index + 1];
  if (next === undefined) {
    throw new UsageError(`a value is required for ${label} but none was supplied`);
  }
  if (next.startsWith('-') && next !== '-') {
    if (next.startsWith('--')) {
      throw new UsageError(`a value is required for ${label} but none was supplied`);
    }
    throw new UsageError(`unexpected argument '${next}' found`, usage);
  }
  return [next, index + 1];
}

function isFlag(arg, name) {
  return arg === name || arg.startsWith(`${name}=`);
}

function help(topic) {
  return { help: HELP[topic] };
}

// Returns {help}, {version} or {board, command, outcome, allowGated}.
function parseArgs(args) {
  if (args.length === 0) throw new UsageError(null, null, HELP.root);
  const [first, ...rest] = args;
  if (first === '-h' || first === '--help') return help('root');
  if (first === '-V' || first === '--version') return { version: `${BIN} ${VERSION}` };
  if (first === 'help') {
    if (rest.length === 0) return help('root');
    if (rest[0] === 'board') {
      if (rest[1] === undefined) return help('board');
      if (rest[1] === 'status' || rest[1] === 'move') return help(rest[1]);
      throw new UsageError(`unrecognized subcommand '${rest[1]}'`, USAGE.board);
    }
    throw new UsageError(`unrecognized subcommand '${rest[0]}'`, USAGE.root);
  }
  if (first.startsWith('-')) throw new UsageError(`unexpected argument '${first}' found`, USAGE.root);
  if (first !== 'board') throw new UsageError(`unrecognized subcommand '${first}'`, USAGE.root);

  let board = DEFAULT_BOARD;
  let boardSeen = false;
  let index = 0;
  for (; index < rest.length; index += 1) {
    const arg = rest[index];
    if (arg === '-h' || arg === '--help') return help('board');
    if (isFlag(arg, '--board')) {
      if (boardSeen) {
        throw new UsageError("the argument '--board <BOARD>' cannot be used multiple times", USAGE.board);
      }
      boardSeen = true;
      [board, index] = optionValue(rest, index, arg, '--board', 'BOARD', USAGE.board);
      continue;
    }
    break;
  }
  const command = rest[index];
  if (command === undefined) throw new UsageError(null, null, HELP.board);
  const tail = rest.slice(index + 1);
  if (command === 'help') {
    if (tail[0] === undefined) return help('board');
    if (tail[0] === 'status' || tail[0] === 'move') return help(tail[0]);
    throw new UsageError(`unrecognized subcommand '${tail[0]}'`, USAGE.board);
  }
  if (command.startsWith('-')) throw new UsageError(`unexpected argument '${command}' found`, USAGE.board);
  if (command !== 'status' && command !== 'move') {
    throw new UsageError(`unrecognized subcommand '${command}'`, USAGE.board);
  }

  let outcome;
  let allowGated = false;
  for (let i = 0; i < tail.length; i += 1) {
    const arg = tail[i];
    if (arg === '-h' || arg === '--help') return help(command);
    if (command === 'move' && isFlag(arg, '--outcome')) {
      if (outcome !== undefined) {
        throw new UsageError("the argument '--outcome <OUTCOME>' cannot be used multiple times", USAGE.move);
      }
      [outcome, i] = optionValue(tail, i, arg, '--outcome', 'OUTCOME', USAGE.move);
      continue;
    }
    if (command === 'move' && arg === '--allow-gated') {
      if (allowGated) {
        throw new UsageError("the argument '--allow-gated' cannot be used multiple times", USAGE.move);
      }
      allowGated = true;
      continue;
    }
    throw new UsageError(`unexpected argument '${arg}' found`, USAGE[command]);
  }
  return { board, command, outcome, allowGated };
}

// Rust's `u32::from_str`: an optional `+`, then ASCII digits, at most 4294967295.
function parseU32(text) {
  if (!/^\+?[0-9]+$/.test(text)) return null;
  const value = BigInt(text);
  return value <= 4294967295n ? Number(value) : null;
}

function selectedPhase(tasks) {
  const ids = new Set();
  let active = null;
  let pending = null;
  tasks.forEach((task, index) => {
    const id = isObject(task) ? task.id : undefined;
    if (typeof id !== 'string') throw new BoardError('Missing phase ID');
    ensure(!ids.has(id), `Duplicate phase ID ${id}`);
    ids.add(id);
    switch (task.status) {
      case 'todo':
        if (pending === null) pending = index;
        break;
      case 'planning':
      case 'building':
      case 'sealing':
        ensure(active === null, 'Multiple phases are in progress');
        active = index;
        break;
      case 'done':
        break;
      default:
        throw new BoardError(`Unknown status on ${id}`);
    }
  });
  return active !== null ? active : pending;
}

function isObject(value) {
  return value !== null && typeof value === 'object' && !Array.isArray(value);
}

function sleep(milliseconds) {
  Atomics.wait(new Int32Array(new SharedArrayBuffer(4)), 0, 0, milliseconds);
}

function processAlive(pid) {
  try {
    process.kill(pid, 0);
    return true;
  } catch (error) {
    return error.code === 'EPERM';
  }
}

// Node has no portable advisory lock, so moves serialize on an exclusive lock file next to the
// board. A lock whose owner process is gone is stale and is taken over.
function lockBoard(boardPath) {
  const lock = `${boardPath}.move.lock`;
  const deadline = Date.now() + 30000;
  for (;;) {
    try {
      const fd = fs.openSync(lock, 'wx');
      fs.writeSync(fd, String(process.pid));
      fs.closeSync(fd);
      return () => fs.rmSync(lock, { force: true });
    } catch (error) {
      if (error.code !== 'EEXIST') throw new BoardError(osMessage(error));
    }
    let owner = NaN;
    try {
      owner = Number.parseInt(fs.readFileSync(lock, 'utf8'), 10);
    } catch (error) {
      if (error.code === 'ENOENT') continue;
    }
    if (Number.isInteger(owner) && owner > 0 && !processAlive(owner)) {
      fs.rmSync(lock, { force: true });
      continue;
    }
    ensure(Date.now() < deadline, `Another board move holds ${lock}; remove it if no move is running`);
    sleep(50);
  }
}

function saveBoard(boardPath, board) {
  const directory = path.dirname(boardPath);
  const temporary = path.join(directory, `.${path.basename(boardPath)}.${process.pid}.tmp`);
  try {
    const fd = fs.openSync(temporary, 'wx', fs.statSync(boardPath).mode & 0o7777);
    try {
      fs.writeSync(fd, `${JSON.stringify(board, null, 2)}\n`);
      fs.fsyncSync(fd);
    } finally {
      fs.closeSync(fd);
    }
    fs.renameSync(temporary, boardPath);
  } catch (error) {
    fs.rmSync(temporary, { force: true });
    throw error instanceof BoardError ? error : new BoardError(osMessage(error));
  }
}

function hasSavedPlan(boardPath, phase) {
  const number = phase.startsWith('P') ? parseU32(phase.slice(1)) : null;
  ensure(number !== null, `Expected a numeric phase ID, got ${phase}`);
  const directory = path.join(path.dirname(boardPath), 'phases');
  let entries;
  try {
    entries = fs.readdirSync(directory);
  } catch (error) {
    if (error.code === 'ENOENT') return false;
    throw new BoardError(`Reading ${directory}`, error);
  }
  let found = false;
  for (const name of entries) {
    if (!name.endsWith('.md') || !name.startsWith('phase-')) continue;
    const stem = name.slice('phase-'.length, -'.md'.length);
    const dash = stem.indexOf('-');
    if (dash < 0 || parseU32(stem.slice(0, dash)) !== number) continue;
    let isFile = false;
    try {
      isFile = fs.statSync(path.join(directory, name)).isFile();
    } catch (error) {
      throw new BoardError(osMessage(error));
    }
    if (isFile) {
      ensure(!found, `Multiple saved plans match ${phase}`);
      found = true;
    }
  }
  return found;
}

function run({ board: boardArg, command, outcome, allowGated }) {
  let boardPath;
  try {
    boardPath = fs.realpathSync(boardArg);
  } catch (error) {
    throw new BoardError(`Opening ${boardArg}`, error);
  }
  const unlock = command === 'move' ? lockBoard(boardPath) : () => {};
  try {
    ensure(
      !fs.existsSync(path.join(path.dirname(boardPath), 'BACKLOG.md')),
      'Both BOARD.json and BACKLOG.md exist; choose the active progress file',
    );
    let board;
    try {
      board = JSON.parse(fs.readFileSync(boardPath, 'utf8'));
    } catch (error) {
      throw new BoardError(error instanceof SyntaxError ? error.message : osMessage(error));
    }
    const tasks = isObject(board) ? board.tasks : undefined;
    if (!Array.isArray(tasks)) throw new BoardError('Expected a tasks array');
    const action = board.nextAction;
    if (typeof action !== 'string') throw new BoardError('Missing nextAction');
    const selected = selectedPhase(tasks);

    if (command === 'status') {
      const phases = tasks.map((task) => ({
        id: task.id ?? null,
        title: task.title ?? null,
        status: task.status ?? null,
      }));
      return {
        nextAction: action,
        completed: tasks.filter((task) => task.status === 'done').length,
        total: phases.length,
        phases,
        phase: selected === null ? null : tasks[selected],
      };
    }

    ensure(action === '/junji next', `Board next action is ${action}`);
    ensure(selected !== null, 'No unfinished phase');
    const task = tasks[selected];
    if (Object.prototype.hasOwnProperty.call(task, 'gated')) {
      ensure(typeof task.gated === 'boolean', 'Expected gated to be a boolean');
      ensure(!task.gated || allowGated, 'Gated phase requires explicit authorization');
    }
    let nextStatus;
    switch (task.status) {
      case 'todo':
        nextStatus = hasSavedPlan(boardPath, task.id) ? 'building' : 'planning';
        break;
      case 'planning':
        nextStatus = 'building';
        break;
      case 'building':
        nextStatus = 'sealing';
        break;
      case 'sealing':
        nextStatus = 'done';
        break;
      default:
        throw new BoardError(`No transition from ${JSON.stringify(task.status ?? null)}`);
    }
    if (nextStatus === 'done') {
      ensure(outcome !== undefined, 'Supply the verified outcome with --outcome');
      ensure(outcome.trim() !== '', 'Outcome cannot be empty');
      task.description = outcome;
    } else {
      ensure(outcome === undefined, '--outcome applies only when marking a phase done');
    }
    task.status = nextStatus;
    if (tasks.every((card) => card.status === 'done')) board.nextAction = '/junji consolidate';
    saveBoard(boardPath, board);
    return { nextAction: board.nextAction, phase: task };
  } finally {
    unlock();
  }
}

function main(args) {
  let parsed;
  try {
    parsed = parseArgs(args);
  } catch (error) {
    if (!(error instanceof UsageError)) throw error;
    if (error.text) {
      process.stderr.write(error.text);
    } else {
      const usage = error.usage ? `\nUsage: ${error.usage}\n` : '';
      process.stderr.write(`error: ${error.message}\n${usage}\nFor more information, try '--help'.\n`);
    }
    return 2;
  }
  if (parsed.help) {
    process.stdout.write(parsed.help);
    return 0;
  }
  if (parsed.version) {
    process.stdout.write(`${parsed.version}\n`);
    return 0;
  }
  try {
    process.stdout.write(`${JSON.stringify(run(parsed))}\n`);
    return 0;
  } catch (error) {
    if (!(error instanceof BoardError)) throw error;
    const causes = error.chain.length ? `\n\nCaused by:\n${error.chain.map((c) => `    ${c}`).join('\n')}` : '';
    process.stderr.write(`Error: ${error.message}${causes}\n`);
    return 1;
  }
}

if (require.main === module) {
  process.exitCode = main(process.argv.slice(2));
}

module.exports = { main, parseArgs, run };
