import { Injectable, PLATFORM_ID, inject, signal } from '@angular/core';
import { isPlatformBrowser } from '@angular/common';
import navData from '../../content/nav.json';
import { PAGE_LOADERS } from '../../content/pages.generated';

export interface NavItem {
  href: string;
  label: string;
}

export interface NavGroup {
  title: string;
  items: NavItem[];
}

export interface TocEntry {
  level: number;
  id: string;
  text: string;
}

export interface Crumb {
  href: string;
  label: string;
}

export interface Block {
  type: 'html' | 'code' | 'output' | 'callout' | 'table' | 'list' | 'facts' | 'playground';
  html?: string;
  lang?: string;
  filename?: string;
  codeHtml?: string;
  text?: string;
  label?: string;
  kind?: string;
}

export interface PageLink {
  href: string;
  label: string;
}

export interface PageData {
  route: string;
  src: string;
  title: string;
  description: string;
  canonical: string;
  section: string;
  /** The whole title, when the page already carries it. */
  fullTitle?: string;
  /** "website" for a section index, "article" for a page of content. */
  ogType?: string;
  /** An article's own dates, as its frontmatter gives them. */
  published?: string | null;
  modified?: string | null;
  generated: boolean;
  /** The one line under the H1 saying where the page came from, or "". */
  caption: string;
  crumbs: Crumb[];
  toc: TocEntry[];
  blocks: Block[];
  jsonld: unknown;
  prev: PageLink | null;
  next: PageLink | null;
}

/**
 * The page content, emitted by website/build.py. One file per page, so a page
 * loads its own data and not the whole site. Prerendering reads the same data
 * the browser gets, which is what keeps the two identical.
 */
@Injectable({ providedIn: 'root' })
export class Content {
  readonly version = navData.version;
  readonly nav = navData.nav as NavGroup[];
  readonly loaded = signal(false);

  /** One page, loaded on demand: the route pays for its own content only. */
  async page(route: string): Promise<PageData> {
    const key =
      route.replace(/^\//, '').replace(/^docs\/?/, '').replace(/\/$/, '').replace(/\//g, '-') || 'index';
    const load = PAGE_LOADERS[key];
    if (!load) throw new Error(`no content for ${route} (looked for ${key})`);
    return (await load()).default as PageData;
  }
}

/** Browser-only: nothing here runs during prerender. */
@Injectable({ providedIn: 'root' })
export class Platform {
  readonly isBrowser = isPlatformBrowser(inject(PLATFORM_ID));
}
