import { useCallback, useState } from 'react';
import { isInsecureRemoteServer, normalizeServerInput } from '../../domain/authDomain';
import { getBackendGateway } from '../../services/backendGateway';
import { useAppStore } from '../../store/useAppStore';

export function useLoginController() {
  const initialServerUrl = useAppStore((s) => s.settings.serverUrl);
  const initialUsername = useAppStore((s) => s.settings.username);
  const setAuthStatus = useAppStore((s) => s.setAuthStatus);

  const [mode, setModeState] = useState<'password' | 'api_key'>('password');
  const [serverUrl, setServerUrl] = useState(initialServerUrl || '');
  const [username, setUsername] = useState(initialUsername || '');
  const [password, setPassword] = useState('');
  const [apiKey, setApiKey] = useState('');
  const [submitting, setSubmitting] = useState(false);
  const [error, setError] = useState<string | null>(null);

  const setMode = useCallback((nextMode: 'password' | 'api_key') => {
    setModeState(nextMode);
    setError(null);
  }, []);

  const submit = useCallback(async () => {
    setError(null);
    setSubmitting(true);
    try {
      const normalizedUrl = normalizeServerInput(serverUrl);
      const gateway = getBackendGateway();
      const status =
        mode === 'password'
          ? await gateway.loginWithPassword(normalizedUrl, username, password)
          : await gateway.loginWithApiKey(normalizedUrl, apiKey);
      await setAuthStatus(status);
    } catch (err) {
      setError(err instanceof Error ? err.message : String(err));
    } finally {
      setSubmitting(false);
    }
  }, [apiKey, mode, password, serverUrl, setAuthStatus, username]);

  return {
    mode,
    setMode,
    serverUrl,
    setServerUrl,
    username,
    setUsername,
    password,
    setPassword,
    apiKey,
    setApiKey,
    submitting,
    error,
    insecureServer: isInsecureRemoteServer(serverUrl),
    submit,
  };
}
