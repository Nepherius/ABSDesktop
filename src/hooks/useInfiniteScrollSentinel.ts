import { type RefObject, useEffect, useRef } from 'react';

/// Leak-free IntersectionObserver hook triggering `onLoadMore` when the bottom sentinel
/// enters within `320px` of the viewport, disconnecting automatically on unmount.
export function useInfiniteScrollSentinel(
  enabled: boolean,
  onLoadMore: () => void
): RefObject<HTMLDivElement> {
  const sentinelRef = useRef<HTMLDivElement | null>(null);
  const callbackRef = useRef(onLoadMore);
  callbackRef.current = onLoadMore;

  useEffect(() => {
    const node = sentinelRef.current;
    if (!enabled || !node || typeof IntersectionObserver === 'undefined') {
      return;
    }

    const observer = new IntersectionObserver(
      (entries) => {
        if (entries.some((entry) => entry.isIntersecting)) {
          callbackRef.current();
        }
      },
      { rootMargin: '320px' }
    );

    observer.observe(node);
    return () => observer.disconnect();
  }, [enabled]);

  return sentinelRef;
}
