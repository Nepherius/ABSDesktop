import { Headphones } from 'lucide-react';
import { memo, useEffect, useState } from 'react';
import { fallbackCoverGradient } from '../../utils/formatters';

interface CoverImageProps {
  src: string | null | undefined;
  title: string;
  className?: string;
  compact?: boolean;
}

export const CoverImage = memo(function CoverImage({
  src,
  title,
  className = '',
  compact = false,
}: CoverImageProps) {
  const [failed, setFailed] = useState(false);

  useEffect(() => {
    setFailed(false);
  }, [src]);

  if (!src || failed) {
    return (
      <div
        className={`flex flex-col items-center justify-center text-white/85 select-none overflow-hidden ${className}`}
        style={{ background: fallbackCoverGradient(title || 'ABSDesktop') }}
      >
        <Headphones className={compact ? 'w-4 h-4 opacity-80' : 'w-7 h-7 opacity-75'} />
        {!compact && (
          <span className="mt-2 px-3 text-center text-xs font-medium line-clamp-2 opacity-85">
            {title}
          </span>
        )}
      </div>
    );
  }

  return (
    <img
      src={src}
      alt={title}
      loading="lazy"
      decoding="async"
      onError={() => setFailed(true)}
      className={`object-cover select-none ${className}`}
    />
  );
});
