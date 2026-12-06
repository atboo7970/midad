import { ChangeDetectionStrategy, Component, input } from '@angular/core';

@Component({
  selector: 'app-site-footer',
  changeDetection: ChangeDetectionStrategy.OnPush,
  template: `
    <footer>
      <span>midad {{ version() }} &middot; MIT</span>
      <a href="/midad/docs/limits/">Known limits</a>
    </footer>
  `,
})
export class SiteFooter {
  readonly version = input<string>('');
}
