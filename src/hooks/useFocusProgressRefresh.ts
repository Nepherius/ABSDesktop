import { useEffect, useRef } from 'react';
import { useAppStore } from '../store/useAppStore';

const MIN_FOCUS_REFRESH_INTERVAL_MS = 30_000;

/// Keeps multi-device progress synchronized when returning to ABSDesktop after listening
/// on a phone/tablet, throttled to at most once per 30 seconds on window focus.
export function useFocusProgressRefresh(): void {
  const lastRefreshRef = useRef<number>(Date.now());

  useEffect(() => {
    const onFocusOrVisible = () => {
      if (document.hidden) return;
      const now = Date.now();
      if (now - lastRefreshRef.current < MIN_FOCUS_REFRESH_INTERVAL_MS) {
        return;
      }

      const state = useAppStore.getState();
      if (!state.auth?.authenticated || !state.activeLibraryId) {
        return;
      }

      lastRefreshRef.current = now;
      void state.refreshHome();
      if (state.activeTab === 'library' && state.subView.kind === 'none') {
        void state.refreshLibraryItems();
      }
    };

    window.addEventListener('focus', onFocusOrVisible);
    document.addEventListener('visibilitychange', onFocusOrVisible);
    return () => {
      window.removeEventListener('focus', onFocusOrVisible);
      document.removeEventListener('visibilitychange', onFocusOrVisible);
    };
  }, []);
}
