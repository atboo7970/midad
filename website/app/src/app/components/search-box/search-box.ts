import { ChangeDetectionStrategy, Component, inject, input } from '@angular/core';
import { Router } from '@angular/router';
import { Search } from '../../core/search';

/** The search field and its results panel. Everything it shows comes from Search. */
@Component({
  selector: 'app-search-box',
  changeDetection: ChangeDetectionStrategy.OnPush,
  template: `
    <input
      id="q"
      type="search"
      [placeholder]="placeholder()"
      autocomplete="off"
      spellcheck="false"
      role="combobox"
      aria-controls="results"
      aria-autocomplete="list"
      [attr.aria-expanded]="search.open()"
      aria-label="Search the docs"
      [value]="search.query()"
      (input)="typed($event)"
      (keydown)="key($event)"
      (focus)="search.open() && search.input(search.query())" />

    <div id="results" class="results" role="listbox" aria-label="Search results" [hidden]="!search.open()">
      <div class="results-inner">
        @if (search.hits().length) {
          @for (hit of search.hits(); track hit.href; let i = $index) {
            <a [href]="hit.href" role="option" [attr.aria-selected]="i === search.active()"
               [class.sel]="i === search.active()" (click)="go($event, hit.href)">
              <span class="t">{{ hit.title }}</span>
              <span class="where">{{ hit.section }}</span>
              <div class="excerpt" [innerHTML]="hit.excerptHtml"></div>
            </a>
          }
        } @else if (search.query()) {
          <div class="none">No page matches that.</div>
        }
      </div>
    </div>
  `,
  styles: `:host { display: contents; }`,
})
export class SearchBox {
  readonly placeholder = input('Search the docs');
  readonly search = inject(Search);
  private readonly router = inject(Router);

  typed(event: Event): void {
    void this.search.input((event.target as HTMLInputElement).value);
  }

  key(event: KeyboardEvent): void {
    if (event.key === 'ArrowDown') {
      event.preventDefault();
      this.search.move(1);
    } else if (event.key === 'ArrowUp') {
      event.preventDefault();
      this.search.move(-1);
    } else if (event.key === 'Enter') {
      const hit = this.search.hits()[this.search.active()];
      if (hit) {
        event.preventDefault();
        void this.router.navigateByUrl(hit.href);
        this.search.close();
      }
    } else if (event.key === 'Escape') {
      this.search.close();
    }
  }

  go(event: Event, href: string): void {
    event.preventDefault();
    void this.router.navigateByUrl(href);
    this.search.close();
  }
}
