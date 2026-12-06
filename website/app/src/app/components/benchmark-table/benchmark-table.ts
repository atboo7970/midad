import {
  ChangeDetectionStrategy,
  Component,
  ElementRef,
  afterRenderEffect,
  computed,
  inject,
  input,
} from '@angular/core';
import { DomSanitizer, SafeHtml } from '@angular/platform-browser';

export interface BenchCell {
  v: string;
  cls: string;
}

export interface BenchRow {
  name: string;
  cells: BenchCell[];
}

/** How long one number takes to reach its value. Short on purpose: the table
 *  is evidence, not a show. */
const COUNT_MS = 620;

interface Countable {
  el: HTMLTableCellElement;
  text: string;
  value: number;
  places: number;
}

/** The measured table: real numbers, and the two columns that lose to Go marked.
 *
 *  The numbers count up once, when the table first comes into view, and land
 *  on the value already in the markup: the last frame writes the original text
 *  back character for character, so nothing is rounded a second time. The
 *  prerendered HTML and the no-JS page carry the real numbers; the counting is
 *  armed only on the client, only once, and not at all when the reader asked
 *  for reduced motion.
 */
@Component({
  selector: 'app-benchmark-table',
  changeDetection: ChangeDetectionStrategy.OnPush,
  template: `
    <table class="tbl">
      <thead>
        <tr>
          @for (head of headers(); track head) { <th>{{ head }}</th> }
        </tr>
      </thead>
      <tbody>
        @for (row of rows(); track row.name) {
          <tr>
            <td class="w">{{ row.name }}</td>
            @for (cell of row.cells; track $index) {
              <td [class]="cell.cls">{{ cell.v }}</td>
            }
          </tr>
        }
      </tbody>
      <caption [innerHTML]="captionBody()"></caption>
    </table>
  `,
})
export class BenchmarkTable {
  readonly headers = input<string[]>([]);
  readonly rows = input<BenchRow[]>([]);
  readonly caption = input<string>('');

  private readonly host = inject<ElementRef<HTMLElement>>(ElementRef);
  private readonly sanitizer = inject(DomSanitizer);
  readonly captionBody = computed<SafeHtml>(() =>
    this.sanitizer.bypassSecurityTrustHtml(this.caption()),
  );

  private armed = false;

  constructor() {
    // afterRenderEffect, not afterNextRender: the rows arrive with the page's
    // content, and the cells it must write to are the ones rendered last.
    afterRenderEffect(() => {
      if (this.armed || !this.rows().length) return;
      this.armed = true;
      if (!window.matchMedia('(prefers-reduced-motion: no-preference)').matches) return;
      if (!('IntersectionObserver' in window)) return;
      this.arm();
    });
  }

  /** Watch the table, and count the numbers the first time it is on screen. */
  private arm(): void {
    const table = this.host.nativeElement.querySelector('table');
    if (!table) return;
    const cells = this.countable(table);
    if (!cells.length) return;
    const observer = new IntersectionObserver(
      (entries) => {
        for (const entry of entries) {
          if (!entry.isIntersecting) continue;
          observer.unobserve(entry.target);
          this.count(cells);
        }
      },
      { threshold: 0.2 },
    );
    observer.observe(table);
  }

  /** Every numeric cell, with the text it must end on. */
  private countable(table: HTMLTableElement): Countable[] {
    const cells: Countable[] = [];
    for (const el of Array.from(table.querySelectorAll<HTMLTableCellElement>('tbody td'))) {
      if (el.classList.contains('w')) continue;
      const text = (el.textContent ?? '').trim();
      if (!/^\d+(\.\d+)?$/.test(text)) continue;
      const dot = text.indexOf('.');
      cells.push({
        el,
        text,
        value: Number(text),
        places: dot === -1 ? 0 : text.length - dot - 1,
      });
    }
    return cells;
  }

  /** One pass, no loop: zero to the measured value, then the text as written. */
  private count(cells: Countable[]): void {
    const start = performance.now();
    const frame = (now: number) => {
      const t = Math.min(1, (now - start) / COUNT_MS);
      const eased = 1 - Math.pow(1 - t, 3);
      for (const cell of cells) {
        cell.el.textContent = t >= 1 ? cell.text : (cell.value * eased).toFixed(cell.places);
      }
      if (t < 1) requestAnimationFrame(frame);
    };
    requestAnimationFrame(frame);
  }
}
