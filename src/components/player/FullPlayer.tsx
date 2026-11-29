import React, { useState } from 'react';
import {
  ChevronDown,
  Play,
  Pause,
  SkipBack,
  SkipForward,
  Repeat,
  Repeat1,
  Shuffle,
  Sliders,
  Volume2,
  VolumeX,
  Gauge,
  ListMusic,
  FileText,
  Info,
  Sparkles,
  Shield,
  Maximize,
  Minimize,
  Check,
  Trash2,
} from 'lucide-react';
import { useAudio } from '../../context/AudioContext';
import { Language, translations } from '../../i18n';
import { Track } from '../../types';

interface FullPlayerProps {
  lang: Language;
}

export const FullPlayer: React.FC<FullPlayerProps> = ({ lang }) => {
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
    queue,
    queueIndex,
    eqBands,
    eqEnabled,
    bitPerfectMode,
    isExpanded,
    isFullScreen,
    togglePlay,
    seek,
    nextTrack,
    prevTrack,
    setVolume,
    toggleMute,
    setPlaybackRate,
    setRepeatMode,
    toggleShuffle,
    setEqGain,
    toggleEq,
    toggleBitPerfect,
    setIsExpanded,
    setIsFullScreen,
    playTrack,
    removeFromQueue,
  } = useAudio();

  const [activeTab, setActiveTab] = useState<'visualizer' | 'eq' | 'queue' | 'meta' | 'lyrics'>('visualizer');
  const t = translations[lang];

  if (!isExpanded) return null;

  const formatTime = (secs: number) => {
    if (isNaN(secs) || secs < 0) return '00:00';
    const m = Math.floor(secs / 60);
    const s = Math.floor(secs % 60);
    return `${m.toString().padStart(2, '0')}:${s.toString().padStart(2, '0')}`;
  };

  const progressPercent = duration > 0 ? (currentTime / duration) * 100 : 0;

  const applyPreset = (preset: 'flat' | 'bass' | 'vocal' | 'treble') => {
    const presets: Record<string, number[]> = {
      flat: [0, 0, 0, 0, 0, 0, 0, 0, 0, 0],
      bass: [6, 5, 4, 2, 0, 0, 0, 0, 1, 1],
      vocal: [-2, -1, 0, 3, 5, 4, 3, 1, 0, 0],
      treble: [-1, -1, 0, 0, 1, 2, 4, 5, 6, 7],
    };
    const gains = presets[preset];
    if (gains) {
      gains.forEach((g, idx) => setEqGain(idx, g));
    }
  };

  return (
    <div
      className={`fixed inset-0 z-50 flex flex-col bg-slate-950/95 backdrop-blur-2xl text-slate-100 transition-all ${
        isFullScreen ? 'p-0' : 'p-6'
      }`}
    >
      {/* Top Bar */}
      <div className="flex items-center justify-between pb-4 border-b border-slate-800/80 shrink-0">
        <button
          onClick={() => setIsExpanded(false)}
          className="flex items-center gap-2 px-3 py-1.5 rounded-xl bg-slate-900 border border-slate-800 text-slate-300 hover:text-white transition"
        >
          <ChevronDown className="w-5 h-5 text-indigo-400" />
          <span className="text-xs font-medium">收合播放器</span>
        </button>

        <div className="flex items-center gap-2">
          <span className="text-xs font-mono font-bold text-indigo-400 tracking-wider">
            {bitPerfectMode ? 'BIT-PERFECT DIRECT' : 'STUDIO DSP ACTIVE'}
          </span>
          <span className="text-xs px-2 py-0.5 rounded-full bg-slate-800 border border-slate-700 text-slate-300 font-mono">
            {currentTrack?.format} • {currentTrack?.sample_rate ? `${currentTrack.sample_rate / 1000}kHz` : '48kHz'}
          </span>
        </div>

        <button
          onClick={() => setIsFullScreen(!isFullScreen)}
          className="p-2 rounded-xl bg-slate-900 border border-slate-800 text-slate-400 hover:text-white transition"
          title={isFullScreen ? '退出全螢幕' : '全螢幕'}
        >
          {isFullScreen ? <Minimize className="w-4 h-4" /> : <Maximize className="w-4 h-4" />}
        </button>
      </div>

      {/* Main Body */}
      <div className="flex-1 flex flex-col md:flex-row gap-8 py-6 overflow-hidden">
        {/* Left: Album Artwork & Track Details */}
        <div className="flex-1 flex flex-col items-center justify-center p-4">
          <div className="relative w-72 h-72 md:w-80 md:h-80 rounded-3xl overflow-hidden bg-slate-900 border border-slate-800 shadow-2xl shadow-indigo-950/40 group flex items-center justify-center">
            {currentTrack?.cover_path ? (
              <img
                src={currentTrack.cover_path}
                alt="Artwork"
                className="w-full h-full object-cover"
              />
            ) : (
              <div className="flex flex-col items-center justify-center text-indigo-400 gap-3">
                <Sparkles className="w-16 h-16 opacity-40 animate-pulse" />
                <span className="text-xs font-mono text-slate-500">Music Studio Manager</span>
              </div>
            )}
          </div>

          <div className="mt-6 text-center max-w-md">
            <h2 className="text-2xl font-bold text-white tracking-tight truncate">
              {currentTrack?.title || t.player.noTrack}
            </h2>
            <p className="text-slate-400 text-sm mt-1 truncate">
              {currentTrack?.artist || 'Unknown Artist'} • {currentTrack?.album || 'Single'}
            </p>
            <div className="flex items-center justify-center gap-2 mt-3 flex-wrap">
              <span className="text-xs px-2.5 py-1 rounded-full bg-indigo-500/10 border border-indigo-500/30 text-indigo-300">
                {currentTrack?.material_type}
              </span>
              <span className="text-xs px-2.5 py-1 rounded-full bg-slate-800 border border-slate-700 text-slate-300">
                {currentTrack?.source}
              </span>
              <span className="text-xs px-2.5 py-1 rounded-full bg-emerald-500/10 border border-emerald-500/30 text-emerald-300">
                {currentTrack?.license_type}
              </span>
            </div>
          </div>
        </div>

        {/* Right: Tabs (Visualizer, EQ, Queue, Metadata, Lyrics) */}
        <div className="flex-1 flex flex-col bg-slate-900/60 border border-slate-800 rounded-3xl p-6 overflow-hidden">
          {/* Tab navigation */}
          <div className="flex items-center gap-2 pb-4 border-b border-slate-800 text-xs">
            <button
              onClick={() => setActiveTab('visualizer')}
              className={`px-3 py-1.5 rounded-xl font-medium transition ${
                activeTab === 'visualizer'
                  ? 'bg-indigo-600 text-white shadow-md shadow-indigo-600/30'
                  : 'text-slate-400 hover:text-white'
              }`}
            >
              動態波形
            </button>
            <button
              onClick={() => setActiveTab('eq')}
              className={`px-3 py-1.5 rounded-xl font-medium transition ${
                activeTab === 'eq'
                  ? 'bg-indigo-600 text-white shadow-md shadow-indigo-600/30'
                  : 'text-slate-400 hover:text-white'
              }`}
            >
              10-Band EQ
            </button>
            <button
              onClick={() => setActiveTab('queue')}
              className={`px-3 py-1.5 rounded-xl font-medium transition ${
                activeTab === 'queue'
                  ? 'bg-indigo-600 text-white shadow-md shadow-indigo-600/30'
                  : 'text-slate-400 hover:text-white'
              }`}
            >
              播放佇列 ({queue.length})
            </button>
            <button
              onClick={() => setActiveTab('meta')}
              className={`px-3 py-1.5 rounded-xl font-medium transition ${
                activeTab === 'meta'
                  ? 'bg-indigo-600 text-white shadow-md shadow-indigo-600/30'
                  : 'text-slate-400 hover:text-white'
              }`}
            >
              中繼資料與雜湊
            </button>
            <button
              onClick={() => setActiveTab('lyrics')}
              className={`px-3 py-1.5 rounded-xl font-medium transition ${
                activeTab === 'lyrics'
                  ? 'bg-indigo-600 text-white shadow-md shadow-indigo-600/30'
                  : 'text-slate-400 hover:text-white'
              }`}
            >
              歌詞 / 筆記
            </button>
          </div>

          {/* Tab Content */}
          <div className="flex-1 overflow-y-auto py-4 custom-scrollbar">
            {activeTab === 'visualizer' && (
              <div className="h-full flex flex-col items-center justify-center gap-6">
                <div className="flex items-end justify-center gap-1.5 h-44 w-full px-6">
                  {Array.from({ length: 36 }).map((_, i) => {
                    const activeHeight = isPlaying
                      ? 20 + Math.sin(i * 0.5 + currentTime * 3) * 35 + Math.cos(i * 0.2) * 20
                      : 10;
                    return (
                      <div
                        key={i}
                        className="flex-1 rounded-full bg-gradient-to-t from-indigo-600 via-purple-500 to-pink-500 transition-all duration-75"
                        style={{ height: `${Math.max(8, activeHeight)}%` }}
                      />
                    );
                  })}
                </div>
                <p className="text-xs text-slate-500 font-mono">
                  Real-time DSP Waveform Rendering • Web Audio Output
                </p>
              </div>
            )}

            {activeTab === 'eq' && (
              <div className="h-full flex flex-col justify-between">
                <div className="flex items-center justify-between mb-4">
                  <div className="flex items-center gap-2">
                    <button
                      onClick={toggleEq}
                      className={`px-3 py-1 rounded-lg text-xs font-medium border ${
                        eqEnabled ? 'bg-indigo-600 text-white border-indigo-500' : 'bg-slate-800 text-slate-400 border-slate-700'
                      }`}
                    >
                      {eqEnabled ? 'EQ 已啟用' : 'EQ 已旁路 (Bypass)'}
                    </button>
                    <button
                      onClick={toggleBitPerfect}
                      className={`px-3 py-1 rounded-lg text-xs font-mono font-medium border ${
                        bitPerfectMode ? 'bg-amber-500/20 text-amber-300 border-amber-500/40' : 'bg-slate-800 text-slate-400 border-slate-700'
                      }`}
                    >
                      無損直通模式
                    </button>
                  </div>

                  <div className="flex items-center gap-1.5">
                    <button
                      onClick={() => applyPreset('flat')}
                      className="px-2 py-1 rounded bg-slate-800 hover:bg-slate-700 text-[11px] text-slate-300"
                    >
                      Flat
                    </button>
                    <button
                      onClick={() => applyPreset('bass')}
                      className="px-2 py-1 rounded bg-slate-800 hover:bg-slate-700 text-[11px] text-slate-300"
                    >
                      Bass+
                    </button>
                    <button
                      onClick={() => applyPreset('vocal')}
                      className="px-2 py-1 rounded bg-slate-800 hover:bg-slate-700 text-[11px] text-slate-300"
                    >
                      Vocal
                    </button>
                    <button
                      onClick={() => applyPreset('treble')}
                      className="px-2 py-1 rounded bg-slate-800 hover:bg-slate-700 text-[11px] text-slate-300"
                    >
                      Treble+
                    </button>
                  </div>
                </div>

                <div className="flex-1 flex items-center justify-between gap-2 px-2">
                  {eqBands.map((band, idx) => (
                    <div key={band.freq} className="flex-1 flex flex-col items-center gap-2 h-48">
                      <span className="text-[10px] font-mono text-indigo-400">
                        {band.gain > 0 ? `+${band.gain}` : band.gain}dB
                      </span>
                      <input
                        type="range"
                        min="-12"
                        max="12"
                        step="1"
                        value={band.gain}
                        disabled={bitPerfectMode || !eqEnabled}
                        onChange={(e) => setEqGain(idx, parseFloat(e.target.value))}
                        className="h-32 -rotate-90 my-auto accent-indigo-500 bg-slate-800 cursor-pointer disabled:opacity-40"
                      />
                      <span className="text-[10px] font-mono text-slate-400">
                        {band.freq >= 1000 ? `${band.freq / 1000}k` : band.freq}
                      </span>
                    </div>
                  ))}
                </div>
              </div>
            )}

            {activeTab === 'queue' && (
              <div className="space-y-1.5">
                {queue.map((track, idx) => (
                  <div
                    key={`${track.id}-${idx}`}
                    className={`flex items-center justify-between p-2.5 rounded-xl text-xs transition ${
                      idx === queueIndex
                        ? 'bg-indigo-600/20 border border-indigo-500/40 text-white font-medium'
                        : 'bg-slate-800/40 hover:bg-slate-800/70 text-slate-300'
                    }`}
                  >
                    <div
                      className="flex items-center gap-3 flex-1 overflow-hidden cursor-pointer"
                      onClick={() => playTrack(track)}
                    >
                      <span className="w-5 text-slate-500 font-mono text-center">
                        {idx + 1}
                      </span>
                      <div className="flex flex-col overflow-hidden">
                        <span className="truncate">{track.title}</span>
                        <span className="text-[10px] text-slate-400 truncate">
                          {track.artist || 'Unknown'} • {formatTime(track.duration_ms / 1000)}
                        </span>
                      </div>
                    </div>
                    <button
                      onClick={() => removeFromQueue(idx)}
                      className="p-1 rounded text-slate-500 hover:text-rose-400 transition"
                      title="從佇列移除"
                    >
                      <Trash2 className="w-3.5 h-3.5" />
                    </button>
                  </div>
                ))}
              </div>
            )}

            {activeTab === 'meta' && currentTrack && (
              <div className="space-y-3 text-xs">
                <div className="bg-slate-950/60 p-3 rounded-xl border border-slate-800">
                  <span className="text-slate-400 block mb-1">檔案路徑 (不搬動/保護原始檔)</span>
                  <span className="font-mono text-slate-200 select-all break-all">{currentTrack.file_path}</span>
                </div>
                <div className="bg-slate-950/60 p-3 rounded-xl border border-slate-800">
                  <span className="text-slate-400 block mb-1">SHA-256 完整性雜湊</span>
                  <span className="font-mono text-indigo-300 select-all break-all">{currentTrack.sha256}</span>
                </div>
                <div className="grid grid-cols-2 gap-3">
                  <div className="bg-slate-950/60 p-3 rounded-xl border border-slate-800">
                    <span className="text-slate-400 block">編碼與取樣率</span>
                    <span className="font-semibold text-slate-200">{currentTrack.format} • {currentTrack.sample_rate || 44100} Hz</span>
                  </div>
                  <div className="bg-slate-950/60 p-3 rounded-xl border border-slate-800">
                    <span className="text-slate-400 block">位元深度與聲道</span>
                    <span className="font-semibold text-slate-200">{currentTrack.bit_depth || 16}-bit • {currentTrack.channels || 2} Ch</span>
                  </div>
                  <div className="bg-slate-950/60 p-3 rounded-xl border border-slate-800">
                    <span className="text-slate-400 block">AI 工具資訊</span>
                    <span className="font-semibold text-slate-200">{currentTrack.ai_tool || '無 (非 AI)'}</span>
                  </div>
                  <div className="bg-slate-950/60 p-3 rounded-xl border border-slate-800">
                    <span className="text-slate-400 block">授權證明</span>
                    <span className="font-semibold text-slate-200">{currentTrack.license_type}</span>
                  </div>
                </div>
                {currentTrack.ai_prompt && (
                  <div className="bg-slate-950/60 p-3 rounded-xl border border-slate-800">
                    <span className="text-slate-400 block mb-1">AI Prompt</span>
                    <p className="text-slate-300">{currentTrack.ai_prompt}</p>
                  </div>
                )}
              </div>
            )}

            {activeTab === 'lyrics' && (
              <div className="h-full flex items-center justify-center p-6 text-center text-slate-400 text-sm">
                {currentTrack?.lyrics ? (
                  <pre className="font-sans whitespace-pre-wrap leading-relaxed">{currentTrack.lyrics}</pre>
                ) : (
                  <p>此素材尚未設定歌詞或註記文字。</p>
                )}
              </div>
            )}
          </div>
        </div>
      </div>

      {/* Bottom Controls */}
      <div className="pt-4 border-t border-slate-800/80 shrink-0">
        <div className="flex items-center gap-3 mb-3">
          <span className="text-xs font-mono text-slate-400 w-12 text-right">
            {formatTime(currentTime)}
          </span>
          <div className="relative flex-1">
            <input
              type="range"
              min="0"
              max="100"
              step="0.1"
              value={progressPercent || 0}
              onChange={(e) => seek((parseFloat(e.target.value) / 100) * duration)}
              className="w-full h-2 accent-indigo-500 bg-slate-800 rounded-lg cursor-pointer"
            />
          </div>
          <span className="text-xs font-mono text-slate-400 w-12">
            {formatTime(duration)}
          </span>
        </div>

        <div className="flex items-center justify-center gap-4">
          <button
            onClick={toggleShuffle}
            className={`p-2.5 rounded-xl transition ${
              isShuffle ? 'text-indigo-400 bg-indigo-500/10' : 'text-slate-400 hover:text-white'
            }`}
          >
            <Shuffle className="w-5 h-5" />
          </button>
          <button
            onClick={prevTrack}
            className="p-3 rounded-2xl bg-slate-900 border border-slate-800 text-white hover:bg-slate-800 transition"
          >
            <SkipBack className="w-6 h-6" />
          </button>
          <button
            onClick={togglePlay}
            className="p-5 rounded-3xl bg-gradient-to-tr from-indigo-500 to-purple-600 hover:from-indigo-600 hover:to-purple-700 text-white shadow-xl shadow-indigo-500/30 active:scale-95 transition"
          >
            {isPlaying ? <Pause className="w-7 h-7 fill-current" /> : <Play className="w-7 h-7 fill-current translate-x-0.5" />}
          </button>
          <button
            onClick={nextTrack}
            className="p-3 rounded-2xl bg-slate-900 border border-slate-800 text-white hover:bg-slate-800 transition"
          >
            <SkipForward className="w-6 h-6" />
          </button>
          <button
            onClick={() => setRepeatMode(repeatMode === 'off' ? 'all' : repeatMode === 'all' ? 'one' : 'off')}
            className={`p-2.5 rounded-xl transition ${
              repeatMode !== 'off' ? 'text-indigo-400 bg-indigo-500/10' : 'text-slate-400 hover:text-white'
            }`}
          >
            {repeatMode === 'one' ? <Repeat1 className="w-5 h-5" /> : <Repeat className="w-5 h-5" />}
          </button>
        </div>
      </div>
    </div>
  );
};
