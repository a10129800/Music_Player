import React from 'react';
import { RepeatMode } from '../../types';

export const REPEAT_MODE_LABELS: Record<RepeatMode, string> = {
  off: '不重複',
  one: '單曲循環',
  all: '全部循環',
};

const REPEAT_MODE_CYCLE: readonly RepeatMode[] = ['off', 'one', 'all'];

/**
 * Returns the next repeat mode in the fixed user cycle:
 * 不重複 ('off') -> 單曲循環 ('one') -> 全部循環 ('all') -> 不重複 ('off').
 */
export function getNextRepeatMode(current: RepeatMode): RepeatMode {
  const idx = REPEAT_MODE_CYCLE.indexOf(current);
  if (idx < 0) return 'off';
  return REPEAT_MODE_CYCLE[(idx + 1) % REPEAT_MODE_CYCLE.length];
}

export function getRepeatModeLabel(mode: RepeatMode): string {
  return REPEAT_MODE_LABELS[mode] ?? REPEAT_MODE_LABELS.off;
}

interface RepeatModeButtonProps {
  mode: RepeatMode;
  onChange: (nextMode: RepeatMode) => void;
  variant?: 'mini' | 'full';
}

/**
 * Single-button Repeat selector that displays the active mode text and cycles on click.
 */
export const RepeatModeButton: React.FC<RepeatModeButtonProps> = ({
  mode,
  onChange,
  variant = 'mini',
}) => {
  const label = getRepeatModeLabel(mode);
  const isActive = mode !== 'off';

  const sizeClasses =
    variant === 'full'
      ? 'px-3 py-2 rounded-xl text-xs min-w-[5.25rem]'
      : 'px-2.5 py-1.5 rounded-lg text-xs min-w-[4.75rem]';

  const stateClasses = isActive
    ? 'bg-indigo-500/20 border-indigo-400/70 text-indigo-200 font-semibold shadow-sm shadow-indigo-500/15 hover:bg-indigo-500/30 hover:text-white'
    : 'bg-slate-900 border-slate-700 text-slate-300 font-medium hover:text-white hover:border-slate-500 hover:bg-slate-800/80';

  return (
    <button
      type="button"
      onClick={() => onChange(getNextRepeatMode(mode))}
      aria-label={`重複播放模式：${label}`}
      aria-pressed={isActive}
      data-repeat-mode={mode}
      title={`重複播放模式：${label}（點擊切換）`}
      className={`border whitespace-nowrap shrink-0 text-center transition active:scale-95 cursor-pointer ${sizeClasses} ${stateClasses}`}
    >
      {label}
    </button>
  );
};
