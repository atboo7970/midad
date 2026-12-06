import { ChangeDetectionStrategy, Component, PLATFORM_ID, afterNextRender, inject } from '@angular/core';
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
    // A prerendered page hydrates rather than navigating, so the router's
    // initial NavigationEnd is not the moment the article is in the document:
    // this runs after the first render, which is.
    afterNextRender(() => this.landOnAnchor());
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
        this.landOnAnchor();
      });
  }

  /**
   * A deep link carries a fragment: /launch/#eval, or a heading someone shared
   * from the contents list. The browser scrolls to it while the page is still
   * static, and the router then restores the scroll position to the top, so the
   * fragment lands at the top of the page instead of at its heading. Scroll
   * again once the navigation has settled, and once more after hydration in
   * case the article was replaced under us.
   */
  private landOnAnchor(): void {
    const hash = location.hash;
    if (hash.length < 2) return;
    const id = decodeURIComponent(hash.slice(1));
    const land = () => {
      const target = document.getElementById(id);
      if (!target) return;
      // already at the heading: leave the reader where they are
      if (Math.abs(target.getBoundingClientRect().top) < 8) return;
      target.scrollIntoView({ block: 'start' });
    };
    requestAnimationFrame(land);
    // hydration replaces the article and the router restores the scroll
    // position after it, so land again once each of those has happened
    setTimeout(land, 400);
    setTimeout(land, 1200);
  }
}
