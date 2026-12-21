const SECRET_KEYS = ['apikey', 'password', 'secret', 'token', 'authorization', 'api_key', 'accesstoken'];

export function isSecretKey(key: string): boolean {
  const normalized = key.toLowerCase().replace(/[\s_-]/g, '');
  return SECRET_KEYS.some((k) => normalized.includes(k));
}

export function maskSecret(value: string): string {
  if (!value) return '••••••••';
  const visible = value.slice(-4);
  return `••••••••${visible}`;
}

/** Retire toute valeur de secret d'une chaîne de log, même si elle y est collée. */
export function redact(text: string, secrets: Iterable<string> = []): string {
  let out = text;
  for (const secret of secrets) {
    if (secret && secret.length >= 4) out = out.split(secret).join('[REDACTED]');
  }
  for (const key of SECRET_KEYS) {
    const pattern = new RegExp(`("?${key}"?\\s*[:=]\\s*"?)([^"\\s,}]+)("?)`, 'gi');
    out = out.replace(pattern, '$1[REDACTED]$3');
  }
  return out;
}

export function redactObject<T extends Record<string, unknown>>(input: T): Record<string, unknown> {
  const out: Record<string, unknown> = {};
  for (const [key, value] of Object.entries(input)) {
    out[key] = isSecretKey(key) ? '[REDACTED]' : value;
  }
  return out;
}
