import type { HTMLAttributes, ReactNode } from 'react';

interface CardProps extends HTMLAttributes<HTMLDivElement> {
  children: ReactNode;
  interactive?: boolean;
}

export function Card({ children, interactive, className = '', ...rest }: CardProps) {
  return <div className={`card ${interactive ? 'transition-transform duration-150 hover:-translate-y-0.5' : ''} ${className}`} {...rest}>{children}</div>;
}
