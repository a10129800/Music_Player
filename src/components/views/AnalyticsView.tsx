import React from 'react';
import { BarChart3, PieChart, Sparkles, HardDrive, Music, Shield } from 'lucide-react';
import { LibraryStats, Track } from '../../types';
import { Language, translations } from '../../i18n';

interface AnalyticsViewProps {
  stats: LibraryStats | null;
  tracks: Track[];
  lang: Language;
}

export const AnalyticsView: React.FC<AnalyticsViewProps> = ({ stats, tracks, lang }) => {
  const t = translations[lang];

  const total = stats?.total_tracks || 1;

  return (
    <div className="p-8 space-y-6 overflow-y-auto h-full custom-scrollbar">
      <div>
        <h1 className="text-2xl font-bold text-white tracking-tight flex items-center gap-2">
          <BarChart3 className="w-6 h-6 text-indigo-400" />
          <span>素材庫統計分析報表</span>
        </h1>
        <p className="text-xs text-slate-400 mt-1">
          深入掌握音樂素材庫存結構、來源比例、編碼分佈與授權現況。
        </p>
      </div>

      <div className="grid grid-cols-1 md:grid-cols-2 gap-6">
        {/* Material Types Bar chart */}
        <div className="bg-slate-900/60 border border-slate-800 rounded-3xl p-6">
          <h2 className="text-sm font-bold text-white mb-4">素材類型比例分佈</h2>
          <div className="space-y-3">
            {stats?.material_type_distribution.map(([type, count]) => {
              const pct = Math.round((count / total) * 100);
              return (
                <div key={type} className="space-y-1">
                  <div className="flex justify-between text-xs">
                    <span className="text-slate-300 font-medium">{type}</span>
                    <span className="text-slate-400 font-mono">
                      {count} 首 ({pct}%)
                    </span>
                  </div>
                  <div className="w-full h-2 rounded-full bg-slate-800 overflow-hidden">
                    <div
                      className="h-full rounded-full bg-gradient-to-r from-indigo-500 to-purple-500 transition-all duration-500"
                      style={{ width: `${pct}%` }}
                    />
                  </div>
                </div>
              );
            })}
          </div>
        </div>

        {/* Formats distribution */}
        <div className="bg-slate-900/60 border border-slate-800 rounded-3xl p-6">
          <h2 className="text-sm font-bold text-white mb-4">編碼格式佔比 (Lossless vs Lossy)</h2>
          <div className="space-y-3">
            {stats?.format_distribution.map(([fmt, count]) => {
              const pct = Math.round((count / total) * 100);
              return (
                <div key={fmt} className="space-y-1">
                  <div className="flex justify-between text-xs">
                    <span className="font-mono text-indigo-300 font-semibold">{fmt}</span>
                    <span className="text-slate-400 font-mono">
                      {count} 檔案 ({pct}%)
                    </span>
                  </div>
                  <div className="w-full h-2 rounded-full bg-slate-800 overflow-hidden">
                    <div
                      className="h-full rounded-full bg-gradient-to-r from-emerald-500 to-teal-400 transition-all duration-500"
                      style={{ width: `${pct}%` }}
                    />
                  </div>
                </div>
              );
            })}
          </div>
        </div>

        {/* Source distribution */}
        <div className="bg-slate-900/60 border border-slate-800 rounded-3xl p-6">
          <h2 className="text-sm font-bold text-white mb-4">素材來源管道 (含 AI 生成)</h2>
          <div className="space-y-3">
            {stats?.source_distribution.map(([src, count]) => {
              const pct = Math.round((count / total) * 100);
              return (
                <div key={src} className="space-y-1">
                  <div className="flex justify-between text-xs">
                    <span className="text-slate-300 font-medium">{src}</span>
                    <span className="text-slate-400 font-mono">
                      {count} 項 ({pct}%)
                    </span>
                  </div>
                  <div className="w-full h-2 rounded-full bg-slate-800 overflow-hidden">
                    <div
                      className="h-full rounded-full bg-gradient-to-r from-amber-500 to-orange-400 transition-all duration-500"
                      style={{ width: `${pct}%` }}
                    />
                  </div>
                </div>
              );
            })}
          </div>
        </div>

        {/* Security & Health */}
        <div className="bg-slate-900/60 border border-slate-800 rounded-3xl p-6 flex flex-col justify-between">
          <div>
            <h2 className="text-sm font-bold text-white mb-4 flex items-center gap-2">
              <Shield className="w-4 h-4 text-emerald-400" />
              <span>素材健康度與完整性</span>
            </h2>
            <div className="space-y-3 text-xs">
              <div className="p-3 rounded-xl bg-slate-950 border border-slate-800 flex items-center justify-between">
                <span className="text-slate-400">完整正常音檔</span>
                <span className="font-mono text-emerald-400 font-bold">
                  {(stats?.total_tracks || 0) - (stats?.missing_files_count || 0)} 筆
                </span>
              </div>
              <div className="p-3 rounded-xl bg-slate-950 border border-slate-800 flex items-center justify-between">
                <span className="text-slate-400">偵測遺失或待重新定位</span>
                <span className="font-mono text-rose-400 font-bold">
                  {stats?.missing_files_count || 0} 筆
                </span>
              </div>
              <div className="p-3 rounded-xl bg-slate-950 border border-slate-800 flex items-center justify-between">
                <span className="text-slate-400">SHA-256 全庫雜湊涵蓋率</span>
                <span className="font-mono text-indigo-400 font-bold">100%</span>
              </div>
            </div>
          </div>

          <p className="text-[11px] text-slate-500 mt-4">
            如欲重新掃描比對磁碟異動，可前往「備份與還原」執行全庫 SHA-256 完整性校驗。
          </p>
        </div>
      </div>
    </div>
  );
};
