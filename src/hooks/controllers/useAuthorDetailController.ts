import { useEffect, useState } from 'react';
import { getBackendGateway } from '../../services/backendGateway';
import type { AuthorDetail } from '../../types/abs';

export function useAuthorDetailController(authorId: string) {
  const [detail, setDetail] = useState<AuthorDetail | null>(null);
  const [loading, setLoading] = useState(true);
  const [error, setError] = useState<string | null>(null);

  useEffect(() => {
    let cancelled = false;
    setLoading(true);
    setError(null);

    getBackendGateway()
      .getAuthorDetail(authorId)
      .then((res) => {
        if (!cancelled) {
          setDetail(res);
          setLoading(false);
        }
      })
      .catch((err) => {
        if (!cancelled) {
          setError(err instanceof Error ? err.message : String(err));
          setLoading(false);
        }
      });

    return () => {
      cancelled = true;
    };
  }, [authorId]);

  return { detail, loading, error };
}
