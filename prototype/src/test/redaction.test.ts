import { describe, expect, it } from 'vitest';
import { isSecretKey, maskSecret, redact, redactObject } from '../lib/redaction';

describe('redaction des secrets', () => {
  it('reconnaît les clés sensibles', () => {
    expect(isSecretKey('apiKey')).toBe(true);
    expect(isSecretKey('authorization')).toBe(true);
    expect(isSecretKey('access_token')).toBe(true);
    expect(isSecretKey('title')).toBe(false);
  });

  it('masque la valeur affichée', () => {
    expect(maskSecret('sk-abcdef1234')).toBe('••••••••1234');
  });

  it('retire les secrets des chaînes de log', () => {
    expect(redact('clé sk-abcdef1234 utilisée', ['sk-abcdef1234'])).not.toContain('sk-abcdef1234');
    expect(redact('{"apiKey":"sk-secret-1234","model":"x"}')).not.toContain('sk-secret-1234');
  });

  it('redacte les objets', () => {
    const out = redactObject({ apiKey: 'secret', token: 'abc', title: 'Public' });
    expect(out.apiKey).toBe('[REDACTED]');
    expect(out.token).toBe('[REDACTED]');
    expect(out.title).toBe('Public');
  });
});
