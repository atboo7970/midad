import { Directive, ElementRef, Injector, afterNextRender, inject } from '@angular/core';

/**
 * Section content arrives as it enters the viewport.
 *
 * The element is only armed on the client, and only when the reader has not
 * asked for reduced motion, so the prerendered HTML and the no-JS page show
 * everything as it is. Nothing here changes layout: the armed state moves the
 * element by a few pixels and fades it, and the arrival is a one-shot
 * transition that ends at the element's own position.
 */
@Directive({ selector: '[appReveal]', standalone: true })
export class Reveal {
  private readonly host = inject<ElementRef<HTMLElement>>(ElementRef);
  private readonly injector = inject(Injector);

  constructor() {
    afterNextRender(() => {
      const element = this.host.nativeElement;
      if (!window.matchMedia('(prefers-reduced-motion: no-preference)').matches) return;
      if (!('IntersectionObserver' in window)) return;
      element.classList.add('armed');
      const observer = new IntersectionObserver(
        (entries) => {
          for (const entry of entries) {
            if (!entry.isIntersecting) continue;
            entry.target.classList.add('is-in');
            observer.unobserve(entry.target);
          }
        },
        // threshold 0, not a fraction: a page taller than the viewport can never
        // show 4% of itself, so a fractional threshold left long pages at
        // opacity 0 forever on a phone. Any intersection reveals the element.
        { rootMargin: '0px 0px -6% 0px', threshold: 0 },
      );
      observer.observe(element);
    });
  }
}
