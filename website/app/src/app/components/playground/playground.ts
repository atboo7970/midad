import { ChangeDetectionStrategy, Component, PLATFORM_ID, computed, inject, signal } from '@angular/core';
import { isPlatformBrowser } from '@angular/common';
import { Content } from '../../core/content';

/** One program a visitor can load into the editor. */
interface Example {
  readonly name: string;
  readonly code: string;
}

/** One diagnostic the checker produced, placed at a line of the program. */
interface Placement {
  readonly code: string;
  readonly message: string;
  readonly line: number;
  readonly column: number;
  readonly warning: boolean;
  readonly help: string;
}

/** What the interpreter answered, as `crates/midad-wasm` writes it. */
interface Answer {
  readonly ok: boolean;
  readonly output: string;
  readonly error: string;
  readonly ms: number;
  readonly diagnostics: readonly Placement[];
}

/**
 * The programs the page opens with, taken from the language's own tutorial so
 * the first thing a visitor runs is a program the site already documents.
 */
const EXAMPLES: readonly Example[] = [
  {
    name: 'Hello',
    code: `---
midad: "0.1"
module: hello
---

# Hello

\`\`\`exec
print("hello from midad");
\`\`\`
`,
  },
  {
    name: 'Functions',
    code: `---
midad: "0.1"
module: functions
---

\`\`\`fn
function square(n: number): number {
  return n * n;
}

function shout(text: string): string {
  return upper(text) + "!";
}
\`\`\`

\`\`\`exec
print(str(square(7)));
print(shout("midad"));
\`\`\`
`,
  },
  {
    name: 'Lists and maps',
    code: `---
midad: "0.1"
module: mutate
---

\`\`\`exec
let xs = ["b", "a"];
sort(xs);
print(str(xs));

let gone = remove_at(xs, 0);
print(gone);
print(str(xs));

let m = {"pages": 412};
m = put(m, "read", true);
print(str(keys(m)));
\`\`\`
`,
  },
];

/** Steps one run may spend, matching what the site says on the page. */
const FUEL = 20_000_000;
/** Wall clock one run may spend, in milliseconds. */
const BUDGET_MS = 5000;
/** When the worker itself is killed: the budget, plus time to start the module. */
const HARD_STOP_MS = BUDGET_MS + 5000;

/**
 * The playground: a program, a Run button and what it printed.
 *
 * The interpreter is WebAssembly built from the same `midad-core` the binary
 * runs (`crates/midad-wasm`), and every run gets its own Web Worker, so a
 * program that loops forever cannot freeze the page and a program that traps
 * cannot leave a half-broken instance behind. Nothing is fetched until the first
 * Run: the page is prerendered as HTML and stays that way for a reader who never
 * presses the button.
 */
@Component({
  selector: 'app-playground',
  changeDetection: ChangeDetectionStrategy.OnPush,
  template: `
    <div class="pg">
      <div class="pg-bar">
        <label class="pg-field">
          <span>Example</span>
          <select #pick (change)="load(pick.value)" aria-label="Load an example program">
            @for (label of labels(); track $index; let i = $index) {
              <option [value]="i" [selected]="i === current()">{{ label }}</option>
            }
          </select>
        </label>
        <button class="pg-run" type="button" (click)="run()" [disabled]="busy()">Run</button>
        <button class="pg-stop" type="button" (click)="stop()" [disabled]="!busy()">Stop</button>
        <span class="pg-status" role="status" aria-live="polite">{{ status() }}</span>
      </div>

      <label class="pg-label" for="playground-source">The program</label>
      <textarea
        id="playground-source"
        class="pg-editor"
        spellcheck="false"
        autocapitalize="off"
        autocomplete="off"
        wrap="off"
        [rows]="rows()"
        [value]="source()"
        (input)="edit($event)"
        (keydown.tab)="tab($event)"
      ></textarea>

      <div class="pg-label pg-out-label">What it printed</div>
      <pre class="pg-out" [class.pg-quiet]="!output()">{{ output() || 'Nothing yet: press Run.' }}</pre>

      @if (error()) {
        <p class="pg-error">{{ error() }}</p>
      }
      @if (diagnostics().length) {
        <ul class="pg-diags">
          @for (d of diagnostics(); track $index) {
            <li>
              <span class="pg-where">{{ d.line }}:{{ d.column }}</span>
              <span class="pg-code">{{ d.code }}</span>
              <span class="pg-msg">{{ d.message }}</span>
              @if (d.help) {
                <span class="pg-help">{{ d.help }}</span>
              }
            </li>
          }
        </ul>
      }
      @if (versionNote()) {
        <p class="pg-note">{{ versionNote() }}</p>
      }
    </div>
  `,
  styles: `
    :host {
      display: block;
      margin: 1.5rem 0;
    }
    .pg {
      border: 1px solid var(--rule);
      border-radius: 10px;
      background: var(--panel);
      overflow: hidden;
    }
    .pg-bar {
      display: flex;
      flex-wrap: wrap;
      gap: 0.6rem;
      align-items: center;
      padding: 0.6rem 0.75rem;
      border-bottom: 1px solid var(--rule);
      background: var(--panel-2);
    }
    .pg-field {
      display: inline-flex;
      gap: 0.4rem;
      align-items: center;
      font-size: 0.82rem;
      color: var(--muted);
    }
    .pg-field select {
      font: inherit;
      color: var(--ink);
      background: var(--paper);
      border: 1px solid var(--rule-2);
      border-radius: 6px;
      padding: 0.2rem 0.4rem;
    }
    .pg-run,
    .pg-stop {
      font: inherit;
      font-size: 0.86rem;
      border-radius: 6px;
      padding: 0.3rem 0.85rem;
      cursor: pointer;
      border: 1px solid var(--accent);
    }
    .pg-run {
      background: var(--accent);
      color: var(--accent-ink);
      font-weight: 600;
    }
    .pg-stop {
      background: transparent;
      color: var(--ink);
      border-color: var(--rule-2);
    }
    .pg-run:disabled,
    .pg-stop:disabled {
      opacity: 0.45;
      cursor: default;
    }
    .pg-status {
      margin-left: auto;
      font-size: 0.82rem;
      color: var(--muted);
      font-family: var(--mono);
    }
    .pg-label {
      display: block;
      padding: 0.45rem 0.75rem 0.2rem;
      font-size: 0.72rem;
      letter-spacing: 0.06em;
      text-transform: uppercase;
      color: var(--muted);
    }
    .pg-editor {
      display: block;
      width: 100%;
      box-sizing: border-box;
      border: 0;
      border-top: 1px solid var(--rule);
      background: var(--paper);
      color: var(--ink);
      font-family: var(--mono);
      font-size: 0.86rem;
      line-height: 1.55;
      padding: 0.7rem 0.75rem;
      resize: vertical;
      tab-size: 2;
    }
    .pg-editor:focus-visible {
      outline: 2px solid var(--accent);
      outline-offset: -2px;
    }
    .pg-out-label {
      border-top: 1px solid var(--rule);
    }
    .pg-out {
      margin: 0;
      padding: 0.6rem 0.75rem 0.8rem;
      font-family: var(--mono);
      font-size: 0.86rem;
      line-height: 1.55;
      color: var(--ink);
      white-space: pre-wrap;
      word-break: break-word;
      min-height: 3.2rem;
    }
    .pg-quiet {
      color: var(--muted);
    }
    .pg-error {
      margin: 0;
      padding: 0 0.75rem 0.7rem;
      color: var(--worse);
      font-family: var(--mono);
      font-size: 0.84rem;
      white-space: pre-wrap;
    }
    .pg-diags {
      margin: 0;
      padding: 0 0.75rem 0.8rem 1.6rem;
      font-size: 0.84rem;
    }
    .pg-diags li {
      margin: 0.25rem 0;
    }
    .pg-where,
    .pg-code {
      font-family: var(--mono);
      color: var(--muted);
      margin-right: 0.4rem;
    }
    .pg-help {
      display: block;
      color: var(--muted);
    }
    .pg-note {
      margin: 0;
      padding: 0 0.75rem 0.8rem;
      font-size: 0.82rem;
      color: var(--muted);
    }
  `,
})
export class Playground {
  readonly examples = EXAMPLES;

  /** True once the program in the box is no longer the example that was loaded. */
  readonly dirty = signal(false);
  /**
   * What the picker shows. An edited program says so, because a picker that
   * names one program while the box holds another is a lie about the thing the
   * reader is about to run.
   */
  readonly labels = computed(() =>
    EXAMPLES.map((example, i) =>
      i === this.current() && this.dirty() ? `${example.name} (edited)` : example.name,
    ),
  );

  readonly source = signal(EXAMPLES[0].code);
  readonly output = signal('');
  readonly error = signal('');
  readonly status = signal('Ready.');
  readonly busy = signal(false);
  readonly current = signal(0);
  readonly diagnostics = signal<readonly Placement[]>([]);
  readonly versionNote = signal('');
  readonly rows = signal(EXAMPLES[0].code.split('\n').length + 1);

  private readonly platform = inject(PLATFORM_ID);
  private readonly content = inject(Content);
  private compiled: WebAssembly.Module | null = null;
  private worker: Worker | null = null;
  private timer: number | null = null;

  load(index: string): void {
    const at = Number(index);
    const example = EXAMPLES[at];
    if (!example) return;
    this.current.set(at);
    this.source.set(example.code);
    this.rows.set(example.code.split('\n').length + 1);
    this.dirty.set(false);
    this.output.set('');
    this.error.set('');
    this.diagnostics.set([]);
    this.versionNote.set('');
    this.status.set('Ready.');
  }

  edit(event: Event): void {
    const value = (event.target as HTMLTextAreaElement).value;
    this.source.set(value);
    this.dirty.set(value !== EXAMPLES[this.current()]?.code);
  }

  /** Tab indents instead of leaving the editor: this is source, not prose. */
  tab(event: Event): void {
    event.preventDefault();
    const editor = event.target as HTMLTextAreaElement;
    const start = editor.selectionStart;
    const end = editor.selectionEnd;
    editor.value = editor.value.slice(0, start) + '  ' + editor.value.slice(end);
    editor.selectionStart = start + 2;
    editor.selectionEnd = start + 2;
    this.source.set(editor.value);
    this.dirty.set(editor.value !== EXAMPLES[this.current()]?.code);
  }

  async run(): Promise<void> {
    if (!isPlatformBrowser(this.platform) || this.busy()) return;
    this.busy.set(true);
    this.output.set('');
    this.error.set('');
    this.diagnostics.set([]);
    this.status.set('Loading the interpreter...');
    let module: WebAssembly.Module;
    try {
      module = await this.interpreter();
    } catch (failure) {
      this.busy.set(false);
      this.status.set('Could not start.');
      this.error.set(String(failure));
      return;
    }
    if (!isPlatformBrowser(this.platform)) return;
    this.status.set('Running...');
    const worker = new Worker('/playground/worker.js');
    this.worker = worker;
    this.timer = window.setTimeout(() => {
      this.stop();
      this.status.set(`Stopped after ${BUDGET_MS / 1000} seconds.`);
      this.error.set(
        'The program was still running at the wall-clock limit, so the worker it ran in was killed. ' +
          'Nothing was left half-run: the next Run starts a new one.',
      );
    }, HARD_STOP_MS);
    worker.onmessage = (event: MessageEvent) => this.finished(event.data as Record<string, unknown>);
    worker.onerror = (event: ErrorEvent) => {
      this.close();
      this.status.set('Stopped.');
      this.error.set(event.message || 'the worker failed');
    };
    worker.postMessage({ module, source: this.source(), fuel: FUEL, budgetMs: BUDGET_MS });
  }

  stop(): void {
    if (!this.worker) return;
    this.close();
    this.busy.set(false);
    this.status.set('Stopped.');
  }

  private interpreter(): Promise<WebAssembly.Module> {
    if (this.compiled) return Promise.resolve(this.compiled);
    return fetch('/playground/midad.wasm').then(async (response) => {
      if (!response.ok) {
        throw new Error(
          `The interpreter is not on this site: /playground/midad.wasm answered ${response.status}. ` +
            'The module is built by website/playground/build.sh; a deploy that skipped it has no playground.',
        );
      }
      this.compiled = await WebAssembly.compile(await response.arrayBuffer());
      return this.compiled;
    });
  }

  private finished(data: Record<string, unknown>): void {
    this.close();
    this.busy.set(false);
    if (!data['ok']) {
      this.status.set('Stopped.');
      this.error.set(String(data['error'] ?? 'the interpreter stopped'));
      return;
    }
    const answer = data['answer'] as Answer;
    const version = String(data['version'] ?? '');
    if (version && version !== this.content.version) {
      this.versionNote.set(
        `This page documents midad ${this.content.version} and the module in the browser is ${version}.`,
      );
    }
    this.output.set(answer.output);
    this.error.set(answer.error);
    this.diagnostics.set(answer.diagnostics);
    this.status.set(answer.ok ? (answer.ms < 1 ? 'Ran in under a millisecond.' : `Ran in ${answer.ms} ms.`) : 'Stopped with an error.');
  }

  private close(): void {
    if (this.timer !== null) {
      window.clearTimeout(this.timer);
      this.timer = null;
    }
    this.worker?.terminate();
    this.worker = null;
  }
}
