import { ChangeDetectionStrategy, Component, inject, input } from '@angular/core';
import { DomSanitizer, SafeHtml } from '@angular/platform-browser';
import { WORDMARK_ONLY_SVG } from '../../core/wordmark';
import { Theme } from '../../core/theme';

/**
 * One mark animation per page load: the first landing header on a fresh load gets the
 * animated mark, and a client-side navigation back to the landing page gets the static
 * one, so the header does not replay itself every time someone returns to the page.
 */
let markPlayed = false;

/** The launch header: wordmark, version, section links, language and theme. */
@Component({
  selector: 'app-landing-header',
  changeDetection: ChangeDetectionStrategy.OnPush,
  templateUrl: './landing-header.html',
})
export class LandingHeader {
  readonly version = input<string>('');
  readonly theme = inject(Theme);
  private readonly sanitizer = inject(DomSanitizer);
  readonly animate = !markPlayed;
  readonly wordmark: SafeHtml = this.sanitizer.bypassSecurityTrustHtml(WORDMARK_ONLY_SVG);
  constructor() {
    markPlayed = true;
  }

  switchLanguage(): void {
    if (typeof document === 'undefined') return;
    const root = document.documentElement;
    const next = root.lang === 'ar' ? 'en' : 'ar';
    root.lang = next;
    root.dir = next === 'ar' ? 'rtl' : 'ltr';
    try {
      localStorage.setItem('midad-lang', next);
    } catch {
      /* storage can be off; the page still switches */
    }
  }
}
