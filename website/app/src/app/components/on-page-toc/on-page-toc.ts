import { ChangeDetectionStrategy, Component, afterNextRender, input, signal } from '@angular/core';
import { TocEntry } from '../../core/content';

@Component({
  selector: 'app-on-page-toc',
  changeDetection: ChangeDetectionStrategy.OnPush,
  template: `
    @if (entries().length) {
    <details class="toc" id="toc" [open]="open()" (toggle)="remember($event)">
      <summary>On this page</summary>
      <ul>
        @for (entry of entries(); track entry.id) {
          <li [class.l3]="entry.level === 3">
            <a [href]="'#' + entry.id" [class.active]="entry.id === active()">{{ entry.text }}</a>
          </li>
        }
      </ul>
    </details>
    }
  `,
})
export class OnPageToc {
  readonly entries = input<TocEntry[]>([]);
  readonly open = signal(true);
  readonly active = signal('');

  constructor() {
    afterNextRender(() => {
      const wide = matchMedia('(min-width: 1181px)');
      this.open.set(wide.matches);
      wide.addEventListener('change', () => this.open.set(wide.matches));

      if (!('IntersectionObserver' in window)) return;
      const ids: string[] = [];
      for (const entry of this.entries()) {
        const target = document.getElementById(entry.id);
        if (target) ids.push(entry.id);
      }
      const observer = new IntersectionObserver(
        (records) => {
          for (const record of records) {
            if (record.isIntersecting) this.active.set(record.target.id);
          }
        },
        { rootMargin: '-56px 0px -70% 0px' },
      );
      for (const id of ids) {
        const target = document.getElementById(id);
        if (target) observer.observe(target);
      }
    });
  }

  remember(event: Event): void {
    this.open.set((event.target as HTMLDetailsElement).open);
  }
}
