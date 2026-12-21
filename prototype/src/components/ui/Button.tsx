import type { ButtonHTMLAttributes, ReactNode } from 'react';
import { Icon, type IconName } from './Icon';

type Variant = 'default' | 'primary' | 'danger' | 'ghost';

interface ButtonProps extends ButtonHTMLAttributes<HTMLButtonElement> {
  variant?: Variant;
  icon?: IconName;
  small?: boolean;
  loading?: boolean;
  children?: ReactNode;
}

export function Button({ variant = 'default', icon, small, loading, children, className = '', disabled, ...rest }: ButtonProps) {
  const variantClass = variant === 'primary' ? 'btn-primary' : variant === 'danger' ? 'btn-danger' : variant === 'ghost' ? 'btn-ghost' : '';
  return (
    <button
      type="button"
      className={`btn ${variantClass} ${small ? 'btn-sm' : ''} ${className}`}
      disabled={disabled || loading}
      {...rest}
    >
      {loading ? <span className="od-icon animate-spin" aria-hidden="true">◌</span> : icon ? <Icon name={icon} /> : null}
      {children}
    </button>
  );
}
