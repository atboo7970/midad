import { ChangeDetectionStrategy, Component, input } from '@angular/core';
import { RouterLink } from '@angular/router';
import { Crumb } from '../../core/content';

@Component({
  selector: 'app-breadcrumbs',
  changeDetection: ChangeDetectionStrategy.OnPush,
  imports: [RouterLink],
  template: `
    <nav class="crumbs" aria-label="Breadcrumb">
      <ol>
        @for (crumb of crumbs(); track crumb.label) {
          <li>
            @if (crumb.href) { <a [routerLink]="crumb.href">{{ crumb.label }}</a> }
            @else { <span>{{ crumb.label }}</span> }
          </li>
        }
      </ol>
    </nav>
  `,
})
export class Breadcrumbs {
  readonly crumbs = input<Crumb[]>([]);
}
