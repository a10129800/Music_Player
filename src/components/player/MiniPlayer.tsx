import React, { useState, useEffect, useMemo } from 'react';
import { invoke } from '@tauri-apps/api/core';
import {
  Play,
  Pause,
  SkipBack,
  SkipForward,
  Volume2,
  VolumeX,
  Repeat,
  Repeat1,
  Shuffle,
  Sliders,
  Maximize2,
  ListMusic,
  Gauge,
  Sparkles,
  Bookmark,
} from 'lucide-react';
import { useAudio } from '../../context/AudioContext';
import { Language, translations } from '../../i18n';
import { WaveformMultiRes, StereoWaveform } from '../../types';

interface MiniPlayerProps {
  lang: Language;
}

export const MiniPlayer: React.FC<MiniPlayerProps> = ({ lang }) => {
  const {
    currentTrack,
    isPlaying,
    currentTime,
    duration,
    volume,
    isMuted,
    playbackRate,
    repeatMode,
    isShuffle,
    abLoop,
    eqEnabled,
    bitPerfectMode,
    volumeNormalization,
    togglePlay,
    seek,
    nextTrack,
    prevTrack,
    setVolume,
    toggleMute,
    setPlaybackRate,
    setRepeatMode,
    toggleShuffle,
    setAbPointA,
    setAbPointB,
    clearAbLoop,
    toggleEq,
    toggleBitPerfect,
    setIsExpanded,
  } = useAudio();

  const t = translations[lang];

  const formatTime = (secs: number) => {
    if (isNaN(secs) || secs < 0) return '00:00';
    const m = Math.floor(secs / 60);
    const s = Math.floor(secs % 60);
    return `${m.toString().padStart(2, '0')}:${s.toString().padStart(2, '0')}`;
  };

  const progressPercent = duration > 0 ? (currentTime / duration) * 100 : 0;

  const handleSeekChange = (e: React.ChangeEvent<HTMLInputElement>) => {
    const val = parseFloat(e.target.value);
    seek((val / 100) * duration);
  };

  const cycleRepeat = () => {
    if (repeatMode === 'off') setRepeatMode('all');
    else if (repeatMode === 'all') setRepeatMode('one');
    else setRepeatMode('off');
  };

  const cycleSpeed = () => {
    const speeds = [0.75, 1.0, 1.25, 1.5, 2.0];
    const curIdx = speeds.indexOf(playbackRate);
    const nextSpeed = speeds[(curIdx + 1) % speeds.length];
    setPlaybackRate(nextSpeed);
  };

  const [overviewData, setOverviewData] = useState<StereoWaveform | null>(null);

  // Non-blocking on-demand waveform analysis & strict clearing on track switch
  useEffect(() => {
    // Strictly clear stale waveforms when switching tracks
    setOverviewData(null);

    if (!currentTrack) return;

    const isFlac =
      currentTrack.format?.toUpperCase() === 'FLAC' ||
      currentTrack.file_path?.toLowerCase().endsWith('.flac');

    if (!isFlac) return;

    // Fast path: if currentTrack already has cached waveform_data
    if (currentTrack.waveform_data) {
      try {
        const parsed = JSON.parse(currentTrack.waveform_data);
        if (parsed?.left?.buckets) {
          setOverviewData(parsed);
          return;
        }
      } catch {
        // Fall back to IPC fetch
      }
    }

    let isMounted = true;
    const trackId = currentTrack.id;

    // Non-blocking background fetch (deduplicated via backend cache)
    invoke<WaveformMultiRes>('get_flac_waveform_cmd', {
      trackId,
      resolution: 'overview',
    })
      .then((res) => {
        if (isMounted) {
          setOverviewData(res.overview);
        }
      })
      .catch((err) => {
        console.warn('MiniPlayer waveform fetch error:', err);
      });

    return () => {
      isMounted = false;
    };
  }, [currentTrack?.id]);

  // Sample 48 bars for MiniPlayer scrub preview from real decoded waveform
  // Uses window-pooled Peak & RMS hybrid envelope to prevent brickwall limiter saturation
  const waveformBars: number[] = useMemo(() => {
    if (overviewData?.left?.buckets && Array.isArray(overviewData.left.buckets)) {
      const leftBuckets = overviewData.left.buckets;
      const rightBuckets = overviewData.right?.buckets || leftBuckets;
      const total = leftBuckets.length;
      if (total === 0) return [];

      const numBars = 48;
      const windowSize = total / numBars;

      // Pass 1: Aggregate window Peak and RMS energy across left/right channels
      const windows: { peakMax: number; rmsAvg: number }[] = [];
      let maxRMS = 0;

      for (let k = 0; k < numBars; k++) {
        const start = Math.floor(k * windowSize);
        const end = Math.min(total, Math.floor((k + 1) * windowSize));
        let peakMax = 0;
        let rmsSum = 0;
        let count = 0;

        for (let j = start; j < end; j++) {
          const p = Math.max(leftBuckets[j]?.peak ?? 0, rightBuckets[j]?.peak ?? 0);
          const r = ((leftBuckets[j]?.rms ?? 0) + (rightBuckets[j]?.rms ?? 0)) / 2;
          if (p > peakMax) peakMax = p;
          rmsSum += r;
          count++;
        }

        const rmsAvg = count > 0 ? rmsSum / count : 0;
        if (rmsAvg > maxRMS) maxRMS = rmsAvg;
        windows.push({ peakMax, rmsAvg });
      }

      // Pass 2: Perceptual hybrid envelope (20% transient peak + 80% normalized RMS loudness)
      // Clamped between 12% (clearly visible baseline) and 100% (full height)
      return windows.map((w) => {
        const normRMS = maxRMS > 0 ? w.rmsAvg / maxRMS : 0;
        const env = 0.20 * w.peakMax + 0.80 * normRMS;
        return Math.max(12, Math.min(100, Math.round(env * 100)));
      });
    }
    return [];
  }, [overviewData]);

  return (
    <footer className="relative flex flex-col bg-slate-950/95 border-t border-slate-800/80 px-6 py-3 shrink-0 shadow-2xl z-30 select-none">
      {/* Top Waveform / Progress Scrub Bar */}
      <div className="relative w-full flex items-center gap-3 mb-2 group">
        <span className="text-[11px] font-mono text-slate-400 w-10 text-right">
          {formatTime(currentTime)}
        </span>

        {/* Waveform Visualization + Slider overlay */}
        <div className="relative flex-1 h-6 flex items-center cursor-pointer">
          {/* Fallback Progress Track (visible when no waveform bars) */}
          {waveformBars.length === 0 && (
            <div className="absolute inset-0 flex items-center">
              <div className="w-full h-1.5 bg-slate-800 rounded-full overflow-hidden">
                <div
                  className="h-full bg-gradient-to-r from-indigo-500 to-purple-500 rounded-full transition-all duration-75"
                  style={{ width: `${progressPercent}%` }}
                />
              </div>
            </div>
          )}

          {/* Mini Waveform preview: 48 slender amplitude bars with real dynamic contours */}
          {waveformBars.length > 0 && (
            <div className="absolute inset-0 flex items-center w-full h-full opacity-65 group-hover:opacity-90 transition">
              {waveformBars.map((heightPercent, idx) => {
                const isPast = (idx / waveformBars.length) * 100 <= progressPercent;
                return (
                  <div key={idx} className="flex-1 flex items-center justify-center h-full">
                    <div
                      className={`w-[3px] rounded-[1.5px] transition-all duration-75 ${
                        isPast
                          ? 'bg-gradient-to-t from-indigo-500 to-purple-400'
                          : 'bg-slate-600/80 group-hover:bg-slate-500/90'
                      }`}
                      style={{ height: `${heightPercent}%` }}
                    />
                  </div>
                );
              })}
            </div>
          )}

          {/* A-B loop indicators */}
          {abLoop.a !== null && duration > 0 && (
            <div
              className="absolute top-0 bottom-0 w-0.5 bg-emerald-400 z-10"
              style={{ left: `${(abLoop.a / duration) * 100}%` }}
              title={`Point A: ${formatTime(abLoop.a)}`}
            />
          )}
          {abLoop.b !== null && duration > 0 && (
            <div
              className="absolute top-0 bottom-0 w-0.5 bg-amber-400 z-10"
              style={{ left: `${(abLoop.b / duration) * 100}%` }}
              title={`Point B: ${formatTime(abLoop.b)}`}
            />
          )}

          {/* Real Range input */}
          <input
            type="range"
            min="0"
            max="100"
            step="0.1"
            value={progressPercent || 0}
            onChange={handleSeekChange}
            className="w-full h-1.5 opacity-0 group-hover:opacity-100 accent-indigo-500 z-20 cursor-pointer transition-opacity"
          />
        </div>

        <span className="text-[11px] font-mono text-slate-400 w-10">
          {formatTime(duration)}
        </span>
      </div>

      {/* Main Controls Row */}
      <div className="flex items-center justify-between gap-4">
        {/* Left: Track Info & Artwork */}
        <div className="flex items-center gap-3 w-72 max-w-[28%] shrink-0">
          <div className="relative w-12 h-12 rounded-xl overflow-hidden bg-slate-900 border border-slate-800 shrink-0 shadow-inner flex items-center justify-center">
            {currentTrack?.cover_path ? (
              <img
                src={currentTrack.cover_path}
                alt="Artwork"
                className="w-full h-full object-cover"
              />
            ) : (
              <div className="w-full h-full bg-gradient-to-br from-indigo-900/40 to-slate-900 flex items-center justify-center text-indigo-400">
                <Sparkles className="w-5 h-5 opacity-60" />
              </div>
            )}
          </div>
          <div className="flex flex-col overflow-hidden">
            <span
              className="text-sm font-semibold text-white truncate cursor-pointer hover:underline"
              onClick={() => setIsExpanded(true)}
              title={currentTrack?.title || t.player.noTrack}
            >
              {currentTrack?.title || t.player.noTrack}
            </span>
            <div className="flex items-center gap-2 text-xs text-slate-400">
              <span className="truncate">{currentTrack?.artist || 'Unknown Artist'}</span>
              {currentTrack?.format && (
                <span className="text-[10px] px-1.5 py-0.2 rounded font-mono font-medium bg-slate-800 text-indigo-300">
                  {currentTrack.format}
                </span>
              )}
            </div>
          </div>
        </div>

        {/* Center: Playback Controls */}
        <div className="flex items-center gap-2 sm:gap-3">
          {/* Shuffle */}
          <button
            onClick={toggleShuffle}
            className={`p-2 rounded-lg transition ${
              isShuffle ? 'text-indigo-400 bg-indigo-500/10' : 'text-slate-400 hover:text-white'
            }`}
            title="隨機播放"
          >
            <Shuffle className="w-4 h-4" />
          </button>

          {/* Previous */}
          <button
            onClick={prevTrack}
            className="p-2 rounded-xl text-slate-300 hover:text-white hover:bg-slate-800 active:scale-95 transition"
            title="上一首"
          >
            <SkipBack className="w-5 h-5" />
          </button>

          {/* Play / Pause button */}
          <button
            onClick={togglePlay}
            disabled={!currentTrack}
            className="p-3.5 rounded-2xl bg-gradient-to-tr from-indigo-500 to-purple-600 hover:from-indigo-600 hover:to-purple-700 text-white shadow-lg shadow-indigo-500/25 active:scale-95 transition disabled:opacity-50"
            title={isPlaying ? '暫停' : '播放'}
          >
            {isPlaying ? (
              <Pause className="w-5 h-5 fill-current" />
            ) : (
              <Play className="w-5 h-5 fill-current translate-x-0.5" />
            )}
          </button>

          {/* Next */}
          <button
            onClick={nextTrack}
            className="p-2 rounded-xl text-slate-300 hover:text-white hover:bg-slate-800 active:scale-95 transition"
            title="下一首"
          >
            <SkipForward className="w-5 h-5" />
          </button>

          {/* Repeat */}
          <button
            onClick={cycleRepeat}
            className={`p-2 rounded-lg transition ${
              repeatMode !== 'off'
                ? 'text-indigo-400 bg-indigo-500/10'
                : 'text-slate-400 hover:text-white'
            }`}
            title={`循環模式: ${repeatMode}`}
          >
            {repeatMode === 'one' ? <Repeat1 className="w-4 h-4" /> : <Repeat className="w-4 h-4" />}
          </button>
        </div>

        {/* Right: Advanced Controls (A-B loop, Speed, EQ, Bit-perfect, Volume, Expand) */}
        <div className="flex items-center gap-3">
          {/* A-B Loop Button */}
          <div className="flex items-center bg-slate-900 border border-slate-800 rounded-lg p-0.5 text-xs">
            <button
              onClick={setAbPointA}
              className={`px-1.5 py-1 rounded font-mono ${
                abLoop.a !== null ? 'bg-indigo-600 text-white font-bold' : 'text-slate-400 hover:text-white'
              }`}
              title="標記 A 點"
            >
              A
            </button>
            <button
              onClick={setAbPointB}
              className={`px-1.5 py-1 rounded font-mono ${
                abLoop.b !== null ? 'bg-indigo-600 text-white font-bold' : 'text-slate-400 hover:text-white'
              }`}
              title="標記 B 點"
            >
              B
            </button>
            {abLoop.active && (
              <button
                onClick={clearAbLoop}
                className="px-1 text-[10px] text-amber-400 hover:underline"
                title="清除 A-B 循環"
              >
                ✕
              </button>
            )}
          </div>

          {/* Speed Toggle */}
          <button
            onClick={cycleSpeed}
            className="flex items-center gap-1 px-2 py-1 rounded-lg bg-slate-900 border border-slate-800 text-xs font-mono text-slate-300 hover:text-white hover:border-slate-700"
            title="變更播放速度"
          >
            <Gauge className="w-3.5 h-3.5 text-indigo-400" />
            <span>{playbackRate}x</span>
          </button>

          {/* EQ Toggle */}
          <button
            onClick={toggleEq}
            className={`p-2 rounded-lg border transition ${
              eqEnabled && !bitPerfectMode
                ? 'bg-indigo-500/15 border-indigo-500/40 text-indigo-300'
                : 'bg-slate-900 border-slate-800 text-slate-400 hover:text-white'
            }`}
            title="10-Band 等化器 (EQ)"
          >
            <Sliders className="w-4 h-4" />
          </button>

          {/* Bit-Perfect Direct Mode */}
          <button
            onClick={toggleBitPerfect}
            className={`px-2 py-1 rounded-lg border text-[11px] font-mono transition ${
              bitPerfectMode
                ? 'bg-amber-500/20 border-amber-500/50 text-amber-300 font-bold'
                : 'bg-slate-900 border-slate-800 text-slate-500 hover:text-slate-300'
            }`}
            title="原始無損直通模式 (關閉 DSP / EQ 處理)"
          >
            BIT-DIRECT
          </button>

          {/* Volume Control */}
          <div className="flex items-center gap-2 group">
            <button
              onClick={toggleMute}
              className="text-slate-400 hover:text-white transition"
              title={isMuted ? '解除靜音' : '靜音'}
            >
              {isMuted || volume === 0 ? (
                <VolumeX className="w-4 h-4 text-rose-400" />
              ) : (
                <Volume2 className="w-4 h-4" />
              )}
            </button>
            <input
              type="range"
              min="0"
              max="1"
              step="0.01"
              value={isMuted ? 0 : volume}
              onChange={(e) => setVolume(parseFloat(e.target.value))}
              className="w-20 h-1.5 accent-indigo-500 bg-slate-800 rounded-lg cursor-pointer"
            />
          </div>

          {/* Expand to Full Player */}
          <button
            onClick={() => setIsExpanded(true)}
            className="p-2 rounded-xl text-slate-400 hover:text-white hover:bg-slate-800 transition"
            title="展開完整播放器"
          >
            <Maximize2 className="w-4 h-4" />
          </button>
        </div>
      </div>
    </footer>
  );
};
