import { ChangeDetectionStrategy, Component, computed, inject, input } from '@angular/core';
import { DomSanitizer, SafeHtml } from '@angular/platform-browser';

/** A region of page content, as the content build wrote it. */
@Component({
  selector: 'app-html-block',
  changeDetection: ChangeDetectionStrategy.OnPush,
  template: `<div [innerHTML]="body()"></div>`,
  styles: `:host { display: contents; }`,
})
export class HtmlBlock {
  readonly html = input<string>('');
  private readonly sanitizer = inject(DomSanitizer);
  readonly body = computed<SafeHtml>(() =>
    this.sanitizer.bypassSecurityTrustHtml(this.html()),
  );
}
