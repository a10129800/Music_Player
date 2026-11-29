import React from 'react';
import { History, Play, Music, Sparkles } from 'lucide-react';
import { Track } from '../../types';
import { Language, translations } from '../../i18n';
import { useAudio } from '../../context/AudioContext';

interface HistoryViewProps {
  tracks: Track[];
  lang: Language;
}

export const HistoryView: React.FC<HistoryViewProps> = ({ tracks, lang }) => {
  const t = translations[lang];
  const { playTrack } = useAudio();

  const playedTracks = tracks
    .filter((t) => t.play_count > 0 || t.last_played_at)
    .sort((a, b) => {
      const ta = a.last_played_at ? new Date(a.last_played_at).getTime() : 0;
      const tb = b.last_played_at ? new Date(b.last_played_at).getTime() : 0;
      return tb - ta;
    });

  return (
    <div className="p-8 space-y-6 overflow-y-auto h-full custom-scrollbar">
      <div className="flex items-center justify-between">
        <div>
          <h1 className="text-2xl font-bold text-white tracking-tight flex items-center gap-2">
            <History className="w-6 h-6 text-indigo-400" />
            <span>素材播放紀錄與統計</span>
          </h1>
          <p className="text-xs text-slate-400 mt-1">
            記錄每首素材試聽次數與最後播放時間，便於追蹤常用品項。
          </p>
        </div>
      </div>

      {playedTracks.length === 0 ? (
        <div className="bg-slate-900/60 border border-slate-800 rounded-3xl p-16 text-center text-slate-500 text-xs flex flex-col items-center gap-3">
          <History className="w-10 h-10 text-slate-700" />
          <p>暫無播放紀錄。開始播放曲目後將自動統計於此。</p>
        </div>
      ) : (
        <div className="bg-slate-900/60 border border-slate-800 rounded-3xl overflow-hidden">
          <table className="w-full text-left border-collapse text-xs">
            <thead className="bg-slate-950/80 border-b border-slate-800 text-slate-400 font-medium">
              <tr>
                <th className="py-3 px-4 w-12 text-center">#</th>
                <th className="py-3 px-4">素材名稱</th>
                <th className="py-3 px-4">類型</th>
                <th className="py-3 px-4">格式</th>
                <th className="py-3 px-4 text-center">累計試聽次數</th>
                <th className="py-3 px-4">最近試聽時間</th>
                <th className="py-3 px-4 text-right">快速操作</th>
              </tr>
            </thead>
            <tbody className="divide-y divide-slate-800/40">
              {playedTracks.map((track, idx) => (
                <tr
                  key={track.id}
                  onClick={() => playTrack(track, playedTracks)}
                  className="group hover:bg-slate-800/50 transition cursor-pointer"
                >
                  <td className="py-3 px-4 text-center text-slate-500 font-mono">
                    {idx + 1}
                  </td>
                  <td className="py-3 px-4">
                    <div className="flex flex-col">
                      <span className="font-semibold text-white group-hover:text-indigo-400 transition">
                        {track.title}
                      </span>
                      <span className="text-[11px] text-slate-400">
                        {track.artist || 'Unknown'}
                      </span>
                    </div>
                  </td>
                  <td className="py-3 px-4">
                    <span className="px-2 py-0.5 rounded-full bg-slate-800 text-slate-300 font-medium text-[11px]">
                      {track.material_type}
                    </span>
                  </td>
                  <td className="py-3 px-4 font-mono text-indigo-300">
                    {track.format}
                  </td>
                  <td className="py-3 px-4 text-center font-bold font-mono text-indigo-400">
                    {track.play_count} 次
                  </td>
                  <td className="py-3 px-4 text-slate-400 text-[11px]">
                    {track.last_played_at
                      ? new Date(track.last_played_at).toLocaleString()
                      : '—'}
                  </td>
                  <td className="py-3 px-4 text-right">
                    <button
                      onClick={(e) => {
                        e.stopPropagation();
                        playTrack(track, playedTracks);
                      }}
                      className="p-2 rounded-xl bg-slate-800 hover:bg-indigo-600 text-slate-300 hover:text-white transition"
                    >
                      <Play className="w-3.5 h-3.5 fill-current" />
                    </button>
                  </td>
                </tr>
              ))}
            </tbody>
          </table>
        </div>
      )}
    </div>
  );
};
