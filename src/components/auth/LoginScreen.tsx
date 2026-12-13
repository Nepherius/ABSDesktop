import { AlertCircle, Headphones, KeyRound, Loader2, Server, UserCheck } from 'lucide-react';
import { useUpdater } from '../../hooks/controllers/useAppUpdater';
import { useLoginController } from '../../hooks/controllers/useLoginController';

export function LoginScreen() {
  const {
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
    insecureServer,
    submit,
  } = useLoginController();
  const { appVersion } = useUpdater();

  const handleSubmit = (e: React.FormEvent) => {
    e.preventDefault();
    void submit();
  };

  return (
    <div className="min-h-screen w-full bg-base text-primary flex items-center justify-center p-6">
      <div className="w-full max-w-md rounded-2xl bg-card border border-border-subtle shadow-2xl p-7">
        <div className="flex items-center gap-3 mb-6">
          <div className="w-11 h-11 rounded-xl bg-accent-soft border border-accent/30 flex items-center justify-center text-accent">
            <Headphones className="w-6 h-6" />
          </div>
          <div>
            <h1 className="text-lg font-bold tracking-tight text-primary">ABSDesktop</h1>
            <p className="text-xs text-muted">Connect to your Audiobookshelf server</p>
          </div>
        </div>

        <div className="grid grid-cols-2 gap-1 p-1 rounded-xl bg-elevated border border-border-subtle mb-5">
          <button
            type="button"
            onClick={() => setMode('password')}
            className={`flex items-center justify-center gap-2 py-2 rounded-lg text-xs font-semibold transition-colors ${
              mode === 'password'
                ? 'bg-card text-primary shadow-sm border border-border-subtle'
                : 'text-muted hover:text-secondary'
            }`}
          >
            <UserCheck className="w-3.5 h-3.5" />
            <span>Username &amp; Password</span>
          </button>
          <button
            type="button"
            onClick={() => setMode('api_key')}
            className={`flex items-center justify-center gap-2 py-2 rounded-lg text-xs font-semibold transition-colors ${
              mode === 'api_key'
                ? 'bg-card text-primary shadow-sm border border-border-subtle'
                : 'text-muted hover:text-secondary'
            }`}
          >
            <KeyRound className="w-3.5 h-3.5" />
            <span>API Key</span>
          </button>
        </div>

        {error && (
          <div className="mb-4 rounded-xl bg-red-500/10 border border-red-500/30 p-3 flex items-start gap-2.5 text-xs text-red-400">
            <AlertCircle className="w-4 h-4 shrink-0 mt-0.5" />
            <span className="leading-relaxed break-words">{error}</span>
          </div>
        )}

        <form onSubmit={handleSubmit} className="space-y-4">
          <div>
            <label className="block text-xs font-medium text-secondary mb-1.5">Server URL</label>
            <div className="relative">
              <Server className="w-4 h-4 text-muted absolute left-3 top-1/2 -translate-y-1/2" />
              <input
                type="text"
                required
                placeholder="https://abs.example.com or http://192.168.1.50:13378"
                value={serverUrl}
                onChange={(e) => setServerUrl(e.target.value)}
                className="w-full pl-9 pr-3 py-2.5 rounded-xl bg-elevated border border-border-subtle focus:border-accent text-sm text-primary placeholder:text-muted/60 outline-none transition-colors"
              />
            </div>
            {insecureServer && (
              <p
                role="alert"
                className="text-[11px] text-amber-400 mt-1.5 leading-relaxed flex items-start gap-1.5"
              >
                <AlertCircle className="w-3.5 h-3.5 shrink-0 mt-px" />
                This is an unencrypted http:// address outside your local network. Your password and
                session token could be read or altered in transit — use https:// if possible.
              </p>
            )}
          </div>

          {mode === 'password' ? (
            <>
              <div>
                <label className="block text-xs font-medium text-secondary mb-1.5">Username</label>
                <input
                  type="text"
                  required
                  autoComplete="username"
                  placeholder="Enter username"
                  value={username}
                  onChange={(e) => setUsername(e.target.value)}
                  className="w-full px-3.5 py-2.5 rounded-xl bg-elevated border border-border-subtle focus:border-accent text-sm text-primary placeholder:text-muted/60 outline-none transition-colors"
                />
              </div>

              <div>
                <label className="block text-xs font-medium text-secondary mb-1.5">Password</label>
                <input
                  type="password"
                  autoComplete="current-password"
                  placeholder="Enter password"
                  value={password}
                  onChange={(e) => setPassword(e.target.value)}
                  className="w-full px-3.5 py-2.5 rounded-xl bg-elevated border border-border-subtle focus:border-accent text-sm text-primary placeholder:text-muted/60 outline-none transition-colors"
                />
              </div>
            </>
          ) : (
            <div>
              <label className="block text-xs font-medium text-secondary mb-1.5">
                Audiobookshelf API Key
              </label>
              <input
                type="password"
                required
                placeholder="Paste API key from ABS Settings -> API Keys"
                value={apiKey}
                onChange={(e) => setApiKey(e.target.value)}
                className="w-full px-3.5 py-2.5 rounded-xl bg-elevated border border-border-subtle focus:border-accent text-sm text-primary placeholder:text-muted/60 outline-none transition-colors font-mono"
              />
              <p className="text-[11px] text-muted mt-1.5 leading-relaxed">
                Stored securely in your Linux OS Keyring (Secret Service / KWallet).
              </p>
            </div>
          )}

          <button
            type="submit"
            disabled={submitting}
            className="w-full mt-2 py-2.5 px-4 rounded-xl bg-accent hover:bg-accent-hover disabled:opacity-60 text-accent-fg font-semibold text-sm flex items-center justify-center gap-2 transition-colors shadow-sm"
          >
            {submitting ? (
              <>
                <Loader2 className="w-4 h-4 animate-spin" />
                <span>Connecting…</span>
              </>
            ) : (
              <span>Connect Server</span>
            )}
          </button>
        </form>

        <p className="mt-5 text-center text-[10px] text-muted tabular-nums">
          ABSDesktop v{appVersion}
        </p>
      </div>
    </div>
  );
}
