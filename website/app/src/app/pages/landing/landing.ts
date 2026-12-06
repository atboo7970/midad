import { ChangeDetectionStrategy, Component, inject } from '@angular/core';
import { DomSanitizer, SafeHtml } from '@angular/platform-browser';
import { LandingHeader } from '../../components/landing-header/landing-header';
import { BenchmarkTable, BenchRow } from '../../components/benchmark-table/benchmark-table';
import { Seo } from '../../core/seo';
import landing from '../../../content/landing.json';

interface Region {
  heading: string;
  list: string;
  note: string;
}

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
  footer: string;
};

/** The landing page: the claim, the code, the numbers, the limits, the way in. */
@Component({
  selector: 'app-landing',
  changeDetection: ChangeDetectionStrategy.OnPush,
  imports: [LandingHeader, BenchmarkTable],
  templateUrl: './landing.html',
})
export class Landing {
  private readonly sanitizer = inject(DomSanitizer);
  private readonly seo = inject(Seo);

  readonly version = DATA.version;
  readonly headers = DATA.measured.headers;
  readonly rows = DATA.measured.rows;
  readonly limits = DATA.limits;
  readonly install = DATA.install;
  readonly captionText = DATA.measured.caption;

  readonly hero = this.safe(DATA.hero);
  readonly bars = DATA.term.bars.map((bar) => this.safe(bar));
  readonly code = this.safe(DATA.term.code.codeHtml);
  readonly output = this.safe(DATA.term.output.codeHtml);
  readonly measuredHeading = this.safe(DATA.measured.heading);
  readonly footer = this.safe(DATA.footer);

  constructor() {
    this.seo.apply({
      title: DATA.title,
      fullTitle: DATA.title,
      description: DATA.description,
      canonical: 'https://mdexec.github.io/midad/',
      jsonld: DATA.jsonld,
    });
  }

  private safe(html: string): SafeHtml {
    return this.sanitizer.bypassSecurityTrustHtml(html || '');
  }
}
