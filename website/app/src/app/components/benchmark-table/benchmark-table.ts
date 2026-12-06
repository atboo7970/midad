import { ChangeDetectionStrategy, Component, computed, inject, input } from '@angular/core';
import { DomSanitizer, SafeHtml } from '@angular/platform-browser';

export interface BenchCell {
  v: string;
  cls: string;
}

export interface BenchRow {
  name: string;
  cells: BenchCell[];
}

/** The measured table: real numbers, and the two columns that lose to Go marked. */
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

  private readonly sanitizer = inject(DomSanitizer);
  readonly captionBody = computed<SafeHtml>(() =>
    this.sanitizer.bypassSecurityTrustHtml(this.caption()),
  );
}
