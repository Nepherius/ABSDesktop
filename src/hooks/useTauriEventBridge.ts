import { listen } from '@tauri-apps/api/event';
import { useEffect } from 'react';
import { getBackendGateway } from '../services/backendGateway';
import { useAppStore } from '../store/useAppStore';
import type {
  AppSettings,
  DownloadProgressPayload,
  PlaybackSnapshot,
  PlaybackTickPayload,
} from '../types/abs';
import { useThemeSyncEffect } from './useThemeSyncEffect';

export function useTauriEventBridge(enableKeyboardShortcuts: boolean) {
  useThemeSyncEffect();

  const bootstrap = useAppStore((s) => s.bootstrap);
  const setPlaybackSnapshot = useAppStore((s) => s.setPlaybackSnapshot);
  const applyPlaybackTick = useAppStore((s) => s.applyPlaybackTick);
  const setSettingsSnapshot = useAppStore((s) => s.setSettingsSnapshot);
  const setOverlayVisibleFlag = useAppStore((s) => s.setOverlayVisibleFlag);
  const applyDownloadProgress = useAppStore((s) => s.applyDownloadProgress);

  useEffect(() => {
    void bootstrap();
  }, [bootstrap]);

  useEffect(() => {
    let unlistenPlayback: (() => void) | undefined;
    let unlistenTick: (() => void) | undefined;
    let unlistenSettings: (() => void) | undefined;
    let unlistenOverlay: (() => void) | undefined;
    let unlistenDownload: (() => void) | undefined;
    let cancelled = false;

    const attach = async () => {
      try {
        const [u1, u2, u3, u4, u5] = await Promise.all([
          listen<PlaybackSnapshot>('playback-state', (event) => {
            if (!cancelled && event.payload) {
              setPlaybackSnapshot(event.payload);
            }
          }),
          listen<PlaybackTickPayload>('playback-tick', (event) => {
            if (!cancelled && event.payload) {
              applyPlaybackTick(event.payload);
            }
          }),
          listen<AppSettings>('settings-changed', (event) => {
            if (!cancelled && event.payload) {
              setSettingsSnapshot(event.payload);
            }
          }),
          listen<boolean>('overlay-visibility-changed', (event) => {
            if (!cancelled && typeof event.payload === 'boolean') {
              setOverlayVisibleFlag(event.payload);
            }
          }),
          listen<DownloadProgressPayload>('download-progress', (event) => {
            if (!cancelled && event.payload) {
              applyDownloadProgress(event.payload);
            }
          }),
        ]);

        if (cancelled) {
          u1();
          u2();
          u3();
          u4();
          u5();
        } else {
          unlistenPlayback = u1;
          unlistenTick = u2;
          unlistenSettings = u3;
          unlistenOverlay = u4;
          unlistenDownload = u5;
        }
      } catch {
        // Non-Tauri unit test environment fallback
      }
    };

    void attach();

    return () => {
      cancelled = true;
      unlistenPlayback?.();
      unlistenTick?.();
      unlistenSettings?.();
      unlistenOverlay?.();
      unlistenDownload?.();
    };
  }, [
    setPlaybackSnapshot,
    applyPlaybackTick,
    setSettingsSnapshot,
    setOverlayVisibleFlag,
    applyDownloadProgress,
  ]);

  useEffect(() => {
    if (!enableKeyboardShortcuts) return;

    const onKeyDown = (event: KeyboardEvent) => {
      const target = event.target as HTMLElement | null;
      if (
        target?.tagName === 'INPUT' ||
        target?.tagName === 'TEXTAREA' ||
        target?.tagName === 'SELECT' ||
        target?.isContentEditable
      ) {
        return;
      }

      if (event.ctrlKey || event.metaKey || event.altKey) {
        return;
      }

      const { playback } = useAppStore.getState();
      if (!playback.libraryItemId) return;

      const gateway = getBackendGateway();
      if (event.code === 'Space') {
        event.preventDefault();
        void gateway.togglePlayPause();
      } else if (event.key === 'ArrowLeft' && event.shiftKey) {
        event.preventDefault();
        void gateway.prevChapter();
      } else if (event.key === 'ArrowRight' && event.shiftKey) {
        event.preventDefault();
        void gateway.nextChapter();
      } else if (event.key === 'ArrowLeft') {
        event.preventDefault();
        void gateway.skipBackward();
      } else if (event.key === 'ArrowRight') {
        event.preventDefault();
        void gateway.skipForward();
      } else if (event.key === 'm' || event.key === 'M') {
        event.preventDefault();
        void gateway.setMuted(!playback.muted);
      }
    };

    window.addEventListener('keydown', onKeyDown);
    return () => window.removeEventListener('keydown', onKeyDown);
  }, [enableKeyboardShortcuts]);
}
