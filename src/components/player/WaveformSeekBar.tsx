import React, { useEffect, useRef, useState, useCallback } from 'react';
import { invoke } from '@tauri-apps/api/core';
import { Track, WaveformMultiRes, StereoWaveform } from '../../types';
import { useAudio } from '../../context/AudioContext';
import { renderStereoWaveformCanvas } from './waveformRenderer';

interface WaveformSeekBarProps {
  track: Track | null;
  className?: string;
  height?: number;
  compact?: boolean;
  abLoop?: { a: number | null; b: number | null };
  showTooltip?: boolean;
}

export const WaveformSeekBar: React.FC<WaveformSeekBarProps> = ({
  track,
  className = '',
  height = 36,
  compact = false,
  abLoop,
  showTooltip = true,
}) => {
  const { currentTime, duration, seek } = useAudio();
  const canvasRef = useRef<HTMLCanvasElement | null>(null);
  const containerRef = useRef<HTMLDivElement | null>(null);

  const [multiResData, setMultiResData] = useState<WaveformMultiRes | null>(null);
  const [loading, setLoading] = useState<boolean>(false);
  const [error, setError] = useState<string | null>(null);
  const [isDragging, setIsDragging] = useState<boolean>(false);
  const [hoverPosition, setHoverPosition] = useState<{ x: number; time: number } | null>(null);

  const isFlac = track
    ? track.format.toUpperCase() === 'FLAC' || track.file_path.toLowerCase().endsWith('.flac')
    : false;

  const isCompact = compact || height <= 28;

  // On track change: immediately reset state to prevent stale waveform leaks
  useEffect(() => {
    setMultiResData(null);
    setError(null);
    setHoverPosition(null);

    if (!track) {
      setLoading(false);
      return;
    }

    if (!isFlac) {
      setLoading(false);
      return;
    }

    let isMounted = true;
    const trackId = track.id;

    // Check if track already has cached overview waveform data from SQLite
    if (track.waveform_data) {
      try {
        const parsed = JSON.parse(track.waveform_data);
        if (parsed?.left?.buckets && parsed?.right?.buckets) {
          setMultiResData({
            metadata: {
              channels: 2,
              sample_rate: track.sample_rate || 44100,
              total_samples: 0,
              duration_ms: track.duration_ms,
              format_version: 2,
              file_sha256: track.sha256,
              file_size: track.file_size,
              modified_time_ms: 0,
              analyzed_at: '',
            },
            overview: parsed,
            medium: parsed,
            detail: parsed,
          });
          setLoading(false);
          return;
        }
      } catch {
        // Fall back to IPC fetch
      }
    }

    setLoading(true);

    invoke<WaveformMultiRes>('get_flac_waveform_cmd', {
      trackId,
      resolution: 'overview',
    })
      .then((res) => {
        if (isMounted) {
          setMultiResData(res);
          setLoading(false);
        }
      })
      .catch((err: any) => {
        if (isMounted) {
          console.warn('WaveformSeekBar load error:', err);
          setError(typeof err === 'string' ? err : err?.message || '波形無法載入');
          setLoading(false);
        }
      });

    return () => {
      isMounted = false;
    };
  }, [track?.id, isFlac]);

  const overviewWaveform: StereoWaveform | null = multiResData ? multiResData.overview : null;

  // Render canvas using the shared stereo waveform renderer
  const renderCanvas = useCallback(() => {
    const canvas = canvasRef.current;
    if (!canvas) return;

    const ctx = canvas.getContext('2d');
    if (!ctx) return;

    const dpr = window.devicePixelRatio || 1;
    const rect = canvas.getBoundingClientRect();
    const w = rect.width;
    const h = rect.height;

    if (w <= 0 || h <= 0) return;

    if (canvas.width !== Math.floor(w * dpr) || canvas.height !== Math.floor(h * dpr)) {
      canvas.width = Math.floor(w * dpr);
      canvas.height = Math.floor(h * dpr);
    }

    renderStereoWaveformCanvas(ctx, {
      width: w,
      height: h,
      dpr,
      overviewWaveform,
      currentTime,
      duration,
      hoverPosition,
      abLoop,
      compact: isCompact,
    });
  }, [overviewWaveform, currentTime, duration, hoverPosition, abLoop, isCompact]);

  // RequestAnimationFrame loop for playhead synchronization
  useEffect(() => {
    let animId: number;
    const loop = () => {
      renderCanvas();
      animId = requestAnimationFrame(loop);
    };
    animId = requestAnimationFrame(loop);
    return () => cancelAnimationFrame(animId);
  }, [renderCanvas]);

  // ResizeObserver for reliable dimension tracking
  useEffect(() => {
    const container = containerRef.current;
    if (!container || typeof ResizeObserver === 'undefined') return;

    const ro = new ResizeObserver(() => {
      renderCanvas();
    });
    ro.observe(container);

    return () => {
      ro.disconnect();
    };
  }, [renderCanvas]);

  // Helper to convert mouse event to seek time
  const getSecondsFromEvent = (e: React.MouseEvent<HTMLDivElement> | MouseEvent) => {
    const el = containerRef.current;
    if (!el || duration <= 0) return 0;
    const rect = el.getBoundingClientRect();
    const clickX = e.clientX - rect.left;
    const ratio = Math.max(0, Math.min(1, clickX / rect.width));
    return ratio * duration;
  };

  const handleMouseDown = (e: React.MouseEvent<HTMLDivElement>) => {
    if (duration <= 0) return;
    const secs = getSecondsFromEvent(e);
    seek(secs);
    setIsDragging(true);
  };

  // Drag listeners
  useEffect(() => {
    if (!isDragging) return;

    const handleMouseMove = (e: MouseEvent) => {
      const secs = getSecondsFromEvent(e);
      seek(secs);
    };

    const handleMouseUp = () => {
      setIsDragging(false);
    };

    window.addEventListener('mousemove', handleMouseMove);
    window.addEventListener('mouseup', handleMouseUp);
    return () => {
      window.removeEventListener('mousemove', handleMouseMove);
      window.removeEventListener('mouseup', handleMouseUp);
    };
  }, [isDragging, duration, seek]);

  const handleMouseMove = (e: React.MouseEvent<HTMLDivElement>) => {
    const el = containerRef.current;
    if (!el || duration <= 0) {
      setHoverPosition(null);
      return;
    }
    const rect = el.getBoundingClientRect();
    const x = Math.max(0, Math.min(rect.width, e.clientX - rect.left));
    const time = (x / rect.width) * duration;
    setHoverPosition({ x, time });
  };

  const handleMouseLeave = () => {
    setHoverPosition(null);
  };

  const formatTime = (secs: number) => {
    if (isNaN(secs) || secs < 0) return '00:00';
    const m = Math.floor(secs / 60);
    const s = Math.floor(secs % 60);
    return `${m.toString().padStart(2, '0')}:${s.toString().padStart(2, '0')}`;
  };

  const progressPercent = duration > 0 ? (currentTime / duration) * 100 : 0;

  // Keyboard navigation
  const handleKeyDown = (e: React.KeyboardEvent<HTMLDivElement>) => {
    if (duration <= 0) return;
    if (e.key === 'ArrowLeft') {
      e.preventDefault();
      seek(Math.max(0, currentTime - 5));
    } else if (e.key === 'ArrowRight') {
      e.preventDefault();
      seek(Math.min(duration, currentTime + 5));
    }
  };

  return (
    <div
      ref={containerRef}
      role="slider"
      tabIndex={0}
      aria-label="Waveform Timeline Seekbar"
      aria-valuemin={0}
      aria-valuemax={duration || 100}
      aria-valuenow={currentTime}
      onMouseDown={handleMouseDown}
      onMouseMove={handleMouseMove}
      onMouseLeave={handleMouseLeave}
      onKeyDown={handleKeyDown}
      className={`relative w-full rounded-xl overflow-hidden cursor-pointer select-none border border-slate-800/80 bg-slate-950/90 group focus:outline-none focus:ring-1 focus:ring-indigo-500/50 ${className}`}
      style={{ height: `${height}px` }}
    >
      {/* 1. Canvas Waveform Display (when FLAC overview is ready) */}
      {overviewWaveform && (
        <canvas
          ref={canvasRef}
          className="absolute inset-0 w-full h-full block"
        />
      )}

      {/* 2. Loading State: Subtle shimmer animation */}
      {loading && !overviewWaveform && (
        <div className="absolute inset-0 flex items-center justify-between px-3 bg-slate-900/80">
          <div className="flex items-center gap-2">
            <span className="w-2 h-2 rounded-full bg-indigo-500 animate-ping" />
            <span className="text-[11px] font-mono text-indigo-300">
              {isCompact ? '波形分析中...' : '波形分析中 (FLAC PCM)...'}
            </span>
          </div>
          {/* Subtle progress fill so seeking still works during loading */}
          <div
            className="absolute left-0 top-0 bottom-0 bg-indigo-500/20 pointer-events-none transition-all duration-75"
            style={{ width: `${progressPercent}%` }}
          />
        </div>
      )}

      {/* 3. Fallback: Non-FLAC or Track without waveform */}
      {(!isFlac || error || (!loading && !overviewWaveform)) && (
        <div className="absolute inset-0 flex items-center px-2">
          {/* Track Bar Background */}
          <div className="w-full h-2 bg-slate-800/90 rounded-full overflow-hidden relative">
            <div
              className="h-full bg-gradient-to-r from-indigo-500 to-purple-500 rounded-full transition-all duration-75 relative"
              style={{ width: `${progressPercent}%` }}
            />
          </div>

          {/* Format Badge */}
          {track && (
            <div className="absolute right-3 top-1/2 -translate-y-1/2 flex items-center gap-1.5 pointer-events-none">
              <span className="px-1.5 py-0.5 rounded text-[10px] font-mono font-medium bg-slate-800 text-slate-400 border border-slate-700/60 uppercase">
                {track.format || 'AUDIO'}
              </span>
            </div>
          )}
        </div>
      )}

      {/* 4. Hover Time Tooltip */}
      {showTooltip && hoverPosition && duration > 0 && (
        <div
          className="absolute -top-7 pointer-events-none transform -translate-x-1/2 px-2 py-0.5 rounded bg-slate-900 text-[11px] font-mono text-white border border-slate-700 shadow-lg z-30"
          style={{ left: `${hoverPosition.x}px` }}
        >
          {formatTime(hoverPosition.time)}
        </div>
      )}
    </div>
  );
};
