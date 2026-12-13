import { useEffect, useRef, useState } from 'react';

export function computeNextOverlayOrientation(
  width: number,
  height: number,
  wasVertical: boolean
): boolean {
  if (width <= 0 || height <= 0) {
    return wasVertical;
  }
  const hasVerticalRoom = height >= 200;
  const shouldEnterVertical = hasVerticalRoom && height > width * 1.15;
  const shouldRemainVertical = hasVerticalRoom && height > width * 1.02;
  return wasVertical ? shouldRemainVertical : shouldEnterVertical;
}

export function useOverlayOrientation(activeItemId?: string | null) {
  const overlayRootRef = useRef<HTMLDivElement | null>(null);
  const [isVerticalOverlay, setIsVerticalOverlay] = useState(false);

  useEffect(() => {
    const overlayRoot = overlayRootRef.current;
    if (!overlayRoot) {
      return;
    }

    let animationFrameId: number | undefined;

    const updateOrientation = () => {
      const { width, height } = overlayRoot.getBoundingClientRect();
      if (width <= 0 || height <= 0) {
        return;
      }
      setIsVerticalOverlay((prev) => computeNextOverlayOrientation(width, height, prev));
    };

    const scheduleUpdate = () => {
      if (animationFrameId !== undefined) {
        window.cancelAnimationFrame(animationFrameId);
      }
      animationFrameId = window.requestAnimationFrame(updateOrientation);
    };

    const resizeObserver = new ResizeObserver(scheduleUpdate);
    resizeObserver.observe(overlayRoot);
    window.addEventListener('resize', scheduleUpdate);
    scheduleUpdate();

    return () => {
      if (animationFrameId !== undefined) {
        window.cancelAnimationFrame(animationFrameId);
      }
      resizeObserver.disconnect();
      window.removeEventListener('resize', scheduleUpdate);
    };
  }, [activeItemId]);

  return { overlayRootRef, isVerticalOverlay };
}
