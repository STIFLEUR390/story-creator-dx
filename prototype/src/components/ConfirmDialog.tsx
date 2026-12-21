import type { ReactNode } from 'react';
import { Modal } from './ui/Modal';
import { Button } from './ui/Button';

interface ConfirmDialogProps {
  open: boolean;
  title: string;
  description?: string;
  confirmLabel?: string;
  danger?: boolean;
  onConfirm: () => void;
  onCancel: () => void;
  children?: ReactNode;
}

export function ConfirmDialog({ open, title, description, confirmLabel = 'Confirmer', danger, onConfirm, onCancel, children }: ConfirmDialogProps) {
  return (
    <Modal
      open={open}
      onClose={onCancel}
      title={title}
      description={description}
      footer={<>
        <Button variant="ghost" onClick={onCancel}>Annuler</Button>
        <Button variant={danger ? 'danger' : 'primary'} data-autofocus onClick={onConfirm}>{confirmLabel}</Button>
      </>}
    >
      {children}
    </Modal>
  );
}
