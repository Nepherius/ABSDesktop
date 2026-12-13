import { useCallback } from 'react';
import { clampPlaybackSpeed } from '../../domain/playbackDomain';
import { getBackendGateway } from '../../services/backendGateway';
import { useAppStore } from '../../store/useAppStore';
import type { SleepTimerSpec } from '../../types/abs';

export function usePlayerActions() {
  const setOverlayVisibleFlag = useAppStore((s) => s.setOverlayVisibleFlag);

  const playOrToggleItem = useCallback((itemId: string) => {
    const currentId = useAppStore.getState().playback.libraryItemId;
    const gateway = getBackendGateway();
    if (currentId === itemId) {
      void gateway.togglePlayPause();
    } else {
      void gateway.playItem(itemId);
    }
  }, []);

  const togglePlayPause = useCallback(() => {
    void getBackendGateway().togglePlayPause();
  }, []);

  const prevChapter = useCallback(() => {
    void getBackendGateway().prevChapter();
  }, []);

  const nextChapter = useCallback(() => {
    void getBackendGateway().nextChapter();
  }, []);

  const skipBackward = useCallback(() => {
    void getBackendGateway().skipBackward();
  }, []);

  const skipForward = useCallback(() => {
    void getBackendGateway().skipForward();
  }, []);

  const seek = useCallback((positionSec: number) => {
    void getBackendGateway().seek(positionSec);
  }, []);

  const setSpeed = useCallback((rate: number) => {
    void getBackendGateway().setSpeed(clampPlaybackSpeed(rate));
  }, []);

  const stepSpeed = useCallback((delta: number) => {
    const current = useAppStore.getState().playback.speed;
    void getBackendGateway().setSpeed(clampPlaybackSpeed(current + delta));
  }, []);

  const setVolume = useCallback((volume: number) => {
    void getBackendGateway().setVolume(Math.min(1, Math.max(0, volume)));
  }, []);

  const toggleMute = useCallback(() => {
    const muted = useAppStore.getState().playback.muted;
    void getBackendGateway().setMuted(!muted);
  }, []);

  const setSleepTimer = useCallback((spec: SleepTimerSpec) => {
    void getBackendGateway().setSleepTimer(spec);
  }, []);

  const toggleOverlay = useCallback(async () => {
    try {
      const next = await getBackendGateway().toggleOverlay();
      setOverlayVisibleFlag(next);
    } catch (err) {
      console.error('Failed toggling overlay:', err);
    }
  }, [setOverlayVisibleFlag]);

  const hideOverlay = useCallback(() => {
    void getBackendGateway().hideOverlay();
  }, []);

  const focusMainWindow = useCallback(() => {
    void getBackendGateway().focusMainWindow();
  }, []);

  return {
    playOrToggleItem,
    togglePlayPause,
    prevChapter,
    nextChapter,
    skipBackward,
    skipForward,
    seek,
    setSpeed,
    stepSpeed,
    setVolume,
    toggleMute,
    setSleepTimer,
    toggleOverlay,
    hideOverlay,
    focusMainWindow,
  };
}
