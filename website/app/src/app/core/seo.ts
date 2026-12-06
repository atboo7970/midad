import { DOCUMENT, Injectable, inject } from '@angular/core';
import { Title } from '@angular/platform-browser';

export interface SeoPage {
  title: string;
  description: string;
  canonical: string;
  jsonld: unknown;
  /** The whole title, when the page already carries it. */
  fullTitle?: string;
}

/** Title, description, canonical and JSON-LD, written while the page prerenders. */
@Injectable({ providedIn: 'root' })
export class Seo {
  private readonly title = inject(Title);
  private readonly document = inject(DOCUMENT);

  apply(page: SeoPage): void {
    const full = page.fullTitle ?? `${page.title} - midad docs`;
    this.title.setTitle(full);
    this.set('description', page.description);
    this.set('og:type', 'article', true);
    this.set('og:site_name', 'midad docs', true);
    this.set('og:title', full, true);
    this.set('og:description', page.description, true);
    this.set('og:url', page.canonical, true);
    this.set('og:image', 'https://mdexec.github.io/midad/assets/og-image.png', true);
    this.set('twitter:card', 'summary', true);
    this.set('twitter:title', full, true);
    this.set('twitter:description', page.description, true);

    let link = this.document.querySelector<HTMLLinkElement>('link[rel="canonical"]');
    if (!link) {
      link = this.document.createElement('link');
      link.rel = 'canonical';
      this.document.head.appendChild(link);
    }
    link.href = page.canonical;

    if (page.jsonld) {
      const script = this.document.createElement('script');
      script.type = 'application/ld+json';
      script.textContent = JSON.stringify(page.jsonld);
      this.document.head.appendChild(script);
    }
  }

  /**
   * Written straight into the document: the Meta service moves a name="x:y"
   * tag onto the property attribute, and twitter reads name.
   */
  private set(name: string, content: string, property = false): void {
    const attr = property ? 'property' : 'name';
    const existing = this.document.querySelector(`meta[${attr}="${name}"]`);
    if (existing) {
      existing.setAttribute('content', content);
      return;
    }
    const tag = this.document.createElement('meta');
    tag.setAttribute(attr, name);
    tag.setAttribute('content', content);
    this.document.head.appendChild(tag);
  }
}
