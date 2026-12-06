import { ChangeDetectionStrategy, Component, OnInit, inject, input } from '@angular/core';
import { ResolveFn, RouterLink } from '@angular/router';
import { Content, PageData } from '../../core/content';
import { Reveal } from '../../core/reveal';
import { Seo } from '../../core/seo';
import { SiteHeader } from '../../components/site-header/site-header';
import { SidebarTree } from '../../components/sidebar-tree/sidebar-tree';
import { OnPageToc } from '../../components/on-page-toc/on-page-toc';
import { Breadcrumbs } from '../../components/breadcrumbs/breadcrumbs';
import { CodeBlock } from '../../components/code-block/code-block';
import { Callout } from '../../components/callout/callout';
import { DataTable } from '../../components/data-table/data-table';
import { HtmlBlock } from '../../components/html-block/html-block';
import { Playground } from '../../components/playground/playground';
import { SiteFooter } from '../../components/site-footer/site-footer';

export const pageResolver: ResolveFn<PageData> = (route) =>
  inject(Content).page(route.data['route'] as string);

@Component({
  selector: 'app-doc-page',
  changeDetection: ChangeDetectionStrategy.OnPush,
  imports: [SiteHeader, SidebarTree, OnPageToc, Breadcrumbs, CodeBlock, Callout, DataTable,
            HtmlBlock, Playground, SiteFooter, RouterLink, Reveal],
  templateUrl: './doc-page.html',
  styles: `:host { display: contents; }`,
})
export class DocPage implements OnInit {
  readonly page = input.required<PageData>();

  private readonly content = inject(Content);
  private readonly seo = inject(Seo);

  readonly nav = this.content.nav;
  readonly version = this.content.version;

  ngOnInit(): void {
    // also runs during prerender, which is how the head tags reach the HTML
    this.seo.apply(this.page());
  }
}
