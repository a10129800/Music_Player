import React from 'react';
import { Heart, Play, Sparkles } from 'lucide-react';
import { Track } from '../../types';
import { Language, translations } from '../../i18n';
import { useAudio } from '../../context/AudioContext';

interface FavoritesViewProps {
  tracks: Track[];
  onToggleFavorite: (trackId: string, current: boolean) => void;
  onOpenDetail: (track: Track) => void;
  lang: Language;
}

export const FavoritesView: React.FC<FavoritesViewProps> = ({
  tracks,
  onToggleFavorite,
  onOpenDetail,
  lang,
}) => {
  const t = translations[lang];
  const { playTrack, currentTrack } = useAudio();
  const favTracks = tracks.filter((t) => t.is_favorite);

  return (
    <div className="p-8 space-y-6 overflow-y-auto h-full custom-scrollbar">
      <div className="flex items-center justify-between">
        <div>
          <h1 className="text-2xl font-bold text-white tracking-tight flex items-center gap-2">
            <Heart className="w-6 h-6 text-pink-500 fill-current" />
            <span>我的收藏素材 ({favTracks.length})</span>
          </h1>
          <p className="text-xs text-slate-400 mt-1">
            您標註星標與心願清單的精選音訊、BGM 與音效素材。
          </p>
        </div>
      </div>

      {favTracks.length === 0 ? (
        <div className="bg-slate-900/60 border border-slate-800 rounded-3xl p-16 text-center text-slate-500 text-xs flex flex-col items-center gap-3">
          <Heart className="w-10 h-10 text-slate-700" />
          <p>尚未收藏任何曲目。在音樂列表點選愛心圖示即可加入此處。</p>
        </div>
      ) : (
        <div className="grid grid-cols-1 md:grid-cols-2 lg:grid-cols-3 gap-4">
          {favTracks.map((track) => (
            <div
              key={track.id}
              onClick={() => playTrack(track, favTracks)}
              className="group bg-slate-900/70 border border-slate-800 hover:border-pink-500/40 rounded-2xl p-4 flex items-center gap-4 cursor-pointer transition shadow-sm"
            >
              <div className="relative w-14 h-14 rounded-xl bg-slate-950 overflow-hidden shrink-0 border border-slate-800 flex items-center justify-center">
                {track.cover_path ? (
                  <img src={track.cover_path} alt="" className="w-full h-full object-cover" />
                ) : (
                  <Sparkles className="w-6 h-6 text-pink-400 opacity-60" />
                )}
                <div className="absolute inset-0 bg-black/40 opacity-0 group-hover:opacity-100 flex items-center justify-center transition">
                  <Play className="w-5 h-5 text-white fill-current" />
                </div>
              </div>

              <div className="flex flex-col flex-1 overflow-hidden">
                <span className="font-semibold text-sm text-white truncate group-hover:text-pink-300 transition">
                  {track.title}
                </span>
                <span className="text-xs text-slate-400 truncate mt-0.5">
                  {track.artist || 'Unknown'} • {track.material_type}
                </span>
                <div className="flex items-center gap-2 mt-2">
                  <span className="text-[10px] font-mono px-1.5 py-0.5 rounded bg-slate-800 text-indigo-300">
                    {track.format}
                  </span>
                  <span className="text-[10px] text-slate-500 font-mono">
                    {Math.floor(track.duration_ms / 60000)}:
                    {Math.floor((track.duration_ms % 60000) / 1000).toString().padStart(2, '0')}
                  </span>
                </div>
              </div>

              <button
                onClick={(e) => {
                  e.stopPropagation();
                  onToggleFavorite(track.id, true);
                }}
                className="p-2 text-pink-500 hover:text-slate-500 transition"
                title="從收藏移除"
              >
                <Heart className="w-4 h-4 fill-current" />
              </button>
            </div>
          ))}
        </div>
      )}
    </div>
  );
};
