import { useEffect, useRef, type ReactNode } from 'react';
import { Button } from './Button';
import { Icon } from './Icon';

interface ModalProps {
  open: boolean;
  onClose: () => void;
  title: string;
  description?: string;
  children?: ReactNode;
  footer?: ReactNode;
}

export function Modal({ open, onClose, title, description, children, footer }: ModalProps) {
  const ref = useRef<HTMLDialogElement>(null);
  const restoreRef = useRef<HTMLElement | null>(null);

  useEffect(() => {
    const dialog = ref.current;
    if (!dialog) return;
    if (open && !dialog.open) {
      restoreRef.current = document.activeElement as HTMLElement | null;
      dialog.showModal();
      window.requestAnimationFrame(() => {
        dialog.querySelector<HTMLElement>('[data-autofocus], button, input, textarea, select')?.focus();
      });
    } else if (!open && dialog.open) {
      dialog.close();
      restoreRef.current?.focus?.();
    }
  }, [open]);

  useEffect(() => {
    const dialog = ref.current;
    if (!dialog) return;
    const onCancel = (event: Event) => { event.preventDefault(); onClose(); };
    dialog.addEventListener('cancel', onCancel);
    return () => dialog.removeEventListener('cancel', onCancel);
  }, [onClose]);

  return (
    <dialog
      ref={ref}
      className="modal"
      aria-labelledby="modal-title"
      onClick={(event) => { if (event.target === ref.current) onClose(); }}
    >
      <div className="modal-inner">
        <div className="mb-4 flex items-start justify-between gap-4">
          <div>
            <h2 id="modal-title">{title}</h2>
            {description && <p className="muted mt-1 text-sm">{description}</p>}
          </div>
          <Button variant="ghost" small icon="x" aria-label="Fermer" onClick={onClose} />
        </div>
        <div className="max-h-[65vh] overflow-y-auto scroll-thin">{children}</div>
        {footer && <div className="mt-5 flex flex-wrap justify-end gap-2">{footer}</div>}
      </div>
      <span className="sr-only"><Icon name="info" /></span>
    </dialog>
  );
}
