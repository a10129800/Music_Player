import { StereoWaveform } from '../../types';

export interface WaveformRenderOptions {
  width: number;
  height: number;
  dpr: number;
  overviewWaveform: StereoWaveform | null;
  currentTime: number;
  duration: number;
  hoverPosition?: { x: number; time: number } | null;
  abLoop?: { a: number | null; b: number | null };
  compact?: boolean;
}

/**
 * Shared canvas waveform rendering algorithm for both FullPlayer and MiniPlayer.
 *
 * Guarantees 100% unified visual presentation:
 * - Identical Peak waveform drawing & scaling
 * - Identical RMS waveform drawing (inner core energy)
 * - Identical dual-channel distribution: Left channel grows UP from midY, Right channel grows DOWN from midY
 * - Identical amplitude normalization and clipping
 * - Identical played vs unplayed color gradients (Indigo/Purple vs Slate)
 * - Identical playhead line and cursor
 * - Identical A-B loop marker indicators
 */
export function renderStereoWaveformCanvas(
  ctx: CanvasRenderingContext2D,
  options: WaveformRenderOptions
): void {
  const {
    width: w,
    height: h,
    dpr,
    overviewWaveform,
    currentTime,
    duration,
    hoverPosition,
    abLoop,
    compact = false,
  } = options;

  if (w <= 0 || h <= 0) return;

  ctx.save();
  ctx.scale(dpr, dpr);
  ctx.clearRect(0, 0, w, h);

  // Background base
  ctx.fillStyle = '#090d16';
  ctx.fillRect(0, 0, w, h);

  if (!overviewWaveform) {
    ctx.restore();
    return;
  }

  const midY = h / 2;
  const paddingY = compact ? 2 : 4;
  const maxHalfH = Math.max(1, (h - paddingY) / 2);

  // Center horizontal divider line
  ctx.strokeStyle = 'rgba(255, 255, 255, 0.08)';
  ctx.lineWidth = 1;
  ctx.beginPath();
  ctx.moveTo(0, midY);
  ctx.lineTo(w, midY);
  ctx.stroke();

  // Progress ratio calculation
  const progressRatio = duration > 0 ? Math.max(0, Math.min(1, currentTime / duration)) : 0;
  const playheadX = progressRatio * w;

  // Played region subtle background ambient glow
  if (playheadX > 0) {
    const grad = ctx.createLinearGradient(0, 0, playheadX, 0);
    grad.addColorStop(0, 'rgba(99, 102, 241, 0.15)');
    grad.addColorStop(1, 'rgba(168, 85, 247, 0.20)');
    ctx.fillStyle = grad;
    ctx.fillRect(0, 0, playheadX, h);
  }

  // Dual channel rendering:
  // Left channel on top (grows UP from midY)
  // Right channel on bottom (grows DOWN from midY)
  const leftBuckets = overviewWaveform.left.buckets;
  const rightBuckets = overviewWaveform.right.buckets;
  const bucketCount = Math.max(leftBuckets?.length || 0, rightBuckets?.length || 0);

  if (bucketCount > 0) {
    const barWidth = w / bucketCount;
    const barDrawWidth = Math.max(0.6, barWidth - 0.2);

    for (let i = 0; i < bucketCount; i++) {
      const x = i * barWidth;
      const isPast = x <= playheadX;
      const leftB = leftBuckets?.[i];
      const rightB = rightBuckets?.[i];

      // Left Channel (Top)
      if (leftB) {
        const lPeakH = Math.max(0.5, leftB.peak * maxHalfH);
        const lRmsH = Math.max(0.5, leftB.rms * maxHalfH);

        // Peak (outer translucent envelope)
        ctx.fillStyle = isPast ? 'rgba(99, 102, 241, 0.75)' : 'rgba(71, 85, 105, 0.45)';
        ctx.fillRect(x, midY - lPeakH, barDrawWidth, lPeakH);

        // RMS (inner saturated core)
        ctx.fillStyle = isPast ? 'rgba(168, 85, 247, 0.95)' : 'rgba(100, 116, 139, 0.65)';
        ctx.fillRect(x, midY - lRmsH, barDrawWidth, lRmsH);
      }

      // Right Channel (Bottom)
      if (rightB) {
        const rPeakH = Math.max(0.5, rightB.peak * maxHalfH);
        const rRmsH = Math.max(0.5, rightB.rms * maxHalfH);

        // Peak
        ctx.fillStyle = isPast ? 'rgba(99, 102, 241, 0.75)' : 'rgba(71, 85, 105, 0.45)';
        ctx.fillRect(x, midY, barDrawWidth, rPeakH);

        // RMS
        ctx.fillStyle = isPast ? 'rgba(168, 85, 247, 0.95)' : 'rgba(100, 116, 139, 0.65)';
        ctx.fillRect(x, midY, barDrawWidth, rRmsH);
      }
    }
  }

  // A-B loop indicators
  if (abLoop && duration > 0) {
    if (abLoop.a !== null && abLoop.a >= 0 && abLoop.a <= duration) {
      const aX = (abLoop.a / duration) * w;
      ctx.fillStyle = '#34d399'; // emerald-400
      ctx.fillRect(Math.max(0, aX - 1), 0, 2, h);
    }
    if (abLoop.b !== null && abLoop.b >= 0 && abLoop.b <= duration) {
      const bX = (abLoop.b / duration) * w;
      ctx.fillStyle = '#fbbf24'; // amber-400
      ctx.fillRect(Math.max(0, bX - 1), 0, 2, h);
    }
  }

  // Hover line (dashed white indicator)
  if (hoverPosition && hoverPosition.x >= 0 && hoverPosition.x <= w) {
    ctx.strokeStyle = 'rgba(255, 255, 255, 0.35)';
    ctx.setLineDash([2, 2]);
    ctx.beginPath();
    ctx.moveTo(hoverPosition.x, 0);
    ctx.lineTo(hoverPosition.x, h);
    ctx.stroke();
    ctx.setLineDash([]);
  }

  // Playhead line (red with shadow)
  ctx.shadowBlur = compact ? 4 : 6;
  ctx.shadowColor = 'rgba(239, 68, 68, 0.8)';
  ctx.strokeStyle = '#ef4444';
  ctx.lineWidth = compact ? 1.5 : 2;
  ctx.beginPath();
  ctx.moveTo(playheadX, 0);
  ctx.lineTo(playheadX, h);
  ctx.stroke();

  // Playhead handles (top and bottom round grips)
  if (h >= 16) {
    const handleRadius = compact ? 2 : 3;
    ctx.fillStyle = '#ef4444';
    ctx.beginPath();
    ctx.arc(playheadX, handleRadius, handleRadius, 0, Math.PI * 2);
    ctx.fill();
    ctx.beginPath();
    ctx.arc(playheadX, h - handleRadius, handleRadius, 0, Math.PI * 2);
    ctx.fill();
  }
  ctx.shadowBlur = 0;

  ctx.restore();
}
