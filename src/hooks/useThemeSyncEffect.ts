import { useEffect } from 'react';
import { useAppStore } from '../store/useAppStore';

/// Presentation-layer side effect synchronizing the active theme token to `<html data-theme="...">`,
/// keeping DOM mutations completely outside Zustand store reducers.
export function useThemeSyncEffect(): void {
  const theme = useAppStore((s) => s.settings.theme);

  useEffect(() => {
    if (typeof document !== 'undefined') {
      document.documentElement.setAttribute('data-theme', theme);
    }
  }, [theme]);
}
