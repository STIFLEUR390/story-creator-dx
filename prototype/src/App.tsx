import { useEffect, useState } from 'react';
import { Route, Routes } from 'react-router-dom';
import { AppShell } from './components/AppShell';
import { Modal } from './components/ui/Modal';
import { DashboardPage } from './features/dashboard/DashboardPage';
import { WizardPage } from './features/wizard/WizardPage';
import { StudioPage } from './features/studio/StudioPage';
import { SettingsPage } from './features/settings/SettingsPage';
import { useAppStore } from './store/useAppStore';
import { redact, redactObject } from './lib/redaction';

function DebugPanel() {
  const [open, setOpen] = useState(false);
  const settings = useAppStore((s) => s.settings);
  const jobs = useAppStore((s) => s.jobs);
  useEffect(() => {
    const onKey = (event: KeyboardEvent): void => {
      if ((event.ctrlKey || event.metaKey) && event.key.toLowerCase() === 'd') {
        event.preventDefault();
        setOpen((value) => !value);
      }
    };
    window.addEventListener('keydown', onKey);
    return () => window.removeEventListener('keydown', onKey);
  }, []);
  if (!import.meta.env.DEV) return null;
  return (
    <Modal open={open} onClose={() => setOpen(false)} title="Debug (développement)" description="Les valeurs sensibles sont systématiquement masquées.">
      <p className="section-title">Réglages (redactés)</p>
      <pre className="max-h-56 overflow-auto rounded bg-[var(--bg)] p-3 text-[11px]">{JSON.stringify(redactObject(settings), null, 2)}</pre>
      <p className="section-title mt-4">Logs de jobs (redactés)</p>
      <pre className="max-h-56 overflow-auto rounded bg-[var(--bg)] p-3 text-[11px]">{redact(jobs.flatMap((j) => j.logs.map((l) => l.message)).join('\n')) || 'Aucun log'}</pre>
    </Modal>
  );
}

export default function App() {
  const hydrated = useAppStore((s) => s.hydrated);
  const hydrate = useAppStore((s) => s.hydrate);

  useEffect(() => { void hydrate(); }, [hydrate]);

  if (!hydrated) {
    return (
      <div className="grid min-h-screen place-items-center bg-[var(--bg)] text-[var(--text)]">
        <div className="text-center"><span className="mx-auto mb-4 block h-8 w-8 animate-spin rounded-full border-2 border-[var(--border)] border-t-[var(--accent)]" /><p className="muted text-sm">Ouverture du stockage local…</p></div>
      </div>
    );
  }

  return (
    <>
      <Routes>
        <Route element={<AppShell />}>
          <Route path="/" element={<DashboardPage />} />
          <Route path="/wizard" element={<WizardPage />} />
          <Route path="/studio" element={<StudioPage />} />
          <Route path="/settings" element={<SettingsPage />} />
          <Route path="*" element={<DashboardPage />} />
        </Route>
      </Routes>
      <DebugPanel />
    </>
  );
}
