import { ChangeDetectionStrategy, Component, computed, inject, input } from '@angular/core';
import { DomSanitizer, SafeHtml } from '@angular/platform-browser';

/** A note, a limit, or a diagnostic the page is showing. */
@Component({
  selector: 'app-callout',
  changeDetection: ChangeDetectionStrategy.OnPush,
  template: `<div [class]="kind()" [innerHTML]="body()"></div>`,
})
export class Callout {
  readonly kind = input<'note' | 'limit' | 'example-error'>('note');
  readonly html = input<string>('');

  private readonly sanitizer = inject(DomSanitizer);
  readonly body = computed<SafeHtml>(() =>
    this.sanitizer.bypassSecurityTrustHtml(this.html()),
  );
}
