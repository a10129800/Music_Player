import React from 'react';
import {
  Play,
  Pause,
  SkipBack,
  SkipForward,
  Volume2,
  VolumeX,
  Shuffle,
  Sliders,
  Maximize2,
  ListMusic,
  Sparkles,
  Bookmark,
  AlertCircle,
  X,
} from 'lucide-react';
import { useAudio } from '../../context/AudioContext';
import { useNowPlayingCover } from '../../hooks/useNowPlayingCover';
import { Language, translations } from '../../i18n';
import { formatPlaybackErrorMessage } from '../../utils/playbackController';
import { RepeatModeButton } from './RepeatModeButton';
import { WaveformSeekBar } from './WaveformSeekBar';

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
    repeatMode,
    isShuffle,
    abLoop,
    eqEnabled,
    bitPerfectMode,
    volumeNormalization,
    playbackError,
    togglePlay,
    seek,
    nextTrack,
    prevTrack,
    setVolume,
    toggleMute,
    setRepeatMode,
    toggleShuffle,
    setAbPointA,
    setAbPointB,
    clearAbLoop,
    toggleEq,
    toggleBitPerfect,
    setIsExpanded,
    clearPlaybackError,
  } = useAudio();

  const t = translations[lang];
  const artworkUrl = useNowPlayingCover(currentTrack);
  const playbackErrorMessage = formatPlaybackErrorMessage(playbackError, t.player);

  const formatTime = (secs: number) => {
    if (isNaN(secs) || secs < 0) return '00:00';
    const m = Math.floor(secs / 60);
    const s = Math.floor(secs % 60);
    return `${m.toString().padStart(2, '0')}:${s.toString().padStart(2, '0')}`;
  };

  return (
    <footer className="relative flex flex-col bg-slate-950/95 border-t border-slate-800/80 px-6 py-3 shrink-0 shadow-2xl z-30 select-none">
      {playbackErrorMessage && (
        <div
          role="alert"
          className="mb-2 flex items-center justify-between gap-3 px-3 py-1.5 rounded-xl bg-rose-500/10 border border-rose-500/35 text-xs text-rose-200"
        >
          <div className="flex items-center gap-2 min-w-0">
            <AlertCircle className="w-3.5 h-3.5 text-rose-400 shrink-0" />
            <span className="truncate" title={playbackErrorMessage}>
              {playbackErrorMessage}
            </span>
          </div>
          <button
            type="button"
            onClick={clearPlaybackError}
            className="p-0.5 rounded-md text-rose-300 hover:text-white hover:bg-rose-500/20 transition shrink-0"
            title={t.player.dismissError}
            aria-label={t.player.dismissError}
          >
            <X className="w-3.5 h-3.5" />
          </button>
        </div>
      )}
      {/* Top Waveform / Progress Scrub Bar (Unified with FullPlayer WaveformSeekBar) */}
      <div className="relative w-full flex items-center gap-3 mb-2 group">
        <span className="text-[11px] font-mono text-slate-400 w-10 text-right">
          {formatTime(currentTime)}
        </span>

        {/* Waveform Visualization + Seekbar */}
        <div className="relative flex-1 h-6 flex items-center">
          <WaveformSeekBar
            track={currentTrack}
            height={24}
            compact
            abLoop={abLoop}
            className="rounded-lg border-slate-800/60"
          />
        </div>

        <span className="text-[11px] font-mono text-slate-400 w-10">
          {formatTime(duration)}
        </span>
      </div>

      {/* Main Controls Row */}
      <div className="flex items-center justify-between gap-2 sm:gap-4">
        {/* Left: Track Info & Artwork */}
        <div className="flex items-center gap-3 w-56 xl:w-72 max-w-[26%] min-w-0">
          <div className="relative w-12 h-12 rounded-xl overflow-hidden bg-slate-900 border border-slate-800 shrink-0 shadow-inner flex items-center justify-center">
            {artworkUrl ? (
              <img
                src={artworkUrl}
                alt="Artwork"
                className="w-full h-full object-cover"
              />
            ) : (
              <div className="w-full h-full bg-gradient-to-br from-indigo-900/40 to-slate-900 flex items-center justify-center text-indigo-400">
                <Sparkles className="w-5 h-5 opacity-60" />
              </div>
            )}
          </div>
          <div className="flex flex-col min-w-0 overflow-hidden">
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
                <span className="text-[10px] px-1.5 py-0.2 rounded font-mono font-medium bg-slate-800 text-indigo-300 shrink-0">
                  {currentTrack.format}
                </span>
              )}
            </div>
          </div>
        </div>

        {/* Center: Playback Controls */}
        <div className="flex items-center gap-1.5 sm:gap-2.5 lg:gap-3 shrink-0">
          {/* Shuffle */}
          <button
            onClick={toggleShuffle}
            className={`p-2 rounded-lg transition shrink-0 ${
              isShuffle ? 'text-indigo-400 bg-indigo-500/10' : 'text-slate-400 hover:text-white'
            }`}
            title="隨機播放"
          >
            <Shuffle className="w-4 h-4" />
          </button>

          {/* Previous */}
          <button
            onClick={prevTrack}
            className="p-2 rounded-xl text-slate-300 hover:text-white hover:bg-slate-800 active:scale-95 transition shrink-0"
            title="上一首"
          >
            <SkipBack className="w-5 h-5" />
          </button>

          {/* Play / Pause button */}
          <button
            onClick={togglePlay}
            disabled={!currentTrack}
            className="p-3.5 rounded-2xl bg-gradient-to-tr from-indigo-500 to-purple-600 hover:from-indigo-600 hover:to-purple-700 text-white shadow-lg shadow-indigo-500/25 active:scale-95 transition disabled:opacity-50 shrink-0"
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
            className="p-2 rounded-xl text-slate-300 hover:text-white hover:bg-slate-800 active:scale-95 transition shrink-0"
            title="下一首"
          >
            <SkipForward className="w-5 h-5" />
          </button>

          {/* Repeat */}
          <RepeatModeButton mode={repeatMode} onChange={setRepeatMode} variant="mini" />
        </div>

        {/* Right: Advanced Controls (A-B loop, EQ, Bit-perfect, Volume, Expand) */}
        <div className="flex items-center gap-2 lg:gap-3 shrink-0">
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
