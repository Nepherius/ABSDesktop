import { Check, ChevronDown } from 'lucide-react';
import { useCallback, useRef, useState } from 'react';
import { useDismissablePopover } from '../../hooks/useDismissablePopover';

export interface SelectOption<T extends string | number = string> {
  value: T;
  label: string;
}

interface CustomSelectProps<T extends string | number = string> {
  ariaLabel: string;
  value: T;
  options: readonly SelectOption<T>[];
  onChange: (value: T) => void;
  surface?: 'card' | 'elevated';
  size?: 'sm' | 'md';
  className?: string;
}

/// Custom themed dropdown replacing native GTK `<select>` widgets on Linux WebKitGTK,
/// matching the exact height, border radius, and Cool Slate & Indigo surfaces of inputs/buttons.
export function CustomSelect<T extends string | number = string>({
  ariaLabel,
  value,
  options,
  onChange,
  surface = 'card',
  size = 'sm',
  className = '',
}: CustomSelectProps<T>) {
  const [open, setOpen] = useState(false);
  const containerRef = useRef<HTMLDivElement | null>(null);

  const closeMenu = useCallback(() => setOpen(false), []);
  useDismissablePopover(containerRef, open, closeMenu);

  const selectedOption = options.find((opt) => opt.value === value) ?? options[0];

  const surfaceClasses =
    surface === 'elevated'
      ? 'bg-elevated border-border-subtle hover:border-border-strong'
      : 'bg-card border-border-subtle hover:border-border-strong';

  const sizeClasses = size === 'md' ? 'h-9 px-3.5' : 'h-[34px] px-3';

  const handleKeyDown = (e: React.KeyboardEvent<HTMLButtonElement>) => {
    if (e.key === 'ArrowDown' || e.key === 'ArrowUp') {
      e.preventDefault();
      if (!open) {
        setOpen(true);
        return;
      }
      const currentIdx = options.findIndex((o) => o.value === value);
      if (currentIdx < 0) return;
      const nextIdx =
        e.key === 'ArrowDown'
          ? Math.min(options.length - 1, currentIdx + 1)
          : Math.max(0, currentIdx - 1);
      onChange(options[nextIdx].value);
    }
  };

  return (
    <div ref={containerRef} className={`relative ${className}`}>
      <button
        type="button"
        aria-label={ariaLabel}
        aria-haspopup="listbox"
        aria-expanded={open}
        onClick={() => setOpen((v) => !v)}
        onKeyDown={handleKeyDown}
        className={`w-full inline-flex items-center justify-between gap-2 rounded-xl border text-xs font-medium text-primary outline-none transition-colors select-none ${surfaceClasses} ${sizeClasses} ${
          open ? 'border-accent' : ''
        }`}
      >
        <span className="truncate">{selectedOption?.label ?? ''}</span>
        <ChevronDown
          className={`w-3.5 h-3.5 text-muted shrink-0 transition-transform duration-150 ${
            open ? 'rotate-180 text-accent' : ''
          }`}
        />
      </button>

      {open && (
        <div
          role="listbox"
          aria-label={ariaLabel}
          className="absolute left-0 right-0 min-w-[168px] mt-1.5 rounded-xl bg-card border border-border-strong shadow-2xl p-1 max-h-64 overflow-y-auto z-50"
        >
          {options.map((opt) => {
            const isSelected = opt.value === value;
            return (
              <button
                key={String(opt.value)}
                type="button"
                role="option"
                aria-selected={isSelected}
                onClick={() => {
                  onChange(opt.value);
                  setOpen(false);
                }}
                className={`w-full flex items-center justify-between gap-2 px-2.5 py-1.5 rounded-lg text-xs text-left transition-colors ${
                  isSelected
                    ? 'bg-accent-soft text-accent font-semibold'
                    : 'text-secondary hover:bg-elevated hover:text-primary font-medium'
                }`}
              >
                <span className="truncate">{opt.label}</span>
                {isSelected && <Check className="w-3.5 h-3.5 shrink-0 text-accent" />}
              </button>
            );
          })}
        </div>
      )}
    </div>
  );
}
