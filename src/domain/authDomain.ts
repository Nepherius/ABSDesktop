import type { AuthMode } from '../types/abs';

export function normalizeServerInput(rawUrl: string): string {
  const trimmed = rawUrl.trim().replace(/\/+$/, '');
  if (!trimmed) return '';
  if (!trimmed.startsWith('http://') && !trimmed.startsWith('https://')) {
    return `https://${trimmed}`;
  }
  return trimmed;
}

/**
 * True when credentials would travel unencrypted over a network someone else could observe:
 * plain http:// to anything other than loopback or a private (RFC 1918 / link-local / .local) host.
 */
export function isInsecureRemoteServer(rawUrl: string): boolean {
  const normalized = normalizeServerInput(rawUrl);
  if (!normalized.startsWith('http://')) return false;
  let host: string;
  try {
    host = new URL(normalized).hostname.toLowerCase();
  } catch {
    return false;
  }
  if (host === 'localhost' || host === '[::1]' || host.endsWith('.local')) return false;
  const v4 = host.match(/^(\d+)\.(\d+)\.\d+\.\d+$/);
  if (v4) {
    const [a, b] = [Number(v4[1]), Number(v4[2])];
    if (a === 10 || a === 127) return false;
    if (a === 192 && b === 168) return false;
    if (a === 172 && b >= 16 && b <= 31) return false;
    if (a === 169 && b === 254) return false;
  }
  return true;
}

export function extractServerHostLabel(serverUrl: string | null | undefined): string {
  if (!serverUrl) return 'Connected';
  try {
    return new URL(serverUrl).host || serverUrl;
  } catch {
    return serverUrl;
  }
}

export function describeCredentialStore(
  storageBackend: string | undefined,
  authMode: AuthMode
): string {
  const storeName = storageBackend === 'keyring' ? 'Linux OS Keyring' : 'Local 0600 Fallback';
  const modeName = authMode === 'api_key' ? 'API Key' : 'JWT Auto-Refresh';
  return `${storeName} · ${modeName}`;
}
