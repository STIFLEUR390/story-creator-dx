import { useEffect } from 'react';
import { NavLink, Outlet, useLocation } from 'react-router-dom';
import { useAppStore } from '../store/useAppStore';
import { Icon, type IconName } from './ui/Icon';
import { ToastHost } from './ui/Toast';
import { platform } from '../lib/platform';

const nav: { to: string; label: string; icon: IconName }[] = [
  { to: '/', label: 'Projets', icon: 'grid' },
  { to: '/wizard', label: 'Assistant', icon: 'sparkles' },
  { to: '/studio', label: 'Atelier', icon: 'film' },
  { to: '/settings', label: 'Réglages', icon: 'settings' },
];

export function AppShell() {
  const theme = useAppStore((s) => s.theme);
  const updateSetting = useAppStore((s) => s.updateSetting);
  const projects = useAppStore((s) => s.projects);
  const currentProjectId = useAppStore((s) => s.currentProjectId);
  const location = useLocation();
  const currentProject = projects.find((p) => p.id === currentProjectId);

  useEffect(() => {
    const apply = (): void => {
      const resolved = theme === 'system' ? (window.matchMedia('(prefers-color-scheme: light)').matches ? 'light' : 'dark') : theme;
      document.documentElement.dataset.theme = resolved;
    };
    apply();
    const media = window.matchMedia('(prefers-color-scheme: light)');
    media.addEventListener('change', apply);
    return () => media.removeEventListener('change', apply);
  }, [theme]);

  const cycleTheme = (): void => {
    const order = ['dark', 'light', 'system'] as const;
    const next = order[(order.indexOf(theme) + 1) % order.length] ?? 'dark';
    updateSetting('theme', next);
  };

  return (
    <div className="min-h-screen">
      <a href="#main-content" className="sr-only focus:not-sr-only focus:absolute focus:left-4 focus:top-4 focus:z-[110] focus:rounded focus:bg-[var(--accent)] focus:px-3 focus:py-2 focus:text-[var(--accent-ink)]">Aller au contenu</a>
      <aside className="fixed inset-y-0 left-0 z-30 hidden w-[232px] flex-col border-r border-[var(--border)] bg-[var(--bg-soft)] p-4 lg:flex">
        <div className="mb-8 flex items-center gap-3 px-2">
          <span className="grid h-9 w-9 place-items-center rounded-lg bg-[var(--accent)] text-[var(--accent-ink)]"><Icon name="film" /></span>
          <div>
            <strong className="block leading-tight">Story Creator</strong>
            <span className="muted block text-[11px]">Studio de récits verticaux</span>
          </div>
        </div>
        <nav aria-label="Navigation principale" className="flex flex-col gap-1">
          {nav.map((item) => (
            <NavLink key={item.to} to={item.to} className={({ isActive }) => `flex items-center gap-3 rounded-lg px-3 py-2.5 text-sm font-medium transition-colors ${isActive ? 'bg-[color-mix(in_srgb,var(--accent)_14%,transparent)] text-[var(--accent)]' : 'text-[var(--text-soft)] hover:bg-[var(--surface)] hover:text-[var(--text)]'}`} end={item.to === '/'}>
              <Icon name={item.icon} /> {item.label}
            </NavLink>
          ))}
        </nav>
        <div className="mt-auto space-y-2">
          {currentProject && (
            <div className="rounded-lg border border-[var(--border)] bg-[var(--surface)] p-3">
              <span className="muted block text-[11px]">Projet actif</span>
              <span className="block truncate text-sm font-semibold">{currentProject.title}</span>
            </div>
          )}
          <div className="flex items-center justify-between gap-2 px-2 text-xs text-[var(--muted)]">
            <span>{platform.isDesktop ? 'Mode desktop' : 'Mode web · local-first'}</span>
            <span className="h-2 w-2 rounded-full bg-[var(--ok)]" title="Stockage local actif" />
          </div>
        </div>
      </aside>

      <header className="sticky top-0 z-20 flex h-14 items-center gap-3 border-b border-[var(--border)] bg-[var(--bg-soft)]/95 px-4 backdrop-blur lg:ml-[232px]">
        <div className="flex items-center gap-2 lg:hidden">
          <span className="grid h-8 w-8 place-items-center rounded-lg bg-[var(--accent)] text-[var(--accent-ink)]"><Icon name="film" /></span>
          <strong>Story Creator</strong>
        </div>
        <span className="muted hidden text-sm capitalize sm:block">{nav.find((n) => n.to === location.pathname)?.label ?? 'Story Creator'}</span>
        <div className="ml-auto flex items-center gap-2">
          <span className="hidden text-xs text-[var(--muted)] sm:inline">Aucun compte · aucune donnée envoyée</span>
          <button type="button" className="btn btn-icon" onClick={cycleTheme} aria-label={`Thème : ${theme}. Changer`} title="Changer de thème">
            <Icon name={theme === 'light' ? 'sun' : theme === 'system' ? 'monitor' : 'moon'} />
          </button>
        </div>
      </header>

      <main id="main-content" className="min-h-[calc(100vh-56px)] px-4 pb-24 pt-6 lg:ml-[232px] lg:px-8 lg:pb-10">
        <Outlet />
      </main>

      <nav aria-label="Navigation mobile" className="fixed inset-x-0 bottom-0 z-30 flex border-t border-[var(--border)] bg-[var(--bg-soft)] px-2 pb-[env(safe-area-inset-bottom)] lg:hidden">
        {nav.map((item) => (
          <NavLink key={item.to} to={item.to} end={item.to === '/'} className={({ isActive }) => `flex flex-1 flex-col items-center gap-0.5 py-2 text-[10px] ${isActive ? 'text-[var(--accent)]' : 'text-[var(--muted)]'}`}>
            <Icon name={item.icon} size={20} />{item.label}
          </NavLink>
        ))}
      </nav>
      <ToastHost />
    </div>
  );
}
