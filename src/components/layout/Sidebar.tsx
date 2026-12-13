import {
  BookOpen,
  Headphones,
  Home,
  Layers,
  PictureInPicture2,
  Settings,
  Users,
  WifiOff,
} from 'lucide-react';
import { memo, useMemo } from 'react';
import { extractServerHostLabel } from '../../domain/authDomain';
import { useUpdater } from '../../hooks/controllers/useAppUpdater';
import { usePlayerActions } from '../../hooks/controllers/usePlayerActions';
import { type ActiveNavTab, useAppStore } from '../../store/useAppStore';
import { CustomSelect } from '../common/CustomSelect';

const NAV_ITEMS: {
  id: ActiveNavTab;
  label: string;
  icon: React.ComponentType<{ className?: string }>;
}[] = [
  { id: 'home', label: 'Home', icon: Home },
  { id: 'library', label: 'Library', icon: BookOpen },
  { id: 'series', label: 'Series', icon: Layers },
  { id: 'authors', label: 'Authors', icon: Users },
];

export const Sidebar = memo(function Sidebar() {
  const activeTab = useAppStore((s) => s.activeTab);
  const subViewKind = useAppStore((s) => s.subView.kind);
  const setActiveTab = useAppStore((s) => s.setActiveTab);
  const libraries = useAppStore((s) => s.libraries);
  const activeLibraryId = useAppStore((s) => s.activeLibraryId);
  const selectLibrary = useAppStore((s) => s.selectLibrary);
  const serverUrl = useAppStore((s) => s.auth?.serverUrl);
  const offlineWarning = useAppStore((s) => s.auth?.offlineWarning);
  const overlayVisible = useAppStore((s) => s.overlayVisible);
  const { appVersion, availableUpdate } = useUpdater();

  const { toggleOverlay } = usePlayerActions();
  const hostLabel = extractServerHostLabel(serverUrl);

  const libraryOptions = useMemo(
    () => libraries.map((lib) => ({ value: lib.id, label: lib.name })),
    [libraries]
  );

  return (
    <aside className="w-[224px] shrink-0 bg-sidebar border-r border-border-subtle flex flex-col justify-between select-none">
      <div className="p-3.5 space-y-4">
        <div className="flex items-center gap-2.5 px-2 pt-0.5">
          <div className="w-8 h-8 rounded-lg bg-accent-soft border border-accent/30 flex items-center justify-center text-accent shrink-0">
            <Headphones className="w-4 h-4" />
          </div>
          <div className="min-w-0">
            <div className="text-sm font-bold tracking-tight text-primary truncate">ABSDesktop</div>
            <div className="text-[11px] text-muted truncate">Audiobooks</div>
          </div>
        </div>

        {libraries.length > 1 && activeLibraryId && (
          <div className="px-1">
            <CustomSelect
              ariaLabel="Select Audiobook Library"
              value={activeLibraryId}
              options={libraryOptions}
              onChange={(id) => void selectLibrary(id)}
              surface="card"
              size="sm"
            />
          </div>
        )}

        <nav className="space-y-1">
          <div className="px-2.5 pb-1 text-[11px] font-semibold uppercase tracking-wider text-muted">
            Browse
          </div>
          {NAV_ITEMS.map((item) => {
            const Icon = item.icon;
            const isActive = activeTab === item.id && subViewKind === 'none';
            return (
              <button
                key={item.id}
                type="button"
                onClick={() => setActiveTab(item.id)}
                className={`w-full flex items-center gap-2.5 px-2.5 py-2 rounded-xl text-xs font-semibold transition-colors ${
                  isActive
                    ? 'bg-accent-soft text-accent'
                    : 'text-secondary hover:bg-elevated hover:text-primary'
                }`}
              >
                <Icon className="w-4 h-4 shrink-0" />
                <span>{item.label}</span>
              </button>
            );
          })}
        </nav>
      </div>

      <div className="p-3.5 border-t border-border-subtle space-y-1.5">
        <button
          type="button"
          onClick={() => void toggleOverlay()}
          className={`w-full flex items-center justify-between px-2.5 py-2 rounded-xl text-xs font-semibold transition-colors ${
            overlayVisible
              ? 'bg-accent-soft text-accent'
              : 'text-secondary hover:bg-elevated hover:text-primary'
          }`}
        >
          <span className="flex items-center gap-2.5">
            <PictureInPicture2 className="w-4 h-4 shrink-0" />
            <span>Overlay HUD</span>
          </span>
          <span
            className={`text-[10px] px-1.5 py-0.5 rounded font-semibold ${
              overlayVisible ? 'bg-accent text-accent-fg' : 'bg-elevated text-muted'
            }`}
          >
            {overlayVisible ? 'ON' : 'OFF'}
          </span>
        </button>

        <button
          type="button"
          onClick={() => setActiveTab('settings')}
          className={`w-full flex items-center gap-2.5 px-2.5 py-2 rounded-xl text-xs font-semibold transition-colors ${
            activeTab === 'settings' && subViewKind === 'none'
              ? 'bg-accent-soft text-accent'
              : 'text-secondary hover:bg-elevated hover:text-primary'
          }`}
        >
          <Settings className="w-4 h-4 shrink-0" />
          <span>Settings</span>
        </button>

        <div className="mt-2 px-2.5 py-2 rounded-xl bg-card border border-border-subtle flex items-center gap-2 text-xs">
          {offlineWarning ? (
            <>
              <WifiOff className="w-3.5 h-3.5 text-amber-400 shrink-0" />
              <span className="truncate text-amber-400" title={offlineWarning}>
                Offline · Queuing syncs
              </span>
            </>
          ) : (
            <>
              <span className="w-2 h-2 rounded-full bg-emerald-400 shrink-0" />
              <span className="truncate text-muted" title={serverUrl}>
                {hostLabel}
              </span>
            </>
          )}
        </div>

        <button
          type="button"
          onClick={() => setActiveTab('settings')}
          title={
            availableUpdate
              ? `Update v${availableUpdate.version} available — open Settings`
              : 'Open Settings'
          }
          className="w-full flex items-center justify-center gap-1.5 pt-1 text-[10px] text-muted hover:text-secondary tabular-nums transition-colors"
        >
          <span>ABSDesktop v{appVersion}</span>
          {availableUpdate && (
            <span className="flex items-center gap-1 text-accent font-semibold">
              <span className="w-1.5 h-1.5 rounded-full bg-accent" />
              update
            </span>
          )}
        </button>
      </div>
    </aside>
  );
});
