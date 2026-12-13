import {
  CheckCircle2,
  Download,
  Ghost,
  Keyboard,
  KeyRound,
  LogOut,
  Monitor,
  Moon,
  PictureInPicture2,
  RefreshCw,
  RotateCcw,
  ShieldCheck,
  Sliders,
  Sun,
} from 'lucide-react';
import { describeCredentialStore } from '../../domain/authDomain';
import { useUpdater } from '../../hooks/controllers/useAppUpdater';
import { usePlayerActions } from '../../hooks/controllers/usePlayerActions';
import { DEFAULT_SHORTCUTS } from '../../store/slices/defaults';
import { useAppStore } from '../../store/useAppStore';
import type { ProgressDisplayMode } from '../../types/abs';
import { CustomSelect, type SelectOption } from '../common/CustomSelect';
import { SliderBar } from '../common/SliderBar';

const SKIP_BACK_OPTIONS: readonly SelectOption<number>[] = [5, 10, 15, 20, 30, 45, 60].map(
  (sec) => ({
    value: sec,
    label: `-${sec} seconds`,
  })
);

const SKIP_FORWARD_OPTIONS: readonly SelectOption<number>[] = [10, 15, 20, 30, 45, 60, 90].map(
  (sec) => ({
    value: sec,
    label: `+${sec} seconds`,
  })
);

const SMART_REWIND_OPTIONS: readonly SelectOption<number>[] = [
  { value: 0, label: 'Off' },
  { value: 3, label: 'Up to 3 seconds' },
  { value: 5, label: 'Up to 5 seconds' },
  { value: 10, label: 'Up to 10 seconds' },
];

const PROGRESS_SCOPE_OPTIONS: readonly SelectOption<ProgressDisplayMode>[] = [
  { value: 'chapter', label: 'Current Chapter (when chapters exist)' },
  { value: 'book', label: 'Total Audiobook' },
];

export function SettingsView() {
  const settings = useAppStore((s) => s.settings);
  const auth = useAppStore((s) => s.auth);
  const overlayVisible = useAppStore((s) => s.overlayVisible);
  const patchSettings = useAppStore((s) => s.patchSettings);
  const resetOverlayPosition = useAppStore((s) => s.resetOverlayPosition);
  const logout = useAppStore((s) => s.logout);

  const { toggleOverlay } = usePlayerActions();
  const { appVersion, availableUpdate, manualCheckStatus, manualCheckError, checkForUpdates } =
    useUpdater();

  return (
    <div className="p-6 md:p-8 max-w-3xl mx-auto space-y-6">
      <div>
        <h1 className="text-xl font-bold tracking-tight text-primary">Settings</h1>
        <p className="text-xs text-muted mt-0.5">
          Configure server connection, playback intervals, appearance, hotkeys, and Overlay HUD
        </p>
      </div>

      <section className="rounded-2xl bg-card border border-border-subtle p-5 space-y-4">
        <div className="flex items-center justify-between gap-4">
          <div className="flex items-center gap-2.5">
            <ShieldCheck className="w-4 h-4 text-accent" />
            <h2 className="text-sm font-semibold text-primary">Server &amp; Account</h2>
          </div>

          <button
            type="button"
            onClick={() => void logout()}
            className="inline-flex items-center gap-1.5 px-3 py-1.5 rounded-xl bg-red-500/10 hover:bg-red-500/20 border border-red-500/30 text-xs font-semibold text-red-400 transition-colors"
          >
            <LogOut className="w-3.5 h-3.5" />
            <span>Sign Out</span>
          </button>
        </div>

        <div className="grid grid-cols-1 sm:grid-cols-3 gap-3 text-xs">
          <div className="p-3 rounded-xl bg-elevated border border-border-subtle">
            <div className="text-muted">Server URL</div>
            <div className="font-semibold text-primary truncate mt-1" title={auth?.serverUrl}>
              {auth?.serverUrl || settings.serverUrl || 'Not connected'}
            </div>
          </div>

          <div className="p-3 rounded-xl bg-elevated border border-border-subtle">
            <div className="text-muted">Account</div>
            <div className="font-semibold text-primary truncate mt-1">
              {auth?.user?.username ?? settings.username ?? 'Unknown'}
            </div>
          </div>

          <div className="p-3 rounded-xl bg-elevated border border-border-subtle">
            <div className="text-muted flex items-center gap-1">
              <KeyRound className="w-3 h-3" />
              <span>Credential Store</span>
            </div>
            <div className="font-semibold text-primary truncate mt-1">
              {describeCredentialStore(auth?.storageBackend, settings.authMode)}
            </div>
          </div>
        </div>
      </section>

      <section className="rounded-2xl bg-card border border-border-subtle p-5 space-y-4">
        <div className="flex items-center gap-2.5">
          {settings.theme === 'dark' ? (
            <Moon className="w-4 h-4 text-accent" />
          ) : (
            <Sun className="w-4 h-4 text-accent" />
          )}
          <h2 className="text-sm font-semibold text-primary">Appearance</h2>
        </div>

        <div className="flex items-center justify-between gap-4">
          <div>
            <div className="text-xs font-semibold text-primary">Cool Slate &amp; Indigo Theme</div>
            <div className="text-xs text-muted mt-0.5">
              Applies immediately across both the main desktop app and Overlay HUD
            </div>
          </div>

          <div className="inline-flex p-1 rounded-xl bg-elevated border border-border-subtle gap-1">
            <button
              type="button"
              onClick={() => void patchSettings({ theme: 'dark' })}
              className={`inline-flex items-center gap-1.5 px-3 py-1.5 rounded-lg text-xs font-semibold transition-colors ${
                settings.theme === 'dark'
                  ? 'bg-accent text-accent-fg shadow-sm'
                  : 'text-muted hover:text-primary'
              }`}
            >
              <Moon className="w-3.5 h-3.5" />
              <span>Dark</span>
            </button>
            <button
              type="button"
              onClick={() => void patchSettings({ theme: 'light' })}
              className={`inline-flex items-center gap-1.5 px-3 py-1.5 rounded-lg text-xs font-semibold transition-colors ${
                settings.theme === 'light'
                  ? 'bg-accent text-accent-fg shadow-sm'
                  : 'text-muted hover:text-primary'
              }`}
            >
              <Sun className="w-3.5 h-3.5" />
              <span>Light</span>
            </button>
          </div>
        </div>
      </section>

      <section className="rounded-2xl bg-card border border-border-subtle p-5 space-y-4">
        <div className="flex items-center gap-2.5">
          <Sliders className="w-4 h-4 text-accent" />
          <h2 className="text-sm font-semibold text-primary">Playback Controls</h2>
        </div>

        <div className="grid grid-cols-1 sm:grid-cols-2 gap-4">
          <div className="space-y-1.5">
            <label className="text-xs font-medium text-secondary">Skip Backward Interval</label>
            <CustomSelect
              ariaLabel="Skip Backward Interval"
              value={settings.skipBackSec}
              options={SKIP_BACK_OPTIONS}
              onChange={(skipBackSec) => void patchSettings({ skipBackSec })}
              surface="elevated"
              size="md"
            />
          </div>

          <div className="space-y-1.5">
            <label className="text-xs font-medium text-secondary">Skip Forward Interval</label>
            <CustomSelect
              ariaLabel="Skip Forward Interval"
              value={settings.skipForwardSec}
              options={SKIP_FORWARD_OPTIONS}
              onChange={(skipForwardSec) => void patchSettings({ skipForwardSec })}
              surface="elevated"
              size="md"
            />
          </div>

          <div className="space-y-1.5">
            <label className="text-xs font-medium text-secondary">
              Smart Rewind After Pause (&gt;30s)
            </label>
            <CustomSelect
              ariaLabel="Smart Rewind After Pause"
              value={settings.smartRewindSec}
              options={SMART_REWIND_OPTIONS}
              onChange={(smartRewindSec) => void patchSettings({ smartRewindSec })}
              surface="elevated"
              size="md"
            />
          </div>

          <div className="space-y-1.5">
            <label className="text-xs font-medium text-secondary">Progress Scrub Bar Scope</label>
            <CustomSelect
              ariaLabel="Progress Scrub Bar Scope"
              value={settings.progressMode}
              options={PROGRESS_SCOPE_OPTIONS}
              onChange={(progressMode) => void patchSettings({ progressMode })}
              surface="elevated"
              size="md"
            />
          </div>
        </div>
      </section>

      <section className="rounded-2xl bg-card border border-border-subtle p-5 space-y-4">
        <div className="flex items-center justify-between gap-3">
          <div className="flex items-center gap-2.5">
            <PictureInPicture2 className="w-4 h-4 text-accent" />
            <h2 className="text-sm font-semibold text-primary">Ultra-Minimal Overlay HUD</h2>
          </div>

          <div className="flex items-center gap-2">
            <button
              type="button"
              onClick={() => void toggleOverlay()}
              className="px-3 py-1.5 rounded-xl bg-accent-soft text-accent text-xs font-semibold hover:opacity-90 transition-opacity"
            >
              {overlayVisible ? 'Hide Overlay' : 'Show Overlay'}
            </button>
            <button
              type="button"
              onClick={() => void resetOverlayPosition()}
              className="inline-flex items-center gap-1.5 px-3 py-1.5 rounded-xl bg-elevated hover:bg-border-subtle border border-border-subtle text-xs font-medium text-secondary hover:text-primary transition-colors"
            >
              <RotateCcw className="w-3.5 h-3.5" />
              <span>Reset Position</span>
            </button>
          </div>
        </div>

        <div className="space-y-4 pt-1">
          <div className="space-y-1.5">
            <div className="flex items-center justify-between text-xs">
              <span className="font-medium text-secondary">Active / Hovered Opacity</span>
              <span className="font-semibold text-primary tabular-nums">
                {Math.round(settings.overlayOpacity * 100)}%
              </span>
            </div>
            <SliderBar
              ariaLabel="Active Overlay Opacity"
              min={0.5}
              max={1.0}
              step={0.02}
              value={settings.overlayOpacity}
              alwaysShowThumb
              onChange={(overlayOpacity) => void patchSettings({ overlayOpacity })}
            />
          </div>

          <div className="flex items-center justify-between gap-4 pt-1">
            <div>
              <div className="text-xs font-semibold text-primary">Dim overlay when unhovered</div>
              <div className="text-xs text-muted mt-0.5">
                Fades HUD softly while gaming or working until you move your cursor over it
              </div>
            </div>
            <input
              type="checkbox"
              checked={settings.overlayDimWhenInactive}
              onChange={(e) => void patchSettings({ overlayDimWhenInactive: e.target.checked })}
              className="w-4 h-4 accent-indigo-500 rounded cursor-pointer"
            />
          </div>

          {settings.overlayDimWhenInactive && (
            <div className="space-y-1.5">
              <div className="flex items-center justify-between text-xs">
                <span className="font-medium text-secondary">Idle (Unhovered) Opacity</span>
                <span className="font-semibold text-primary tabular-nums">
                  {Math.round(settings.overlayIdleOpacity * 100)}%
                </span>
              </div>
              <SliderBar
                ariaLabel="Idle Overlay Opacity"
                min={0.25}
                max={0.95}
                step={0.02}
                value={settings.overlayIdleOpacity}
                alwaysShowThumb
                onChange={(overlayIdleOpacity) => void patchSettings({ overlayIdleOpacity })}
              />
            </div>
          )}

          <div className="flex items-center justify-between gap-4 pt-2 border-t border-border-subtle">
            <div>
              <div className="text-xs font-semibold text-primary flex items-center gap-1.5">
                <Ghost className="w-3.5 h-3.5 text-accent" />
                <span>Click-Through (Ghost) Mode</span>
              </div>
              <div className="text-xs text-muted mt-0.5">
                Lets mouse clicks pass right through the Overlay HUD into games beneath it (toggle
                anytime via {settings.shortcutToggleGhost || 'Alt+Shift+G'} or system tray)
              </div>
            </div>
            <input
              type="checkbox"
              checked={settings.overlayClickThrough}
              onChange={(e) => void patchSettings({ overlayClickThrough: e.target.checked })}
              className="w-4 h-4 accent-indigo-500 rounded cursor-pointer"
            />
          </div>
        </div>
      </section>

      <section className="rounded-2xl bg-card border border-border-subtle p-5 space-y-4">
        <div className="flex items-center justify-between gap-3">
          <div className="flex items-center gap-2.5">
            <Keyboard className="w-4 h-4 text-accent" />
            <h2 className="text-sm font-semibold text-primary">Global Hotkeys</h2>
          </div>

          <div className="flex items-center gap-3">
            <button
              type="button"
              onClick={() => void patchSettings({ ...DEFAULT_SHORTCUTS })}
              className="inline-flex items-center gap-1.5 px-3 py-1.5 rounded-xl bg-elevated hover:bg-border-subtle border border-border-subtle text-xs font-medium text-secondary hover:text-primary transition-colors"
            >
              <RotateCcw className="w-3.5 h-3.5" />
              <span>Reset Defaults</span>
            </button>
            <input
              type="checkbox"
              aria-label="Enable Global Hotkeys"
              checked={settings.globalShortcutsEnabled}
              onChange={(e) => void patchSettings({ globalShortcutsEnabled: e.target.checked })}
              className="w-4 h-4 accent-indigo-500 rounded cursor-pointer"
            />
          </div>
        </div>

        <p className="text-xs text-muted">
          Control playback and the Overlay HUD globally while focused inside fullscreen games or
          other applications.
        </p>

        {settings.globalShortcutsEnabled && (
          <div className="grid grid-cols-1 sm:grid-cols-2 gap-3.5 text-xs">
            <div className="space-y-1">
              <label className="font-medium text-secondary">Toggle Overlay HUD</label>
              <input
                type="text"
                value={settings.shortcutToggleOverlay}
                onChange={(e) => void patchSettings({ shortcutToggleOverlay: e.target.value })}
                placeholder="Alt+Shift+O"
                className="w-full h-9 px-3 rounded-xl bg-elevated border border-border-subtle focus:border-accent text-xs font-mono text-primary outline-none"
              />
            </div>

            <div className="space-y-1">
              <label className="font-medium text-secondary">Toggle Click-Through Ghost Mode</label>
              <input
                type="text"
                value={settings.shortcutToggleGhost}
                onChange={(e) => void patchSettings({ shortcutToggleGhost: e.target.value })}
                placeholder="Alt+Shift+G"
                className="w-full h-9 px-3 rounded-xl bg-elevated border border-border-subtle focus:border-accent text-xs font-mono text-primary outline-none"
              />
            </div>

            <div className="space-y-1">
              <label className="font-medium text-secondary">Play / Pause</label>
              <input
                type="text"
                value={settings.shortcutPlayPause}
                onChange={(e) => void patchSettings({ shortcutPlayPause: e.target.value })}
                placeholder="Alt+Shift+Space"
                className="w-full h-9 px-3 rounded-xl bg-elevated border border-border-subtle focus:border-accent text-xs font-mono text-primary outline-none"
              />
            </div>

            <div className="space-y-1">
              <label className="font-medium text-secondary">Skip Backward / Forward</label>
              <div className="grid grid-cols-2 gap-2">
                <input
                  type="text"
                  value={settings.shortcutSkipBack}
                  onChange={(e) => void patchSettings({ shortcutSkipBack: e.target.value })}
                  placeholder="Alt+Shift+Left"
                  aria-label="Skip Backward Shortcut"
                  className="w-full h-9 px-2.5 rounded-xl bg-elevated border border-border-subtle focus:border-accent text-xs font-mono text-primary outline-none"
                />
                <input
                  type="text"
                  value={settings.shortcutSkipForward}
                  onChange={(e) => void patchSettings({ shortcutSkipForward: e.target.value })}
                  placeholder="Alt+Shift+Right"
                  aria-label="Skip Forward Shortcut"
                  className="w-full h-9 px-2.5 rounded-xl bg-elevated border border-border-subtle focus:border-accent text-xs font-mono text-primary outline-none"
                />
              </div>
            </div>
          </div>
        )}
      </section>

      <section className="rounded-2xl bg-card border border-border-subtle p-5 space-y-3">
        <div className="flex items-center gap-2.5">
          <Monitor className="w-4 h-4 text-accent" />
          <h2 className="text-sm font-semibold text-primary">Linux Desktop Integration</h2>
        </div>

        <div className="flex items-center justify-between gap-4">
          <div>
            <div className="text-xs font-semibold text-primary">
              Minimize to system tray when closing main window
            </div>
            <div className="text-xs text-muted mt-0.5">
              Keeps audio playback, MPRIS media keys, and global hotkeys running in the background
            </div>
          </div>
          <input
            type="checkbox"
            checked={settings.closeToTray}
            onChange={(e) => void patchSettings({ closeToTray: e.target.checked })}
            className="w-4 h-4 accent-indigo-500 rounded cursor-pointer"
          />
        </div>
      </section>

      <section className="rounded-2xl bg-card border border-border-subtle p-5 space-y-3">
        <div className="flex items-center justify-between gap-4">
          <div className="flex items-center gap-2.5">
            <Download className="w-4 h-4 text-accent" />
            <div>
              <h2 className="text-sm font-semibold text-primary">Application Updates</h2>
              <p className="text-xs text-muted mt-0.5 tabular-nums">
                Installed version: v{appVersion}
              </p>
            </div>
          </div>

          <button
            type="button"
            disabled={manualCheckStatus === 'checking'}
            onClick={() => void checkForUpdates()}
            className="inline-flex items-center gap-1.5 px-3 py-1.5 rounded-xl bg-elevated hover:bg-border-subtle border border-border-subtle text-xs font-semibold text-secondary hover:text-primary transition-colors disabled:opacity-60 disabled:cursor-wait"
          >
            <RefreshCw
              className={`w-3.5 h-3.5 ${manualCheckStatus === 'checking' ? 'animate-spin text-accent' : ''}`}
            />
            <span>{manualCheckStatus === 'checking' ? 'Checking…' : 'Check for Updates'}</span>
          </button>
        </div>

        {manualCheckStatus === 'up-to-date' && !availableUpdate && (
          <div className="flex items-center gap-1.5 text-xs text-emerald-400 font-medium">
            <CheckCircle2 className="w-3.5 h-3.5 shrink-0" />
            <span>ABSDesktop v{appVersion} is up to date.</span>
          </div>
        )}

        {availableUpdate && (
          <div className="text-xs text-accent font-medium">
            Update v{availableUpdate.version} is ready to install.
          </div>
        )}

        {manualCheckStatus === 'error' && manualCheckError && (
          <div className="text-xs text-amber-400">
            Could not check GitHub Releases: {manualCheckError}
          </div>
        )}

        <p className="text-[11px] text-muted leading-relaxed">
          ABSDesktop checks GitHub Releases automatically on startup. AppImage installations update
          and restart directly in-app; Arch Linux, Debian, and RPM installations upgrade through
          their package manager.
        </p>
      </section>
    </div>
  );
}
