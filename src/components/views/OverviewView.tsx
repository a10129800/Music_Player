import React from 'react';
import {
  Music2,
  Clock,
  HardDrive,
  Heart,
  ListMusic,
  AlertTriangle,
  FolderPlus,
  ShieldCheck,
  Play,
  Sparkles,
  Cpu,
  BarChart2,
  FileCheck2,
} from 'lucide-react';
import { LibraryStats, NavView, Track } from '../../types';
import { Language, translations } from '../../i18n';
import { useAudio } from '../../context/AudioContext';

interface OverviewViewProps {
  stats: LibraryStats | null;
  tracks: Track[];
  onNavigate: (view: NavView) => void;
  onOpenImport: () => void;
  lang: Language;
}

export const OverviewView: React.FC<OverviewViewProps> = ({
  stats,
  tracks,
  onNavigate,
  onOpenImport,
  lang,
}) => {
  const t = translations[lang];
  const { playTrack } = useAudio();

  const formatDurationTotal = (ms: number) => {
    const hours = Math.floor(ms / (1000 * 60 * 60));
    const mins = Math.floor((ms % (1000 * 60 * 60)) / (1000 * 60));
    return `${hours} 小時 ${mins} 分鐘`;
  };

  const formatBytes = (bytes: number) => {
    if (bytes === 0) return '0 B';
    const k = 1024;
    const sizes = ['B', 'KB', 'MB', 'GB', 'TB'];
    const i = Math.floor(Math.log(bytes) / Math.log(k));
    return parseFloat((bytes / Math.pow(k, i)).toFixed(2)) + ' ' + sizes[i];
  };

  const recentTracks = tracks.slice(0, 6);

  return (
    <div className="p-8 space-y-8 overflow-y-auto h-full custom-scrollbar">
      {/* Studio Banner */}
      <div className="relative rounded-3xl p-8 bg-gradient-to-r from-indigo-900/60 via-purple-900/40 to-slate-900 border border-indigo-500/30 overflow-hidden shadow-2xl">
        <div className="relative z-10 max-w-2xl">
          <div className="inline-flex items-center gap-2 px-3 py-1 rounded-full bg-indigo-500/20 border border-indigo-500/40 text-indigo-300 text-xs font-semibold mb-3">
            <Sparkles className="w-3.5 h-3.5" />
            <span>Windows 本機安全音樂素材工作站</span>
          </div>
          <h1 className="text-3xl font-extrabold text-white tracking-tight">
            Music Studio Manager
          </h1>
          <p className="mt-2 text-slate-300 text-sm leading-relaxed">
            為個人音樂庫、BGM、SFX 音效、遊戲音訊與 AI 生成素材打造的高性能管理系統。
            採用原地索引、SHA-256 完整性保護、SQLite 本機資料庫與 WASAPI 音訊引擎。
          </p>

          <div className="flex items-center gap-3 mt-6">
            <button
              onClick={onOpenImport}
              className="flex items-center gap-2 px-5 py-2.5 rounded-xl bg-gradient-to-r from-indigo-500 to-indigo-600 hover:from-indigo-600 hover:to-indigo-700 text-white text-xs font-semibold shadow-lg shadow-indigo-600/30 active:scale-95 transition"
            >
              <FolderPlus className="w-4 h-4" />
              <span>匯入新音樂素材</span>
            </button>
            <button
              onClick={() => onNavigate('backups')}
              className="flex items-center gap-2 px-4 py-2.5 rounded-xl bg-slate-900/80 hover:bg-slate-800 text-slate-300 border border-slate-700 text-xs font-medium transition"
            >
              <ShieldCheck className="w-4 h-4 text-emerald-400" />
              <span>SHA-256 完整性與備份</span>
            </button>
            <button
              onClick={() => onNavigate('formats')}
              className="flex items-center gap-2 px-4 py-2.5 rounded-xl bg-slate-900/80 hover:bg-slate-800 text-slate-300 border border-slate-700 text-xs font-medium transition"
            >
              <Cpu className="w-4 h-4 text-indigo-400" />
              <span>13 種格式相容矩陣</span>
            </button>
          </div>
        </div>
      </div>

      {/* KPI Metric Cards */}
      <div className="grid grid-cols-1 sm:grid-cols-2 lg:grid-cols-4 gap-4">
        <div
          onClick={() => onNavigate('all')}
          className="bg-slate-900/70 border border-slate-800/80 p-5 rounded-2xl hover:border-indigo-500/50 hover:bg-slate-800/60 cursor-pointer transition shadow-sm group"
        >
          <div className="flex items-center justify-between">
            <span className="text-xs font-medium text-slate-400">總曲目數量</span>
            <div className="p-2.5 rounded-xl bg-indigo-500/10 text-indigo-400 group-hover:scale-110 transition">
              <Music2 className="w-5 h-5" />
            </div>
          </div>
          <div className="mt-3 text-2xl font-bold text-white font-mono">
            {stats ? stats.total_tracks : 0}
          </div>
          <span className="text-[11px] text-slate-500 mt-1 block">管理庫已索引歌曲與音效</span>
        </div>

        <div className="bg-slate-900/70 border border-slate-800/80 p-5 rounded-2xl shadow-sm">
          <div className="flex items-center justify-between">
            <span className="text-xs font-medium text-slate-400">音訊總時長</span>
            <div className="p-2.5 rounded-xl bg-purple-500/10 text-purple-400">
              <Clock className="w-5 h-5" />
            </div>
          </div>
          <div className="mt-3 text-xl font-bold text-white font-mono truncate">
            {stats ? formatDurationTotal(stats.total_duration_ms) : '0 小時'}
          </div>
          <span className="text-[11px] text-slate-500 mt-1 block">高解析及立體聲總播放時間</span>
        </div>

        <div className="bg-slate-900/70 border border-slate-800/80 p-5 rounded-2xl shadow-sm">
          <div className="flex items-center justify-between">
            <span className="text-xs font-medium text-slate-400">素材庫佔用容量</span>
            <div className="p-2.5 rounded-xl bg-sky-500/10 text-sky-400">
              <HardDrive className="w-5 h-5" />
            </div>
          </div>
          <div className="mt-3 text-2xl font-bold text-white font-mono">
            {stats ? formatBytes(stats.total_size_bytes) : '0 B'}
          </div>
          <span className="text-[11px] text-slate-500 mt-1 block">原始音檔安全原地保留</span>
        </div>

        <div
          onClick={() => onNavigate('favorites')}
          className="bg-slate-900/70 border border-slate-800/80 p-5 rounded-2xl hover:border-pink-500/50 hover:bg-slate-800/60 cursor-pointer transition shadow-sm group"
        >
          <div className="flex items-center justify-between">
            <span className="text-xs font-medium text-slate-400">已收藏素材</span>
            <div className="p-2.5 rounded-xl bg-pink-500/10 text-pink-400 group-hover:scale-110 transition">
              <Heart className="w-5 h-5" />
            </div>
          </div>
          <div className="mt-3 text-2xl font-bold text-white font-mono">
            {stats ? stats.total_favorites : 0}
          </div>
          <span className="text-[11px] text-slate-500 mt-1 block">精選推薦與星標音樂</span>
        </div>
      </div>

      {/* Material Types & Formats Summary */}
      <div className="grid grid-cols-1 lg:grid-cols-3 gap-6">
        {/* Material Type Distribution */}
        <div className="lg:col-span-2 bg-slate-900/70 border border-slate-800/80 rounded-3xl p-6">
          <div className="flex items-center justify-between mb-4">
            <h2 className="text-base font-bold text-white flex items-center gap-2">
              <BarChart2 className="w-4 h-4 text-indigo-400" />
              <span>七大素材類型分佈</span>
            </h2>
            <button
              onClick={() => onNavigate('analytics')}
              className="text-xs text-indigo-400 hover:underline"
            >
              詳細圖表 →
            </button>
          </div>

          <div className="grid grid-cols-2 sm:grid-cols-3 gap-3">
            {[
              { type: '一般歌曲', color: 'from-blue-500 to-indigo-600' },
              { type: '背景音樂 BGM', color: 'from-indigo-500 to-purple-600' },
              { type: '音效 SFX', color: 'from-amber-500 to-orange-600' },
              { type: '環境音', color: 'from-emerald-500 to-teal-600' },
              { type: '影片配樂', color: 'from-pink-500 to-rose-600' },
              { type: '遊戲音樂', color: 'from-cyan-500 to-blue-600' },
              { type: '演奏／純音樂', color: 'from-violet-500 to-purple-600' },
            ].map((item) => {
              const count =
                stats?.material_type_distribution.find((d) => d[0] === item.type)?.[1] || 0;
              return (
                <div
                  key={item.type}
                  className="bg-slate-950/60 border border-slate-800/80 rounded-2xl p-4 flex flex-col justify-between"
                >
                  <span className="text-xs text-slate-400 font-medium truncate">{item.type}</span>
                  <div className="mt-2 flex items-baseline justify-between">
                    <span className="text-xl font-bold font-mono text-white">{count}</span>
                    <span className="text-[10px] text-slate-500">首/條</span>
                  </div>
                </div>
              );
            })}
          </div>
        </div>

        {/* System & Engine Status */}
        <div className="bg-slate-900/70 border border-slate-800/80 rounded-3xl p-6 flex flex-col justify-between">
          <div>
            <h2 className="text-base font-bold text-white flex items-center gap-2 mb-4">
              <Cpu className="w-4 h-4 text-emerald-400" />
              <span>音訊核心架構狀態</span>
            </h2>
            <div className="space-y-3 text-xs">
              <div className="flex items-center justify-between p-3 rounded-xl bg-slate-950/60 border border-slate-800">
                <span className="text-slate-400">Windows 輸出模式</span>
                <span className="font-mono font-semibold text-emerald-400">WASAPI (Shared/Exclusive)</span>
              </div>
              <div className="flex items-center justify-between p-3 rounded-xl bg-slate-950/60 border border-slate-800">
                <span className="text-slate-400">解碼候選引擎</span>
                <span className="font-mono font-semibold text-indigo-400">Symphonia + Lofty</span>
              </div>
              <div className="flex items-center justify-between p-3 rounded-xl bg-slate-950/60 border border-slate-800">
                <span className="text-slate-400">完整性保護</span>
                <span className="font-mono font-semibold text-indigo-400">SHA-256 全程校驗</span>
              </div>
              <div className="flex items-center justify-between p-3 rounded-xl bg-slate-950/60 border border-slate-800">
                <span className="text-slate-400">資料庫模式</span>
                <span className="font-mono font-semibold text-indigo-400">SQLite WAL 高速交易</span>
              </div>
            </div>
          </div>

          <div className="mt-4 pt-4 border-t border-slate-800/80 flex items-center justify-between text-xs text-slate-500">
            <span>保護使用者原始音樂</span>
            <span className="text-emerald-400 font-medium">✓ 非破壞式索引</span>
          </div>
        </div>
      </div>

      {/* Quick Access Recently Added / Played */}
      <div className="bg-slate-900/70 border border-slate-800/80 rounded-3xl p-6">
        <div className="flex items-center justify-between mb-4">
          <h2 className="text-base font-bold text-white flex items-center gap-2">
            <Music2 className="w-4 h-4 text-indigo-400" />
            <span>素材精選 / 最近加入</span>
          </h2>
          <button
            onClick={() => onNavigate('all')}
            className="text-xs text-indigo-400 hover:underline"
          >
            檢視全部 ({tracks.length}) →
          </button>
        </div>

        {recentTracks.length === 0 ? (
          <div className="text-center py-12 text-slate-500 text-xs">
            目前音樂庫尚無曲目，點擊上方「匯入新音樂素材」即可開始索引本機音樂資料夾。
          </div>
        ) : (
          <div className="grid grid-cols-1 md:grid-cols-2 lg:grid-cols-3 gap-3">
            {recentTracks.map((track) => (
              <div
                key={track.id}
                onClick={() => playTrack(track, tracks)}
                className="group flex items-center gap-3 p-3 rounded-2xl bg-slate-950/60 border border-slate-800/80 hover:border-indigo-500/50 hover:bg-slate-900/80 cursor-pointer transition shadow-sm"
              >
                <div className="relative w-12 h-12 rounded-xl bg-slate-900 border border-slate-800 overflow-hidden shrink-0 flex items-center justify-center">
                  {track.cover_path ? (
                    <img src={track.cover_path} alt="Art" className="w-full h-full object-cover" />
                  ) : (
                    <Music2 className="w-5 h-5 text-indigo-400 opacity-60" />
                  )}
                  <div className="absolute inset-0 bg-black/40 opacity-0 group-hover:opacity-100 flex items-center justify-center transition">
                    <Play className="w-5 h-5 text-white fill-current" />
                  </div>
                </div>

                <div className="flex flex-col flex-1 overflow-hidden">
                  <span className="text-xs font-semibold text-white truncate group-hover:text-indigo-400 transition">
                    {track.title}
                  </span>
                  <span className="text-[11px] text-slate-400 truncate">
                    {track.artist || 'Unknown'} • {track.material_type}
                  </span>
                  <div className="flex items-center gap-2 mt-1">
                    <span className="text-[9px] font-mono px-1 rounded bg-slate-800 text-indigo-300">
                      {track.format}
                    </span>
                    <span className="text-[10px] text-slate-500 font-mono">
                      {Math.floor(track.duration_ms / 60000)}:
                      {Math.floor((track.duration_ms % 60000) / 1000).toString().padStart(2, '0')}
                    </span>
                  </div>
                </div>
              </div>
            ))}
          </div>
        )}
      </div>
    </div>
  );
};
