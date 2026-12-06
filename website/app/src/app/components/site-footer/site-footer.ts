import { ChangeDetectionStrategy, Component, input } from '@angular/core';

@Component({
  selector: 'app-site-footer',
  changeDetection: ChangeDetectionStrategy.OnPush,
  template: `
    <footer>
      <span>midad {{ version() }} &middot; MIT</span>
      <a href="https://github.com/mdexec/midad/blob/main/website/content">Edit this page</a>
      <a href="/docs/limits">Known limits</a>
    </footer>
  `,
})
export class SiteFooter {
  readonly version = input<string>('');
}
