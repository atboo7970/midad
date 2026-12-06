import { ChangeDetectionStrategy, Component, afterNextRender, input, signal } from '@angular/core';
import { RouterLink, RouterLinkActive } from '@angular/router';
import { NavGroup } from '../../core/content';

/**
 * The tree, and its own disclosure: the same markup is a column on a wide
 * screen and a menu button on a narrow one, and the server sends it open so
 * the links are in the HTML either way.
 */
@Component({
  selector: 'app-sidebar-tree',
  changeDetection: ChangeDetectionStrategy.OnPush,
  imports: [RouterLink, RouterLinkActive],
  template: `
    <details class="nav" id="nav" [open]="open()" (toggle)="remember($event)">
      <summary>Documentation menu</summary>
      <aside class="side">
        @for (group of groups(); track group.title) {
          <div class="group">
            <div class="group-title">{{ group.title }}</div>
            <ul>
              @for (item of group.items; track item.href) {
                <li>
                  <a [routerLink]="item.href" routerLinkActive="current"
                     [routerLinkActiveOptions]="{ exact: true }">{{ item.label }}</a>
                </li>
              }
            </ul>
          </div>
        }
      </aside>
    </details>
  `,
  styles: `:host { display: contents; }`,
})
export class SidebarTree {
  readonly groups = input<NavGroup[]>([]);
  readonly open = signal(true);

  constructor() {
    afterNextRender(() => {
      const wide = matchMedia('(min-width: 1001px)');
      this.open.set(wide.matches);
      wide.addEventListener('change', () => this.open.set(wide.matches));
    });
  }

  remember(event: Event): void {
    this.open.set((event.target as HTMLDetailsElement).open);
  }
}
