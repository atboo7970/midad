import { ChangeDetectionStrategy, Component, inject, input } from '@angular/core';
import { DomSanitizer, SafeHtml } from '@angular/platform-browser';
import { Platform } from '../../core/content';

@Component({
  selector: 'app-code-block',
  changeDetection: ChangeDetectionStrategy.OnPush,
  template: `
    <figure class="code" [attr.data-lang]="lang()" [class.has-filename]="!!filename()">
      @if (filename()) {
        <div class="filename"><span class="name">{{ filename() }}</span><span class="lang">{{ lang() }}</span></div>
      }
      <pre><code [innerHTML]="code()"></code></pre>
      @if (browser) {
        <button class="copy" type="button" [class.done]="copied" (click)="copy()"
                [attr.aria-label]="'Copy this ' + (lang() || 'code') + ' block'">
          {{ copied ? 'Copied' : 'Copy' }}
        </button>
      }
    </figure>
  `,
})
export class CodeBlock {
  readonly lang = input<string>('text');
  readonly filename = input<string>('');
  readonly codeHtml = input<string>('');
  readonly text = input<string>('');

  readonly browser = new Platform().isBrowser;
  copied = false;

  private readonly sanitizer = inject(DomSanitizer);

  code(): SafeHtml {
    return this.sanitizer.bypassSecurityTrustHtml(this.codeHtml());
  }

  copy(): void {
    const text = this.text();
    if (navigator.clipboard?.writeText) {
      void navigator.clipboard.writeText(text).then(() => this.done());
    }
  }

  private done(): void {
    this.copied = true;
    setTimeout(() => (this.copied = false), 1400);
  }
}
