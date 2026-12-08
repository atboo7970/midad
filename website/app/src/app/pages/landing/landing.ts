import {
  ChangeDetectionStrategy,
  Component,
  DOCUMENT,
  ElementRef,
  afterNextRender,
  inject,
} from '@angular/core';
import { DomSanitizer, SafeHtml } from '@angular/platform-browser';
import { LandingHeader } from '../../components/landing-header/landing-header';
import { BenchmarkTable, BenchRow } from '../../components/benchmark-table/benchmark-table';
import { Reveal } from '../../core/reveal';
import { Seo } from '../../core/seo';
import landing from '../../../content/landing.json';
import navData from '../../../content/nav.json';

interface Region {
  heading: string;
  list: string;
  note: string;
}

interface NavGroup {
  title: string;
  items: { href: string; label: string }[];
}

const NAV = (navData as unknown as { nav: NavGroup[] }).nav;

const DATA = landing as unknown as {
  title: string;
  description: string;
  jsonld: unknown;
  hero: string;
  version: string;
  term: { bars: string[]; code: { codeHtml: string; text: string }; output: { codeHtml: string } };
  measured: { heading: string; headers: string[]; rows: BenchRow[]; caption: string };
  limits: Region;
  install: Region;
  updates: { items: { version: string; date: string; line: string; href: string }[]; more: string };
  footer: string;
};

/** The landing page: the claim, the code, the numbers, the limits, the way in. */
@Component({
  selector: 'app-landing',
  changeDetection: ChangeDetectionStrategy.OnPush,
  imports: [LandingHeader, BenchmarkTable, Reveal],
  templateUrl: './landing.html',
})
export class Landing {
  private readonly sanitizer = inject(DomSanitizer);
  private readonly seo = inject(Seo);
  private readonly document = inject(DOCUMENT);
  private readonly host = inject<ElementRef<HTMLElement>>(ElementRef);

  readonly version = DATA.version;
  readonly nav = NAV;
  readonly headers = DATA.measured.headers;
  readonly rows = DATA.measured.rows;
  readonly limits = DATA.limits;
  readonly install = DATA.install;
  readonly updates = DATA.updates.items;
  readonly updatesMore = 'Every release, with the changelog entry it came from';
  readonly captionText = DATA.measured.caption;

  readonly hero = this.safe(DATA.hero);
  readonly bars = DATA.term.bars.map((bar) => this.safe(bar));
  readonly code = this.safe(DATA.term.code.codeHtml);
  readonly output = this.safe(DATA.term.output.codeHtml);
  readonly measuredHeading = this.safe(DATA.measured.heading);
  readonly updatesHeading = this.safe('<span class="en">updates</span><span class="ar" lang="ar">آخر التحديثات</span>');
  readonly footer = this.safe(DATA.footer);

  constructor() {
    afterNextRender(() => this.run());
    this.seo.apply({
      title: DATA.title,
      fullTitle: DATA.title,
      description: DATA.description,
      canonical: 'https://midad.dev/',
      ogType: 'website',
      jsonld: DATA.jsonld,
    });
    // The Arabic page is this same landing with lang=ar, so the two point at
    // each other: a crawler reads /ar/ as this page in Arabic, not as a copy of
    // it. Written here rather than in index.html so that only / carries them.
    const alternates: { lang: string; href: string }[] = [
      { lang: 'ar', href: 'https://midad.dev/ar/' },
      { lang: 'en', href: 'https://midad.dev/' },
      { lang: 'x-default', href: 'https://midad.dev/' },
    ];
    if (!this.document.querySelector('link[rel="alternate"][hreflang="ar"]')) {
      for (const alternate of alternates) {
        const link = this.document.createElement('link');
        link.rel = 'alternate';
        link.hreflang = alternate.lang;
        link.href = alternate.href;
        this.document.head.appendChild(link);
      }
    }
  }

  /**
   * The code panel runs: the program is written a line at a time, then its
   * output arrives, then the interpreter / C / Cranelift line under it.
   *
   * The reveal is a clip on the code element, stepped once per line, so the
   * markup and the prerendered HTML are untouched and nothing reflows. It only
   * happens when the reader has not asked for reduced motion; without it the
   * panel is simply already there.
   */
  private run(): void {
    const term = this.host.nativeElement.querySelector<HTMLElement>('.term');
    if (!term) return;
    if (!window.matchMedia('(prefers-reduced-motion: no-preference)').matches) return;
    const code = term.querySelector<HTMLElement>('pre:not(.out) code');
    const output = term.querySelector<HTMLElement>('pre.out code');
    const lines = (element: HTMLElement | null): number => {
      const text = (element?.textContent ?? '').replace(/\n$/, '');
      return text ? text.split('\n').length : 0;
    };
    const codeLines = lines(code);
    const outLines = lines(output);
    const perLine = 26;
    term.style.setProperty('--lines', String(codeLines));
    term.style.setProperty('--out-lines', String(outLines));
    term.style.setProperty('--code-dur', `${Math.max(codeLines * perLine, 200)}ms`);
    term.style.setProperty('--out-dur', `${Math.max(outLines * perLine, 160)}ms`);
    term.style.setProperty('--out-delay', `${codeLines * perLine + 140}ms`);
    term.classList.add('run');
  }

  private safe(html: string): SafeHtml {
    return this.sanitizer.bypassSecurityTrustHtml(html || '');
  }
}
