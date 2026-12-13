import { getCurrentWindow } from '@tauri-apps/api/window';
import { useEffect, useRef } from 'react';
import { getBackendGateway } from '../../services/backendGateway';

export function useOverlayLifecycle() {
  const canSaveGeometryRef = useRef(false);

  useEffect(() => {
    const root = document.getElementById('root');
    const prevHtmlBg = document.documentElement.style.backgroundColor;
    const prevBodyBg = document.body.style.backgroundColor;
    const prevOverflow = document.body.style.overflow;
    const prevRootBg = root?.style.backgroundColor ?? '';

    document.documentElement.style.backgroundColor = 'transparent';
    document.body.style.backgroundColor = 'transparent';
    document.body.style.overflow = 'hidden';

    if (root) {
      root.style.backgroundColor = 'transparent';
    }

    return () => {
      document.documentElement.style.backgroundColor = prevHtmlBg;
      document.body.style.backgroundColor = prevBodyBg;
      document.body.style.overflow = prevOverflow;
      if (root) {
        root.style.backgroundColor = prevRootBg;
      }
    };
  }, []);

  useEffect(() => {
    let displayServerCached: string | null | undefined = undefined;

    const pinTopmost = async () => {
      try {
        const gateway = getBackendGateway();
        if (displayServerCached === undefined) {
          displayServerCached = await gateway.getLinuxDisplayServer();
        }
        if (!displayServerCached) return;
        await gateway.refreshOverlayTopmost();
      } catch {
        // Best-effort only
      }
    };

    const intervalId = window.setInterval(() => {
      if (!document.hidden) {
        void pinTopmost();
      }
    }, 1500);

    const onVisibility = () => {
      if (!document.hidden) {
        void pinTopmost();
      }
    };

    window.addEventListener('focus', onVisibility);
    document.addEventListener('visibilitychange', onVisibility);
    void pinTopmost();

    return () => {
      window.clearInterval(intervalId);
      window.removeEventListener('focus', onVisibility);
      document.removeEventListener('visibilitychange', onVisibility);
    };
  }, []);

  useEffect(() => {
    let cancelled = false;
    const readyTimer = window.setTimeout(() => {
      if (!cancelled) {
        canSaveGeometryRef.current = true;
      }
    }, 700);

    let saveTimer: number | undefined;
    let unlistenMove: (() => void) | undefined;
    let unlistenResize: (() => void) | undefined;

    const persistGeometry = async () => {
      if (cancelled || !canSaveGeometryRef.current) return;
      try {
        const win = getCurrentWindow();
        const vis = await win.isVisible();
        if (!vis || cancelled) return;
        const gateway = getBackendGateway();
        const geometry = await gateway.getOverlayGeometry();
        if (!cancelled && geometry && geometry.width > 120 && geometry.height > 48) {
          await gateway.saveOverlayGeometry(geometry);
        }
      } catch {
        // Ignore transient move errors
      }
    };

    const scheduleSave = () => {
      if (saveTimer !== undefined) {
        window.clearTimeout(saveTimer);
      }
      saveTimer = window.setTimeout(() => {
        void persistGeometry();
      }, 450);
    };

    const attach = async () => {
      try {
        const win = getCurrentWindow();
        const [uMove, uResize] = await Promise.all([
          win.onMoved(scheduleSave),
          win.onResized(scheduleSave),
        ]);
        if (cancelled) {
          uMove();
          uResize();
        } else {
          unlistenMove = uMove;
          unlistenResize = uResize;
        }
      } catch {
        // Non-Tauri test fallback
      }
    };

    void attach();

    return () => {
      cancelled = true;
      window.clearTimeout(readyTimer);
      if (saveTimer !== undefined) {
        window.clearTimeout(saveTimer);
      }
      unlistenMove?.();
      unlistenResize?.();
      canSaveGeometryRef.current = false;
    };
  }, []);
}
