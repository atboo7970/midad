import { DOCUMENT, Injectable, inject } from '@angular/core';
import { Title } from '@angular/platform-browser';

export interface SeoPage {
  title: string;
  description: string;
  canonical: string;
  jsonld: unknown;
  /** The whole title, when the page already carries it. */
  fullTitle?: string;
  /** "website" for a section index, "article" for a page of content. */
  ogType?: string;
  /** An article's own dates, as its frontmatter gives them. */
  published?: string | null;
  modified?: string | null;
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
    this.set('og:type', page.ogType ?? 'article', true);
    this.set('og:site_name', 'midad', true);
    this.set('og:title', full, true);
    this.set('og:description', page.description, true);
    this.set('og:url', page.canonical, true);
    this.set('og:image', 'https://midad.dev/assets/og-image.png', true);
    this.set('og:image:alt', 'midad', true);
    this.set('og:image:width', '1200', true);
    this.set('og:image:height', '630', true);
    this.set('twitter:card', 'summary_large_image');
    this.set('twitter:title', full);
    this.set('twitter:description', page.description);
    this.set('twitter:image', 'https://midad.dev/assets/og-image.png');
    this.set('twitter:image:alt', 'midad');
    if (page.published) {
      this.set('article:published_time', page.published, true);
    }
    if (page.modified) {
      this.set('article:modified_time', page.modified, true);
    }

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
   * Written straight into the document rather than through the Meta service,
   * which decides the attribute for a tag whose name has a colon in it. Open
   * Graph reads property, X reads name, so each is written where it is read.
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
