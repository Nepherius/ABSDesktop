import { memo } from 'react';

interface SliderBarProps {
  ariaLabel: string;
  min: number;
  max: number;
  step?: number;
  value: number;
  disabled?: boolean;
  alwaysShowThumb?: boolean;
  onChange: (value: number) => void;
  onKeyUp?: () => void;
  className?: string;
}

/// Consistent high-contrast slider bar rendering both a clearly visible unfilled track
/// (`progress-track`) and an active accent fill bar + thumb across Linux WebKitGTK.
export const SliderBar = memo(function SliderBar({
  ariaLabel,
  min,
  max,
  step = 1,
  value,
  disabled = false,
  alwaysShowThumb = false,
  onChange,
  onKeyUp,
  className = '',
}: SliderBarProps) {
  const span = max - min;
  const clampedPercent = span > 0 ? Math.min(100, Math.max(0, ((value - min) / span) * 100)) : 0;

  return (
    <div className={`group/slider relative h-4 flex items-center select-none ${className}`}>
      <div className="w-full h-1.5 rounded-full progress-track overflow-hidden pointer-events-none">
        <div className="h-full bg-accent rounded-full" style={{ width: `${clampedPercent}%` }} />
      </div>

      {!disabled && (
        <div
          className={`pointer-events-none absolute top-1/2 -translate-y-1/2 -translate-x-1/2 w-3 h-3 rounded-full bg-accent border-2 border-card shadow transition-opacity duration-120 ${
            alwaysShowThumb
              ? 'opacity-100'
              : 'opacity-0 group-hover/slider:opacity-100 group-focus-within/slider:opacity-100'
          }`}
          style={{ left: `${clampedPercent}%` }}
        />
      )}

      <input
        type="range"
        aria-label={ariaLabel}
        disabled={disabled}
        min={min}
        max={max}
        step={step}
        value={value}
        onChange={(e) => onChange(Number(e.target.value))}
        onKeyUp={onKeyUp}
        className="abs-range-overlay absolute inset-0 w-full h-full opacity-0 cursor-pointer disabled:cursor-default"
      />
    </div>
  );
});
