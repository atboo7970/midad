import { Injectable, signal } from '@angular/core';

@Injectable({ providedIn: 'root' })
export class Theme {
  private readonly current = signal<'light' | 'dark'>(this.initial());
  readonly value = this.current.asReadonly();

  private initial(): 'light' | 'dark' {
    if (typeof document === 'undefined') return 'light';
    const set = document.documentElement.dataset['theme'];
    if (set === 'dark' || set === 'light') return set;
    return typeof matchMedia === 'function' && matchMedia('(prefers-color-scheme: dark)').matches
      ? 'dark'
      : 'light';
  }

  toggle(): void {
    const next = this.current() === 'dark' ? 'light' : 'dark';
    this.current.set(next);
    if (typeof document === 'undefined') return;
    document.documentElement.dataset['theme'] = next;
    try {
      localStorage.setItem('midad-theme', next);
    } catch {
      /* storage can be off; the page still switches */
    }
  }
}
