// One program, one worker, one answer.
//
// The page creates this worker per run and terminates it when the run is over,
// for two reasons: a program that loops forever is stopped by killing the thread
// it runs on, and a program that traps (a wasm stack overflow, say) leaves an
// instance whose memory cannot be trusted afterwards. A fresh instance per run
// makes both of those a cleanup rather than a recovery.
//
// It is plain JavaScript with no build step, served from
// /playground/worker.js next to /playground/midad.wasm.

self.onmessage = async (event) => {
  const { module, source, fuel, budgetMs } = event.data;

  // The module imports its clock and its random source, because a browser has no
  // operating system to ask. `instance` is read lazily: the memory grows.
  let instance;
  const imports = {
    env: {
      midad_mono_ms: () => performance.now(),
      midad_wall_ms: () => Date.now(),
      midad_random: (ptr, len) => {
        const view = new Uint8Array(instance.exports.memory.buffer, ptr, len);
        // getRandomValues caps at 65536 bytes per call; the language caps
        // `random.hex` at 1024, so this is one call in practice.
        for (let at = 0; at < len; at += 65536) {
          crypto.getRandomValues(view.subarray(at, Math.min(at + 65536, len)));
        }
      },
    },
  };

  try {
    instance = await WebAssembly.instantiate(module, imports);
  } catch (error) {
    self.postMessage({ ok: false, error: `the interpreter did not load: ${error}` });
    return;
  }

  const exports = instance.exports;
  const text = new TextEncoder();
  const bytes = text.encode(source);
  const ptr = exports.midad_alloc(bytes.length);
  new Uint8Array(exports.memory.buffer, ptr, bytes.length).set(bytes);

  let answer;
  try {
    exports.midad_run(ptr, bytes.length, fuel, budgetMs);
    const at = exports.midad_answer_ptr();
    const len = exports.midad_answer_len();
    const json = new TextDecoder().decode(new Uint8Array(exports.memory.buffer, at, len));
    answer = JSON.parse(json);
  } catch (error) {
    // A trap is not a program error with a line number: it is the interpreter
    // running out of the stack the page gave it, or a bug in the interpreter.
    // Either way it is reported as what happened, not as the program's fault.
    self.postMessage({
      ok: false,
      trapped: true,
      error: `the interpreter stopped: ${error && error.message ? error.message : error}`,
    });
    return;
  }

  const versionAt = exports.midad_version_ptr();
  const versionLen = exports.midad_version_len();
  const version = new TextDecoder().decode(new Uint8Array(exports.memory.buffer, versionAt, versionLen));
  self.postMessage({ ok: true, answer, version });
};
