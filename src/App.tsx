import { Loader2 } from 'lucide-react';
import { HashRouter, Route, Routes } from 'react-router-dom';
import { LoginScreen } from './components/auth/LoginScreen';
import { UpdateModal } from './components/common/UpdateModal';
import { AppShell } from './components/layout/AppShell';
import { OverlayWindow } from './components/overlay/OverlayWindow';
import { UpdaterProvider, useUpdater } from './hooks/controllers/useAppUpdater';
import { useTauriEventBridge } from './hooks/useTauriEventBridge';
import { useAppStore } from './store/useAppStore';

function UpdateModalHost() {
  const {
    availableUpdate,
    updateStatus,
    updateProgress,
    updateError,
    installUpdate,
    dismissUpdate,
  } = useUpdater();
  const hasActivePlayback = useAppStore((s) => s.playback.status === 'playing');

  if (!availableUpdate) {
    return null;
  }

  return (
    <UpdateModal
      currentVersion={availableUpdate.currentVersion}
      version={availableUpdate.version}
      notes={availableUpdate.body}
      hasActivePlayback={hasActivePlayback}
      status={updateStatus}
      progress={updateProgress}
      error={updateError}
      onInstall={() => void installUpdate()}
      onClose={dismissUpdate}
    />
  );
}

function MainDesktopWindow() {
  useTauriEventBridge(true);

  const bootstrapped = useAppStore((s) => s.bootstrapped);
  const auth = useAppStore((s) => s.auth);

  if (!bootstrapped) {
    return (
      <div className="h-screen w-full bg-base text-muted flex items-center justify-center gap-2 text-sm">
        <Loader2 className="w-4 h-4 animate-spin text-accent" />
        <span>Starting ABSDesktop…</span>
      </div>
    );
  }

  return (
    <UpdaterProvider>
      <UpdateModalHost />
      {auth?.authenticated ? <AppShell /> : <LoginScreen />}
    </UpdaterProvider>
  );
}

export function App() {
  return (
    <HashRouter>
      <Routes>
        <Route path="/overlay" element={<OverlayWindow />} />
        <Route path="/*" element={<MainDesktopWindow />} />
      </Routes>
    </HashRouter>
  );
}

export default App;
