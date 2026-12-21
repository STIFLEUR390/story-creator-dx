import { Icon } from './Icon';

interface StepperProps {
  steps: string[];
  current: number;
  onSelect: (index: number) => void;
}

export function Stepper({ steps, current, onSelect }: StepperProps) {
  return (
    <ol className="flex flex-wrap gap-2" aria-label="Étapes de création">
      {steps.map((label, index) => {
        const state = index === current ? 'current' : index < current ? 'done' : 'todo';
        return (
          <li key={label}>
            <button
              type="button"
              className={`flex items-center gap-2 rounded-lg border px-3 py-2 text-xs font-semibold transition-colors ${state === 'current' ? 'border-[var(--accent)] bg-[color-mix(in_srgb,var(--accent)_14%,transparent)] text-[var(--accent)]' : state === 'done' ? 'border-[var(--border)] bg-[var(--surface-2)] text-[var(--text)]' : 'border-transparent text-[var(--muted)]'}`}
              aria-current={state === 'current' ? 'step' : undefined}
              onClick={() => onSelect(index)}
            >
              <span className="grid h-5 w-5 place-items-center rounded-full border border-current text-[10px]">
                {state === 'done' ? <Icon name="check" /> : index + 1}
              </span>
              <span>{label}</span>
            </button>
          </li>
        );
      })}
    </ol>
  );
}
