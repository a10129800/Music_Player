import React, { useEffect, useRef, useState, useCallback } from 'react';
import { invoke } from '@tauri-apps/api/core';
import { RefreshCw, AlertCircle, Info, Sparkles, Layers } from 'lucide-react';
import { Track, WaveformMultiRes, StereoWaveform, WaveformBucket } from '../../types';
import { useAudio } from '../../context/AudioContext';

interface WaveformViewProps {
  track: Track | null;
  className?: string;
}

type ResolutionKey = 'overview' | 'medium' | 'detail';

export const WaveformView: React.FC<WaveformViewProps> = ({ track, className = '' }) => {
  const { currentTime, duration, seek } = useAudio();
  const canvasRef = useRef<HTMLCanvasElement | null>(null);

  const [multiResData, setMultiResData] = useState<WaveformMultiRes | null>(null);
  const [activeResolution, setActiveResolution] = useState<ResolutionKey>('overview');
  const [loading, setLoading] = useState<boolean>(false);
  const [error, setError] = useState<string | null>(null);
  const [hoverPosition, setHoverPosition] = useState<{ x: number; time: number } | null>(null);
  const [isDragging, setIsDragging] = useState<boolean>(false);

  const isFlac = track ? track.format.toUpperCase() === 'FLAC' || track.file_path.toLowerCase().endsWith('.flac') : false;

  const fetchWaveform = useCallback(async (trackId: string, forceReanalyze: boolean = false) => {
    setLoading(true);
    setError(null);
    try {
      const cmd = forceReanalyze ? 'reanalyze_flac_waveform_cmd' : 'get_flac_waveform_cmd';
      const result = await invoke<WaveformMultiRes>(cmd, {
        trackId,
        resolution: activeResolution,
      });
      setMultiResData(result);
    } catch (err: any) {
      console.error('Failed to load waveform:', err);
      setError(typeof err === 'string' ? err : err?.message || '波形分析失敗');
      setMultiResData(null);
    } finally {
      setLoading(false);
    }
  }, [activeResolution]);

  useEffect(() => {
    if (!track) {
      setMultiResData(null);
      setError(null);
      return;
    }

    if (!isFlac) {
      setMultiResData(null);
      setError(null);
      return;
    }

    fetchWaveform(track.id, false);
  }, [track?.id, isFlac, fetchWaveform]);

  // Current stereo waveform based on selected resolution
  const currentWaveform: StereoWaveform | null = multiResData ? multiResData[activeResolution] : null;

  // Format timestamp helper
  const formatTime = (secs: number) => {
    if (isNaN(secs) || secs < 0) return '00:00';
    const m = Math.floor(secs / 60);
    const s = Math.floor(secs % 60);
    const ms = Math.floor((secs % 1) * 10);
    return `${m.toString().padStart(2, '0')}:${s.toString().padStart(2, '0')}.${ms}`;
  };

  // Render Canvas
  const renderCanvas = useCallback(() => {
    const canvas = canvasRef.current;
    if (!canvas) return;

    const ctx = canvas.getContext('2d');
    if (!ctx) return;

    const dpr = window.devicePixelRatio || 1;
    const rect = canvas.getBoundingClientRect();
    const width = rect.width;
    const height = rect.height;

    // Adjust canvas resolution for high-DPI screens
    if (canvas.width !== Math.floor(width * dpr) || canvas.height !== Math.floor(height * dpr)) {
      canvas.width = Math.floor(width * dpr);
      canvas.height = Math.floor(height * dpr);
    }

    ctx.save();
    ctx.scale(dpr, dpr);
    ctx.clearRect(0, 0, width, height);

    // Background gradient
    const bgGrad = ctx.createLinearGradient(0, 0, 0, height);
    bgGrad.addColorStop(0, '#090d16');
    bgGrad.addColorStop(0.5, '#060911');
    bgGrad.addColorStop(1, '#090d16');
    ctx.fillStyle = bgGrad;
    ctx.fillRect(0, 0, width, height);

    if (!currentWaveform) {
      ctx.restore();
      return;
    }

    const midY = height / 2;
    const leftCenterY = height * 0.25;
    const rightCenterY = height * 0.75;
    const halfChHeight = height * 0.22; // max amplitude height

    // Draw Subtle Grid & Axes
    ctx.strokeStyle = 'rgba(255, 255, 255, 0.05)';
    ctx.lineWidth = 1;

    // Left channel center axis
    ctx.beginPath();
    ctx.moveTo(0, leftCenterY);
    ctx.lineTo(width, leftCenterY);
    ctx.stroke();

    // Center divider between Left & Right channels
    ctx.strokeStyle = 'rgba(99, 102, 241, 0.25)';
    ctx.setLineDash([4, 4]);
    ctx.beginPath();
    ctx.moveTo(0, midY);
    ctx.lineTo(width, midY);
    ctx.stroke();
    ctx.setLineDash([]);

    // Right channel center axis
    ctx.strokeStyle = 'rgba(255, 255, 255, 0.05)';
    ctx.beginPath();
    ctx.moveTo(0, rightCenterY);
    ctx.lineTo(width, rightCenterY);
    ctx.stroke();

    // Channel Labels in Background
    ctx.font = '10px monospace';
    ctx.fillStyle = 'rgba(148, 163, 184, 0.35)';
    ctx.fillText('L CH (左聲道)', 12, 18);
    ctx.fillText('R CH (右聲道)', 12, midY + 18);

    // Playhead progress ratio
    const progressRatio = duration > 0 ? Math.max(0, Math.min(1, currentTime / duration)) : 0;
    const playheadX = progressRatio * width;

    // Draw Waveform for each channel
    const drawChannel = (
      channelBuckets: WaveformBucket[],
      centerY: number,
      maxH: number
    ) => {
      const bucketCount = channelBuckets ? channelBuckets.length : 0;
      if (bucketCount === 0) return;

      const barWidth = width / bucketCount;

      for (let i = 0; i < bucketCount; i++) {
        const bucket = channelBuckets[i];
        const x = i * barWidth;
        const isPast = x <= playheadX;

        // Peak bounds: min & max
        // Amplitude is normalized in [-1.0, 1.0]
        const yTop = centerY - bucket.max * maxH;
        const yBottom = centerY - bucket.min * maxH;
        const barHeight = Math.max(1, yBottom - yTop);

        // Peak envelope outer bar
        if (isPast) {
          ctx.fillStyle = 'rgba(99, 102, 241, 0.75)'; // Indigo-500
        } else {
          ctx.fillStyle = 'rgba(71, 85, 105, 0.55)'; // Slate-600
        }
        ctx.fillRect(x, yTop, Math.max(1, barWidth - 0.5), barHeight);

        // RMS Energy inner bar (denser energy core)
        const rmsHeight = Math.max(1, bucket.rms * maxH * 2);
        const rmsTop = centerY - rmsHeight / 2;
        if (isPast) {
          ctx.fillStyle = 'rgba(168, 85, 247, 0.9)'; // Purple-500
        } else {
          ctx.fillStyle = 'rgba(100, 116, 139, 0.7)'; // Slate-500
        }
        ctx.fillRect(x, rmsTop, Math.max(1, barWidth - 0.5), rmsHeight);
      }
    };

    // Draw Left Channel
    drawChannel(currentWaveform.left.buckets, leftCenterY, halfChHeight);
    // Draw Right Channel
    drawChannel(currentWaveform.right.buckets, rightCenterY, halfChHeight);

    // Draw Played Region Overlay Gradient
    if (playheadX > 0) {
      const playedGrad = ctx.createLinearGradient(0, 0, playheadX, 0);
      playedGrad.addColorStop(0, 'rgba(99, 102, 241, 0.08)');
      playedGrad.addColorStop(1, 'rgba(168, 85, 247, 0.15)');
      ctx.fillStyle = playedGrad;
      ctx.fillRect(0, 0, playheadX, height);
    }

    // Draw Playhead Line
    ctx.shadowBlur = 8;
    ctx.shadowColor = 'rgba(239, 68, 68, 0.85)';
    ctx.strokeStyle = '#ef4444'; // Red-500
    ctx.lineWidth = 1.5;
    ctx.beginPath();
    ctx.moveTo(playheadX, 0);
    ctx.lineTo(playheadX, height);
    ctx.stroke();

    // Playhead handle top and bottom
    ctx.fillStyle = '#ef4444';
    ctx.beginPath();
    ctx.arc(playheadX, 5, 4, 0, Math.PI * 2);
    ctx.fill();
    ctx.beginPath();
    ctx.arc(playheadX, height - 5, 4, 0, Math.PI * 2);
    ctx.fill();
    ctx.shadowBlur = 0;

    // Draw Hover Cursor Line
    if (hoverPosition) {
      ctx.strokeStyle = 'rgba(255, 255, 255, 0.4)';
      ctx.setLineDash([2, 2]);
      ctx.beginPath();
      ctx.moveTo(hoverPosition.x, 0);
      ctx.lineTo(hoverPosition.x, height);
      ctx.stroke();
      ctx.setLineDash([]);
    }

    ctx.restore();
  }, [currentWaveform, currentTime, duration, hoverPosition]);

  // Animation frame rendering loop when playing or time changes
  useEffect(() => {
    let animId: number;
    const loop = () => {
      renderCanvas();
      animId = requestAnimationFrame(loop);
    };
    animId = requestAnimationFrame(loop);
    return () => cancelAnimationFrame(animId);
  }, [renderCanvas]);

  // Click & Drag Seek Handlers
  const handleSeekFromEvent = (e: React.MouseEvent<HTMLCanvasElement>) => {
    const canvas = canvasRef.current;
    if (!canvas || duration <= 0) return;

    const rect = canvas.getBoundingClientRect();
    const clickX = e.clientX - rect.left;
    const ratio = Math.max(0, Math.min(1, clickX / rect.width));
    const targetSeconds = ratio * duration;
    seek(targetSeconds);
  };

  const handleMouseDown = (e: React.MouseEvent<HTMLCanvasElement>) => {
    setIsDragging(true);
    handleSeekFromEvent(e);
  };

  const handleMouseMove = (e: React.MouseEvent<HTMLCanvasElement>) => {
    const canvas = canvasRef.current;
    if (!canvas) return;

    const rect = canvas.getBoundingClientRect();
    const x = Math.max(0, Math.min(rect.width, e.clientX - rect.left));
    const ratio = rect.width > 0 ? x / rect.width : 0;
    setHoverPosition({ x, time: ratio * duration });

    if (isDragging) {
      handleSeekFromEvent(e);
    }
  };

  const handleMouseUp = () => {
    setIsDragging(false);
  };

  const handleMouseLeave = () => {
    setIsDragging(false);
    setHoverPosition(null);
  };

  return (
    <div className={`flex flex-col bg-slate-900/80 border border-slate-800 rounded-2xl p-4 shadow-xl backdrop-blur-md ${className}`}>
      {/* Header controls bar */}
      <div className="flex items-center justify-between mb-3 text-xs">
        <div className="flex items-center gap-2">
          <span className="font-semibold text-slate-200 flex items-center gap-1.5">
            <Sparkles className="w-4 h-4 text-indigo-400" />
            真實 FLAC PCM 雙聲道波形
          </span>
          {multiResData && (
            <span className="bg-indigo-950/70 text-indigo-300 border border-indigo-700/50 px-2 py-0.5 rounded-md font-mono text-[11px]">
              {multiResData.metadata.sample_rate / 1000} kHz / 2 CH / FLAC
            </span>
          )}
        </div>

        <div className="flex items-center gap-2">
          {/* Resolution selector */}
          <div className="flex items-center bg-slate-950/90 rounded-lg p-0.5 border border-slate-800">
            <button
              onClick={() => setActiveResolution('overview')}
              className={`px-2.5 py-1 rounded-md text-[11px] font-medium transition ${
                activeResolution === 'overview'
                  ? 'bg-indigo-600 text-white shadow'
                  : 'text-slate-400 hover:text-slate-200'
              }`}
              title="Overview (800 Buckets)"
            >
              總覽 (800)
            </button>
            <button
              onClick={() => setActiveResolution('medium')}
              className={`px-2.5 py-1 rounded-md text-[11px] font-medium transition ${
                activeResolution === 'medium'
                  ? 'bg-indigo-600 text-white shadow'
                  : 'text-slate-400 hover:text-slate-200'
              }`}
              title="Medium (2000 Buckets)"
            >
              標準 (2000)
            </button>
            <button
              onClick={() => setActiveResolution('detail')}
              className={`px-2.5 py-1 rounded-md text-[11px] font-medium transition ${
                activeResolution === 'detail'
                  ? 'bg-indigo-600 text-white shadow'
                  : 'text-slate-400 hover:text-slate-200'
              }`}
              title="Detail (4000 Buckets)"
            >
              精細 (4000)
            </button>
          </div>

          {/* Reanalyze button */}
          {track && isFlac && (
            <button
              onClick={() => fetchWaveform(track.id, true)}
              disabled={loading}
              className="flex items-center gap-1 px-2.5 py-1 rounded-lg bg-slate-800/80 hover:bg-slate-700 text-slate-300 border border-slate-700 text-[11px] transition disabled:opacity-50"
              title="強制清除快取並重新解碼分析"
            >
              <RefreshCw className={`w-3.5 h-3.5 ${loading ? 'animate-spin text-indigo-400' : ''}`} />
              重新分析
            </button>
          )}
        </div>
      </div>

      {/* Main Waveform Display Container */}
      <div className="relative w-full h-52 bg-slate-950 rounded-xl overflow-hidden border border-slate-800/80 group">
        {!track ? (
          <div className="absolute inset-0 flex flex-col items-center justify-center text-slate-500 gap-2">
            <Info className="w-8 h-8 opacity-40" />
            <p className="text-sm">未選取任何曲目</p>
          </div>
        ) : !isFlac ? (
          <div className="absolute inset-0 flex flex-col items-center justify-center text-slate-400 gap-3 px-6 text-center">
            <Info className="w-9 h-9 text-amber-400/80" />
            <div className="max-w-md">
              <p className="text-sm font-semibold text-slate-200 mb-1">
                僅支援 FLAC 格式的真實波形分析
              </p>
              <p className="text-xs text-slate-400 leading-relaxed">
                目前 Phase 2.2 採用 Symphonia 原生解碼管線驗證 FLAC 格式（當前曲目格式：<span className="font-mono text-amber-300">{track.format}</span>）。MP3、WAV、OGG 等格式的解碼將於後續階段陸續上線。
              </p>
            </div>
          </div>
        ) : loading ? (
          <div className="absolute inset-0 flex flex-col items-center justify-center bg-slate-950/80 backdrop-blur-sm gap-3 z-10">
            <RefreshCw className="w-8 h-8 text-indigo-400 animate-spin" />
            <p className="text-xs font-mono text-indigo-200">
              正在解碼 FLAC PCM 串流並計算雙聲道波形...
            </p>
          </div>
        ) : error ? (
          <div className="absolute inset-0 flex flex-col items-center justify-center text-rose-400 gap-2 px-4 text-center">
            <AlertCircle className="w-8 h-8 text-rose-500" />
            <p className="text-sm font-medium">{error}</p>
            <button
              onClick={() => fetchWaveform(track.id, true)}
              className="mt-2 px-3 py-1 bg-rose-600/30 hover:bg-rose-600/50 border border-rose-500/50 rounded-lg text-xs text-rose-200 transition"
            >
              重試分析
            </button>
          </div>
        ) : (
          <>
            <canvas
              ref={canvasRef}
              onMouseDown={handleMouseDown}
              onMouseMove={handleMouseMove}
              onMouseUp={handleMouseUp}
              onMouseLeave={handleMouseLeave}
              className="w-full h-full cursor-pointer block select-none"
            />

            {/* Hover Tooltip */}
            {hoverPosition && (
              <div
                className="absolute top-2 pointer-events-none -translate-x-1/2 bg-slate-900/90 border border-indigo-500/50 text-indigo-200 text-[10px] font-mono px-2 py-0.5 rounded shadow-lg z-20 backdrop-blur-sm"
                style={{ left: `${hoverPosition.x}px` }}
              >
                {formatTime(hoverPosition.time)}
              </div>
            )}
          </>
        )}
      </div>

      {/* Footer Details */}
      <div className="flex items-center justify-between mt-2.5 px-1 text-[11px] text-slate-400 font-mono">
        <div className="flex items-center gap-3">
          <span>進度：{formatTime(currentTime)} / {formatTime(duration)}</span>
          {multiResData && (
            <span>
              總採樣幀：{multiResData.metadata.total_samples.toLocaleString()}
            </span>
          )}
        </div>
        {multiResData && (
          <div className="flex items-center gap-2 text-slate-500">
            <span>快取版本：v{multiResData.metadata.format_version}</span>
            <span>•</span>
            <span>分析時間：{new Date(multiResData.metadata.analyzed_at).toLocaleTimeString()}</span>
          </div>
        )}
      </div>
    </div>
  );
};
