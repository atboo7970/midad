import { ChangeDetectionStrategy, Component, computed, inject, input } from '@angular/core';
import { DomSanitizer, SafeHtml } from '@angular/platform-browser';

@Component({
  selector: 'app-data-table',
  changeDetection: ChangeDetectionStrategy.OnPush,
  template: `<div class="tablewrap" [innerHTML]="body()"></div>`,
  styles: `
    .tablewrap { overflow-x: auto; max-width: 100%; margin: 0 0 14px; }
  `,
})
export class DataTable {
  readonly html = input<string>('');
  private readonly sanitizer = inject(DomSanitizer);
  readonly body = computed<SafeHtml>(() =>
    this.sanitizer.bypassSecurityTrustHtml(this.html()),
  );
}
