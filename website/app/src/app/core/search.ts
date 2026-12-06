import { Injectable, signal } from '@angular/core';

export interface Hit {
  href: string;
  title: string;
  section: string;
  excerpt: string;
  excerptHtml: string;
}

interface Row {
  u: string;
  t: string;
  s: string;
  d: string;
  k: string;
}

interface TextRow {
  u: string;
  t: string;
  s: string;
  x: string;
}

const SHARDS = ['start', 'tour', 'handbook', 'reference', 'cli', 'status', 'diagnostics'];

/**
 * Search is browser-only: a manifest on the first keystroke, then one shard per
 * section. Prerendering never runs this, and it reads nothing but what the site
 * serves itself.
 */
@Injectable({ providedIn: 'root' })
export class Search {
  readonly query = signal('');
  readonly hits = signal<Hit[]>([]);
  readonly open = signal(false);
  readonly active = signal(-1);

  private manifest: Row[] | null = null;
  private text = new Map<string, TextRow[]>();
  private asking = new Set<string>();

  async input(value: string): Promise<void> {
    this.query.set(value);
    const terms = this.terms(value);
    if (!terms.length) {
      this.hits.set([]);
      this.open.set(false);
      this.active.set(-1);
      return;
    }
    if (!this.manifest) await this.loadManifest();
    if (!this.manifest) return;
    this.open.set(true);
    this.rank(terms);
    if (!this.hits().length) {
      await this.loadAllShards();
      this.rank(terms);
    }
    this.active.set(this.hits().length ? 0 : -1);
  }

  move(step: number): void {
    const count = this.hits().length;
    if (!count) return;
    this.active.set((this.active() + step + count) % count);
  }

  close(): void {
    this.open.set(false);
    this.active.set(-1);
  }

  private terms(q: string): string[] {
    return q.toLowerCase().split(/\s+/).filter((t) => t.length > 0);
  }

  private async loadManifest(): Promise<void> {
    try {
      // relative to the document, not the route: a deep page must still find it
      const response = await fetch(new URL('search-index.json', document.baseURI));
      if (!response.ok) return;
      this.manifest = (await response.json()) as Row[];
    } catch {
      this.manifest = null;
    }
  }

  private async loadShard(name: string): Promise<void> {
    if (this.text.has(name) || this.asking.has(name)) return;
    this.asking.add(name);
    try {
      const response = await fetch(new URL(`search/${name}.json`, document.baseURI));
      if (response.ok) this.text.set(name, (await response.json()) as TextRow[]);
    } catch {
      /* a shard that does not arrive is a smaller result set, not a broken page */
    } finally {
      this.asking.delete(name);
    }
  }

  private async loadAllShards(): Promise<void> {
    await Promise.all(SHARDS.map((name) => this.loadShard(name)));
  }

  private rank(terms: string[]): void {
    if (!this.manifest) return;
    const scored: { hit: Hit; score: number }[] = [];
    for (const row of this.manifest) {
      const text = this.textOf(row.u);
      const score = this.score(row, text, terms);
      if (score <= 0) continue;
      const made = this.excerpt(text || row.d, terms);
      scored.push({
        score,
        hit: { href: row.u, title: row.t, section: row.s, excerpt: made.text, excerptHtml: made.html },
      });
    }
    scored.sort((a, b) => b.score - a.score || a.hit.title.localeCompare(b.hit.title));
    this.hits.set(scored.slice(0, 10).map((s) => s.hit));
  }

  private textOf(href: string): string {
    for (const rows of this.text.values()) {
      const row = rows.find((r) => r.u === href);
      if (row) return row.x;
    }
    return '';
  }

  private score(row: Row, text: string, terms: string[]): number {
    const title = row.t.toLowerCase();
    const body = text.toLowerCase();
    const description = (row.d || '').toLowerCase();
    let total = 0;
    for (const term of terms) {
      let best = 0;
      if (title === term) best = 40;
      else if (title.startsWith(term)) best = 22;
      else if (title.includes(term)) best = 12;
      if (row.s.toLowerCase().includes(term)) best = Math.max(best, 6);
      if (description.includes(term)) best = Math.max(best, 5);
      if (body.includes(term)) best = Math.max(best, 4);
      if (!best) return 0;
      total += best;
    }
    return total;
  }

  private excerpt(source: string, terms: string[]): { text: string; html: string } {
    const flat = (source || '').replace(/\s+/g, ' ').trim();
    if (!flat) return { text: '', html: '' };
    const lower = flat.toLowerCase();
    let at = -1;
    for (const term of terms) {
      at = lower.indexOf(term);
      if (at >= 0) break;
    }
    if (at < 0) at = 0;
    const start = Math.max(0, at - 60);
    const end = Math.min(flat.length, at + 150);
    let slice = flat.slice(start, end);
    if (start > 0) {
      const space = slice.indexOf(' ');
      if (space > 0 && space < 24) slice = slice.slice(space + 1);
    }
    slice = slice.trim().replace(/\s+([,.;:!?])/g, '$1');
    const text = (start > 0 ? '... ' : '') + slice + (end < flat.length ? ' ...' : '');
    return { text, html: this.mark(text, terms) };
  }

  private mark(text: string, terms: string[]): string {
    let out = text.replace(/[&<>"]/g, (c) => ({ '&': '&amp;', '<': '&lt;', '>': '&gt;', '"': '&quot;' })[c] as string);
    for (const term of terms) {
      const safe = term.replace(/[.*+?^${}()|[\]\\]/g, '\\$&');
      if (!safe) continue;
      out = out.replace(new RegExp(`(${safe})`, 'ig'), '<mark>$1</mark>');
    }
    return out;
  }
}
