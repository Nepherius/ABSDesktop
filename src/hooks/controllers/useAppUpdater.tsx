import {
  createContext,
  useCallback,
  useContext,
  useEffect,
  useMemo,
  useRef,
  useState,
  type ReactNode,
} from 'react';
import packageJson from '../../../package.json';
import { getBackendGateway } from '../../services/backendGateway';
import {
  defaultUpdaterGateway,
  type PendingAppUpdate,
  type UpdaterGateway,
} from '../../services/updaterGateway';
import { useAppStore } from '../../store/useAppStore';

export type UpdateInstallStatus = 'prompt' | 'downloading' | 'installing' | 'error';
export type ManualUpdateCheckStatus = 'idle' | 'checking' | 'up-to-date' | 'available' | 'error';

export interface UpdaterContextValue {
  readonly appVersion: string;
  readonly isSupported: boolean;
  readonly availableUpdate: PendingAppUpdate | null;
  readonly updateStatus: UpdateInstallStatus;
  readonly updateProgress: number | null;
  readonly updateError?: string;
  readonly manualCheckStatus: ManualUpdateCheckStatus;
  readonly manualCheckError?: string;
  checkForUpdates(): Promise<void>;
  installUpdate(): Promise<void>;
  dismissUpdate(): void;
}

const UpdaterContext = createContext<UpdaterContextValue | null>(null);

interface UpdaterProviderProps {
  readonly children: ReactNode;
  readonly gateway?: UpdaterGateway;
  readonly bootstrapped?: boolean;
}

export function UpdaterProvider({
  children,
  gateway = defaultUpdaterGateway,
  bootstrapped: bootstrappedOverride,
}: UpdaterProviderProps) {
  const storeBootstrapped = useAppStore((s) => s.bootstrapped);
  const bootstrapped = bootstrappedOverride ?? storeBootstrapped;

  const isSupported = gateway.isSupported();
  const [appVersion, setAppVersion] = useState<string>(packageJson.version);
  const [availableUpdate, setAvailableUpdate] = useState<PendingAppUpdate | null>(null);
  const [updateStatus, setUpdateStatus] = useState<UpdateInstallStatus>('prompt');
  const [updateProgress, setUpdateProgress] = useState<number | null>(null);
  const [updateError, setUpdateError] = useState<string>();
  const [manualCheckStatus, setManualCheckStatus] = useState<ManualUpdateCheckStatus>('idle');
  const [manualCheckError, setManualCheckError] = useState<string>();

  const activeUpdateRef = useRef<PendingAppUpdate | null>(null);
  const checkSeqRef = useRef(0);

  const replaceAvailableUpdate = useCallback((nextUpdate: PendingAppUpdate | null) => {
    const prev = activeUpdateRef.current;
    if (prev && prev !== nextUpdate) {
      void prev.close();
    }
    activeUpdateRef.current = nextUpdate;
    setAvailableUpdate(nextUpdate);
  }, []);

  useEffect(() => {
    let mounted = true;
    void gateway.getAppVersion().then((ver) => {
      if (mounted) {
        setAppVersion(ver);
      }
    });
    return () => {
      mounted = false;
    };
  }, [gateway]);

  // Clean up any native Tauri Update handle when unmounting
  useEffect(() => {
    return () => {
      const current = activeUpdateRef.current;
      activeUpdateRef.current = null;
      if (current) {
        void current.close();
      }
    };
  }, []);

  // Non-blocking startup check against GitHub Releases once app bootstrap finishes
  useEffect(() => {
    if (!bootstrapped || !isSupported) {
      return;
    }

    let cancelled = false;
    const seq = ++checkSeqRef.current;

    void gateway
      .checkForUpdate(15_000)
      .then((update) => {
        if (cancelled || seq !== checkSeqRef.current) {
          void update?.close();
          return;
        }
        if (update) {
          replaceAvailableUpdate(update);
          setUpdateStatus('prompt');
          setUpdateProgress(null);
          setUpdateError(undefined);
          setManualCheckStatus('available');
        }
      })
      .catch((err: unknown) => {
        console.warn('[Updater] Startup update check failed:', err);
      });

    return () => {
      cancelled = true;
    };
  }, [bootstrapped, gateway, isSupported, replaceAvailableUpdate]);

  const checkForUpdates = useCallback(async () => {
    if (!isSupported) {
      setManualCheckStatus('error');
      setManualCheckError('In-app update checks are only available in the desktop runtime.');
      return;
    }
    if (updateStatus === 'downloading' || updateStatus === 'installing') {
      return;
    }

    const seq = ++checkSeqRef.current;
    setManualCheckStatus('checking');
    setManualCheckError(undefined);

    try {
      const update = await gateway.checkForUpdate(15_000);
      if (seq !== checkSeqRef.current) {
        void update?.close();
        return;
      }

      if (update) {
        replaceAvailableUpdate(update);
        setUpdateStatus('prompt');
        setUpdateProgress(null);
        setUpdateError(undefined);
        setManualCheckStatus('available');
      } else {
        setManualCheckStatus('up-to-date');
      }
    } catch (err) {
      if (seq !== checkSeqRef.current) {
        return;
      }
      const message = err instanceof Error ? err.message : String(err);
      console.warn('[Updater] Manual update check failed:', message);
      setManualCheckError(message);
      setManualCheckStatus('error');
    }
  }, [gateway, isSupported, replaceAvailableUpdate, updateStatus]);

  const dismissUpdate = useCallback(() => {
    if (updateStatus === 'downloading' || updateStatus === 'installing') {
      return;
    }
    replaceAvailableUpdate(null);
    setUpdateStatus('prompt');
    setUpdateProgress(null);
    setUpdateError(undefined);
  }, [replaceAvailableUpdate, updateStatus]);

  const installUpdate = useCallback(async () => {
    const targetUpdate = activeUpdateRef.current;
    if (!targetUpdate) {
      return;
    }

    setUpdateStatus('downloading');
    setUpdateProgress(null);
    setUpdateError(undefined);

    let downloaded = 0;
    let contentLength: number | undefined;

    try {
      await targetUpdate.downloadAndInstall((event) => {
        if (event.kind === 'started') {
          contentLength = event.contentLength;
          setUpdateProgress(contentLength ? 0 : null);
        } else if (event.kind === 'progress') {
          downloaded += event.chunkLength;
          if (contentLength && contentLength > 0) {
            setUpdateProgress(Math.min(100, Math.round((downloaded / contentLength) * 100)));
          }
        } else {
          setUpdateProgress(100);
          setUpdateStatus('installing');
        }
      });

      setUpdateStatus('installing');

      // Close the ABS session (flushing the exact position) and stop libmpv before relaunching
      try {
        await getBackendGateway().prepareForRelaunch();
      } catch (shutdownErr) {
        console.warn('[Updater] Pre-relaunch shutdown failed:', shutdownErr);
      }

      await gateway.relaunchApp();
    } catch (err) {
      console.error('[Updater] Update installation failed:', err);
      setUpdateError(err instanceof Error ? err.message : String(err));
      setUpdateStatus('error');
    }
  }, [gateway]);

  const value = useMemo<UpdaterContextValue>(
    () => ({
      appVersion,
      isSupported,
      availableUpdate,
      updateStatus,
      updateProgress,
      updateError,
      manualCheckStatus,
      manualCheckError,
      checkForUpdates,
      installUpdate,
      dismissUpdate,
    }),
    [
      appVersion,
      availableUpdate,
      checkForUpdates,
      dismissUpdate,
      installUpdate,
      isSupported,
      manualCheckError,
      manualCheckStatus,
      updateError,
      updateProgress,
      updateStatus,
    ]
  );

  return <UpdaterContext.Provider value={value}>{children}</UpdaterContext.Provider>;
}

export function useUpdater(): UpdaterContextValue {
  const ctx = useContext(UpdaterContext);
  if (!ctx) {
    throw new Error('useUpdater must be used inside <UpdaterProvider>');
  }
  return ctx;
}
