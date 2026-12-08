// The playground module, checked without a browser.
//
// The page is only as good as the module behind it, and a browser is a slow way
// to find out that a builtin stopped working. This runs the module in Node
// against a list of programs whose answers are known, and fails on the first
// answer that is not what the language says it should be.
//
//   node website/playground/check.mjs website/app/public/playground/midad.wasm
//
// The numbers the page states about itself are checked here too: a page that
// says the module is 1.1 MB when it is 4 MB is a page that lies.

import { execFileSync } from 'node:child_process';
import fs from 'node:fs';
import path from 'node:path';
import { fileURLToPath } from 'node:url';

const here = path.dirname(fileURLToPath(import.meta.url));
const repo = path.resolve(here, '../..');
const wasmPath = path.resolve(process.argv[2] || path.join(repo, 'website/app/public/playground/midad.wasm'));
const pagePath = path.join(repo, 'website/content/playground.md');

const bytes = fs.readFileSync(wasmPath);
const module_ = await WebAssembly.compile(bytes);
let instance;
const imports = {
  env: {
    midad_mono_ms: () => performance.now(),
    midad_wall_ms: () => Date.now(),
    midad_random: (ptr, len) => {
      const view = new Uint8Array(instance.exports.memory.buffer, ptr, len);
      for (let at = 0; at < len; at += 65536) {
        globalThis.crypto.getRandomValues(view.subarray(at, Math.min(at + 65536, len)));
      }
    },
  },
};
instance = await WebAssembly.instantiate(module_, imports);

const encoder = new TextEncoder();
const decoder = new TextDecoder();

function run(source, fuel = 20_000_000, budgetMs = 5000) {
  const data = encoder.encode(source);
  const ptr = instance.exports.midad_alloc(data.length);
  new Uint8Array(instance.exports.memory.buffer, ptr, data.length).set(data);
  instance.exports.midad_run(ptr, data.length, fuel, budgetMs);
  const at = instance.exports.midad_answer_ptr();
  const len = instance.exports.midad_answer_len();
  return JSON.parse(decoder.decode(new Uint8Array(instance.exports.memory.buffer, at, len)));
}

const version = decoder.decode(
  new Uint8Array(
    instance.exports.memory.buffer,
    instance.exports.midad_version_ptr(),
    instance.exports.midad_version_len(),
  ),
);

const failures = [];
let checked = 0;

function check(name, source, expect) {
  checked += 1;
  const answer = run(source);
  const problems = [];
  if (expect.ok !== undefined && answer.ok !== expect.ok) {
    problems.push(`ok is ${answer.ok}, expected ${expect.ok}`);
  }
  if (expect.output !== undefined && answer.output !== expect.output) {
    problems.push(`output is ${JSON.stringify(answer.output)}, expected ${JSON.stringify(expect.output)}`);
  }
  if (expect.error !== undefined && !answer.error.includes(expect.error)) {
    problems.push(`error is ${JSON.stringify(answer.error)}, expected it to contain ${JSON.stringify(expect.error)}`);
  }
  if (expect.code !== undefined && !answer.diagnostics.some((d) => d.code === expect.code)) {
    problems.push(`no diagnostic ${expect.code}, got ${JSON.stringify(answer.diagnostics.map((d) => d.code))}`);
  }
  if (expect.line !== undefined) {
    const placed = answer.diagnostics.map((d) => d.line);
    if (!placed.includes(expect.line)) {
      problems.push(`diagnostics are on lines ${JSON.stringify(placed)}, expected ${expect.line}`);
    }
  }
  if (problems.length) {
    failures.push(`${name}: ${problems.join('; ')}`);
  }
}

// A program with a header, and one without: the sandbox supplies the header a
// snippet would need, and the line numbers it reports have to be the caller's.
check(
  'a program with a header runs',
  '---\nmidad: "0.1"\nmodule: hello\n---\n\n```exec\nprint("hello from midad");\n```\n',
  { ok: true, output: 'hello from midad\n' },
);

check('a snippet without a header runs', '```exec\nprint(str(6 * 7));\n```', {
  ok: true,
  output: '42\n',
});

// The tutorial's own two programs, which are also what the playground opens
// with: if the page's first program stops running, this fails first.
check(
  'the functions example from the tutorial',
  '---\nmidad: "0.1"\nmodule: functions\n---\n\n```fn\nfunction square(n: number): number {\n  return n * n;\n}\n\nfunction shout(text: string): string {\n  return upper(text) + "!";\n}\n```\n\n```exec\nprint(str(square(7)));\nprint(shout("midad"));\n```\n',
  { ok: true, output: '49\nMIDAD!\n' },
);

check(
  'the lists example from the tutorial',
  '---\nmidad: "0.1"\nmodule: mutate\n---\n\n```exec\nlet xs = ["b", "a"];\nsort(xs);\nprint(str(xs));\n\nlet gone = remove_at(xs, 0);\nprint(gone);\nprint(str(xs));\n\nlet m = {"pages": 412};\nm = put(m, "read", true);\nprint(str(keys(m)));\n```\n',
  { ok: true, output: '["a","b"]\na\n["b"]\n["pages","read"]\n' },
);

// A check error is placed at the line the visitor wrote, not at the line of the
// header this module adds behind their back.
check('a check error is placed on the caller\'s line', '```exec\nprint(str(1 +));\n```', {
  ok: false,
  code: 'E0100',
  line: 2,
});

// The host the browser does not have, refused by name.
check(
  'a file read without a grant is refused',
  '```exec\nprint(unwrap_or(read_file("/etc/hostname"), "none"));\n```',
  { ok: false, code: 'E0300' },
);

check(
  'a program that grants itself a file still cannot read one',
  '---\nmidad: "0.1"\nmodule: p\npermissions:\n  fs_read: ["*"]\n---\n```exec\nprint(unwrap_or(read_file("/etc/hostname"), "none"));\n```',
  { ok: false, error: 'denied' },
);

check(
  'the network is refused by name',
  '---\nmidad: "0.1"\nmodule: p\npermissions:\n  net: ["*"]\n---\n```exec\nprint(unwrap_or(http_get("https://example.com"), "none"));\n```',
  { ok: false, error: 'no network access' },
);

check(
  'the database is refused for the grant it lacks',
  '---\nmidad: "0.1"\nmodule: p\npermissions:\n  db: ["*"]\n---\n```exec\nlet db = db.open("x.db");\n```',
  { ok: false, error: 'missing `db` permission' },
);

// A native library cannot be loaded either, and the grant is checked first.
check(
  'a native library is refused for the grant it lacks',
  '---\nmidad: "0.1"\nmodule: p\npermissions:\n  ffi: ["libm.so.6"]\n---\n```native:hypot\nlib: libm.so.6\nsymbol: hypot\nsig: (float, float) -> float\n```\n```exec\nprint(str(hypot(3.0, 4.0)));\n```',
  { ok: false, error: 'is not permitted' },
);

// A server needs a socket, so a program with a route is refused at check time.
check(
  'a route is refused for the grant it lacks',
  '---\nmidad: "0.1"\nmodule: p\n---\n```exec\nprint("exec ran");\n```\n```route:GET /health\nreturn respond(200, {"status": "ok"});\n```',
  { ok: false, code: 'E0303' },
);

// One file, and it says so: running with an import silently missing would be a
// wrong answer that looks like a right one.
check(
  'a program that imports another file stops instead of dropping it',
  '---\nmidad: "0.1"\nmodule: p\nimports:\n  - lib/other.md\n---\n```exec\nprint("x");\n```',
  { ok: false, error: '`imports:` are not followed' },
);

// The clock and the random source come from the page, and both work.
check('the clock answers', '```exec\nprint(str(time.now() > 1700000000000));\n```', {
  ok: true,
  output: 'true\n',
});

check('random bytes come from the page', '```exec\nprint(str(len(random.hex(8))));\n```', {
  ok: true,
  output: '16\n',
});

// The two ways a program is stopped.
check(
  'an endless loop runs out of steps',
  '```exec\nlet i = 0;\nwhile (i < 100000000) {\n  i = i + 1;\n}\n```',
  { ok: false, error: 'step budget' },
);

check(
  'deep recursion stops at the depth limit',
  '```fn\nfunction f(n: number): number {\n  return f(n + 1);\n}\n```\n```exec\nprint(str(f(1)));\n```',
  { ok: false, error: 'call depth limit' },
);

// The page states the module's size. A typed size drifts the first time the
// module grows, which is what happened, so the page no longer carries one: the
// site build fills {{wasm_mb}} and {{wasm_kb}} from the module it serves. What
// this checks is that nobody typed the number back in.
const gzipped = execFileSync('gzip', ['-9', '-c', wasmPath]).length;
const page = fs.readFileSync(pagePath, 'utf8');
const typed = page.match(/([\d.]+) MB, (\d+) kB gzipped/);
if (typed) {
  failures.push(
    `the page types the module size (${typed[1]} MB, ${typed[2]} kB gzipped) instead of taking it from the module; ` +
      'it should say "{{wasm_mb}} MB, {{wasm_kb}} kB gzipped"',
  );
} else if (!page.includes('{{wasm_mb}} MB, {{wasm_kb}} kB gzipped')) {
  failures.push('the page does not state the module size as "{{wasm_mb}} MB, {{wasm_kb}} kB gzipped"');
}
checked += 1;

const raw = (bytes.length / (1024 * 1024)).toFixed(1);
console.log(`playground module: midad ${version}, ${raw} MB (${Math.round(gzipped / 1024)} kB gzipped)`);
if (failures.length) {
  for (const failure of failures) console.error(`FAIL ${failure}`);
  console.error(`check.mjs: ${failures.length} of ${checked} checks failed`);
  process.exit(1);
}
console.log(`check.mjs: ${checked} checks passed`);
