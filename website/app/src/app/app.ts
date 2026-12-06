import { ChangeDetectionStrategy, Component, PLATFORM_ID, inject } from '@angular/core';
import { NavigationEnd, Router, RouterOutlet } from '@angular/router';
import { isPlatformBrowser } from '@angular/common';
import { filter } from 'rxjs/operators';

/** The shell: a page, and nothing else. Each page brings its own header. */
@Component({
  selector: 'app-root',
  changeDetection: ChangeDetectionStrategy.OnPush,
  imports: [RouterOutlet],
  template: `<router-outlet />`,
})
export class App {
  private readonly router = inject(Router);
  private readonly platform = inject(PLATFORM_ID);

  constructor() {
    if (!isPlatformBrowser(this.platform)) return;
    // The site has one URL shape: a directory with a trailing slash. A router
    // link hands the browser /docs/handbook/types without one, so the address
    // bar is put back into the shape the canonical, the sitemap and the links
    // in the page all use.
    this.router.events
      .pipe(filter((event): event is NavigationEnd => event instanceof NavigationEnd))
      .subscribe(() => {
        // read the address bar, not the router's url: the router strips the
        // base path, and the base path is part of the public URL
        const path = location.pathname;
        if (path === '/' || path.endsWith('/')) return;
        if (/\.[a-z0-9]+$/i.test(path)) return;
        history.replaceState(history.state, '', path + '/' + location.search + location.hash);
      });
  }
}
