import { ChangeDetectionStrategy, Component, inject } from '@angular/core';
import { RouterLink } from '@angular/router';
import { DomSanitizer, SafeHtml } from '@angular/platform-browser';
import { WORDMARK_SVG } from '../../core/wordmark';
import { Theme } from '../../core/theme';
import { SearchBox } from '../search-box/search-box';

@Component({
  selector: 'app-site-header',
  changeDetection: ChangeDetectionStrategy.OnPush,
  imports: [RouterLink, SearchBox],
  templateUrl: './site-header.html',
})
export class SiteHeader {
  readonly theme = inject(Theme);
  private readonly sanitizer = inject(DomSanitizer);
  readonly wordmark: SafeHtml = this.sanitizer.bypassSecurityTrustHtml(WORDMARK_SVG);
}
