import React, { useState, useEffect } from 'react';
import {
  ListMusic,
  Plus,
  Play,
  Trash2,
  Disc3,
  Calendar,
  ArrowLeft,
  Clock,
  Music,
  AlertCircle,
  FileX,
  X,
  Volume2,
} from 'lucide-react';
import { invoke } from '@tauri-apps/api/core';
import { Playlist, Track } from '../../types';
import { Language, translations } from '../../i18n';
import { useAudio } from '../../context/AudioContext';

interface PlaylistsViewProps {
  playlists: Playlist[];
  tracks: Track[];
  onCreatePlaylist: (name: string, desc?: string) => void;
  onDeletePlaylist: (id: string) => void;
  onRemoveTrackFromPlaylist: (playlistId: string, trackId: string) => Promise<void>;
  lang: Language;
}

export const PlaylistsView: React.FC<PlaylistsViewProps> = ({
  playlists,
  onCreatePlaylist,
  onDeletePlaylist,
  onRemoveTrackFromPlaylist,
  lang,
}) => {
  const t = translations[lang];
  const { playTrack, currentTrack, isPlaying } = useAudio();

  const [showCreateModal, setShowCreateModal] = useState(false);
  const [newTitle, setNewTitle] = useState('');
  const [newDesc, setNewDesc] = useState('');
  const [selectedPlaylist, setSelectedPlaylist] = useState<Playlist | null>(null);
  const [playlistTracks, setPlaylistTracks] = useState<Track[]>([]);
  const [loadingTracks, setLoadingTracks] = useState(false);

  // Load tracks when selected playlist changes
  useEffect(() => {
    if (selectedPlaylist) {
      loadPlaylistTracks(selectedPlaylist.id);
    } else {
      setPlaylistTracks([]);
    }
  }, [selectedPlaylist]);

  const loadPlaylistTracks = async (plId: string) => {
    setLoadingTracks(true);
    try {
      const res = await invoke<Track[]>('get_tracks', { playlistId: plId });
      setPlaylistTracks(res);
    } catch (e) {
      console.error('Failed to load playlist tracks:', e);
    } finally {
      setLoadingTracks(false);
    }
  };

  const handleCreate = (e: React.FormEvent) => {
    e.preventDefault();
    if (!newTitle.trim()) return;
    onCreatePlaylist(newTitle.trim(), newDesc.trim() || undefined);
    setNewTitle('');
    setNewDesc('');
    setShowCreateModal(false);
  };

  const handleQuickPlayPlaylist = async (pl: Playlist, e: React.MouseEvent) => {
    e.stopPropagation();
    try {
      const tracks = await invoke<Track[]>('get_tracks', { playlistId: pl.id });
      if (tracks.length === 0) {
        alert(`播放清單「${pl.name}」目前尚未收錄任何曲目。`);
        return;
      }
      const firstPlayable = tracks.find((t) => t.status !== 'missing') || tracks[0];
      playTrack(firstPlayable, tracks);
    } catch (err) {
      console.error('Failed to quick play playlist:', err);
    }
  };

  const handlePlayAll = () => {
    if (playlistTracks.length === 0) return;
    const firstPlayable = playlistTracks.find((t) => t.status !== 'missing');
    if (!firstPlayable) {
      alert('清單內所有曲目的音訊檔案均遺失，無法播放。');
      return;
    }
    playTrack(firstPlayable, playlistTracks);
  };

  const handlePlaySingle = (track: Track) => {
    if (track.status === 'missing') {
      alert(`曲目「${track.title}」之實體音檔已遺失或移動，無法播放。`);
      return;
    }
    playTrack(track, playlistTracks);
  };

  const handleRemoveTrack = async (trackId: string, e: React.MouseEvent) => {
    e.stopPropagation();
    if (!selectedPlaylist) return;
    try {
      await onRemoveTrackFromPlaylist(selectedPlaylist.id, trackId);
      setPlaylistTracks((prev) => prev.filter((t) => t.id !== trackId));
    } catch (e) {
      console.error('Failed to remove track from playlist:', e);
    }
  };

  const formatDuration = (ms: number) => {
    const mins = Math.floor(ms / 60000);
    const secs = Math.floor((ms % 60000) / 1000);
    return `${mins}:${secs.toString().padStart(2, '0')}`;
  };

  const totalDurationMs = playlistTracks.reduce((acc, cur) => acc + cur.duration_ms, 0);

  // If a playlist is selected, render the Playlist Detail View
  if (selectedPlaylist) {
    return (
      <div className="flex flex-col h-full overflow-hidden p-6 space-y-4">
        {/* Detail Header */}
        <div className="bg-slate-900/80 border border-slate-800/80 p-5 rounded-2xl shrink-0 space-y-3">
          <div className="flex items-center justify-between">
            <button
              onClick={() => setSelectedPlaylist(null)}
              className="flex items-center gap-1.5 px-3 py-1.5 rounded-xl bg-slate-800 hover:bg-slate-700 text-slate-300 text-xs font-medium transition"
            >
              <ArrowLeft className="w-3.5 h-3.5" />
              <span>返回清單列表</span>
            </button>

            <button
              disabled={playlistTracks.length === 0}
              onClick={handlePlayAll}
              className="flex items-center gap-2 px-4 py-2 rounded-xl bg-gradient-to-r from-indigo-500 to-indigo-600 hover:from-indigo-600 hover:to-indigo-700 text-white text-xs font-semibold shadow-md shadow-indigo-600/20 active:scale-95 transition disabled:opacity-40"
            >
              <Play className="w-4 h-4 fill-current" />
              <span>播放整份清單</span>
            </button>
          </div>

          <div className="flex items-start gap-4 pt-1">
            <div className="w-16 h-16 rounded-2xl bg-gradient-to-br from-indigo-600/30 to-purple-600/20 border border-indigo-500/30 flex items-center justify-center shrink-0">
              <Disc3 className="w-8 h-8 text-indigo-400" />
            </div>
            <div className="min-w-0 flex-1">
              <h1 className="text-xl font-bold text-white tracking-tight truncate">
                {selectedPlaylist.name}
              </h1>
              <p className="text-xs text-slate-400 mt-1 line-clamp-2">
                {selectedPlaylist.description || '無描述說明'}
              </p>
              <div className="flex items-center gap-3 mt-2 text-[11px] text-slate-500">
                <span className="font-mono text-indigo-300 font-medium">
                  {playlistTracks.length} 首素材
                </span>
                <span>•</span>
                <span className="flex items-center gap-1">
                  <Clock className="w-3 h-3" />
                  {formatDuration(totalDurationMs)}
                </span>
                <span>•</span>
                <span>建立於 {new Date(selectedPlaylist.created_at).toLocaleDateString()}</span>
              </div>
            </div>
          </div>
        </div>

        {/* Tracks Table */}
        <div className="flex-1 overflow-y-auto bg-slate-900/60 border border-slate-800/80 rounded-3xl custom-scrollbar">
          {loadingTracks ? (
            <div className="flex items-center justify-center h-full p-12 text-slate-500 text-xs">
              正在載入清單曲目...
            </div>
          ) : playlistTracks.length === 0 ? (
            <div className="flex flex-col items-center justify-center h-full p-12 text-slate-500 gap-2">
              <Music className="w-8 h-8 opacity-30" />
              <p className="text-sm font-medium">此播放清單尚無曲目</p>
              <p className="text-xs max-w-sm text-center">
                請前往「全部音樂」頁面，勾選或在曲目操作中點擊「加入播放清單」將素材納入此清單。
              </p>
            </div>
          ) : (
            <table className="w-full text-left border-collapse text-xs">
              <thead className="sticky top-0 bg-slate-950/90 backdrop-blur-md border-b border-slate-800 text-slate-400 font-medium z-10">
                <tr>
                  <th className="py-3 px-3 w-12 text-center">#</th>
                  <th className="py-3 px-3">標題</th>
                  <th className="py-3 px-3">作者 / 歌手</th>
                  <th className="py-3 px-3">素材類型</th>
                  <th className="py-3 px-3">格式</th>
                  <th className="py-3 px-3">時長</th>
                  <th className="py-3 px-3">檔案狀態</th>
                  <th className="py-3 px-4 text-right">操作</th>
                </tr>
              </thead>
              <tbody className="divide-y divide-slate-800/40">
                {playlistTracks.map((track, idx) => {
                  const isCurrent = currentTrack?.id === track.id;
                  const isMissing = track.status === 'missing';

                  return (
                    <tr
                      key={track.id}
                      onDoubleClick={() => handlePlaySingle(track)}
                      className={`group hover:bg-slate-800/50 transition cursor-pointer ${
                        isCurrent ? 'bg-indigo-950/30' : ''
                      } ${isMissing ? 'opacity-70' : ''}`}
                    >
                      {/* Sequence Index / Play */}
                      <td className="py-2.5 px-3 text-center">
                        <button
                          onClick={() => handlePlaySingle(track)}
                          className="text-slate-400 hover:text-white"
                        >
                          {isCurrent && isPlaying ? (
                            <Volume2 className="w-3.5 h-3.5 text-indigo-400 animate-pulse mx-auto" />
                          ) : (
                            <>
                              <span className="group-hover:hidden text-slate-500 font-mono text-[11px]">
                                {idx + 1}
                              </span>
                              <Play className="w-3.5 h-3.5 hidden group-hover:block mx-auto text-indigo-400 fill-current" />
                            </>
                          )}
                        </button>
                      </td>

                      {/* Title */}
                      <td className="py-2.5 px-3 font-medium text-white max-w-[200px] truncate">
                        <span className={isCurrent ? 'text-indigo-300 font-bold' : ''}>
                          {track.title}
                        </span>
                      </td>

                      {/* Artist */}
                      <td className="py-2.5 px-3 text-slate-400 max-w-[140px] truncate">
                        {track.artist || '—'}
                      </td>

                      {/* Material Type */}
                      <td className="py-2.5 px-3">
                        <span className="px-2 py-0.5 rounded-full bg-slate-800 text-slate-300 border border-slate-700/60 font-medium text-[10px]">
                          {track.material_type}
                        </span>
                      </td>

                      {/* Format */}
                      <td className="py-2.5 px-3 font-mono">
                        <span className="px-1.5 py-0.5 rounded bg-slate-800 text-indigo-300 font-semibold text-[10px]">
                          {track.format}
                        </span>
                      </td>

                      {/* Duration */}
                      <td className="py-2.5 px-3 font-mono text-slate-400">
                        {formatDuration(track.duration_ms)}
                      </td>

                      {/* Status */}
                      <td className="py-2.5 px-3">
                        {isMissing ? (
                          <span className="text-[10px] px-2 py-0.5 rounded-full bg-rose-500/10 text-rose-400 border border-rose-500/30 flex items-center gap-1 w-fit">
                            <AlertCircle className="w-2.5 h-2.5" /> 檔案遺失
                          </span>
                        ) : (
                          <span className="text-[10px] px-2 py-0.5 rounded-full bg-emerald-500/10 text-emerald-400 border border-emerald-500/30">
                            正常
                          </span>
                        )}
                      </td>

                      {/* Actions */}
                      <td className="py-2.5 px-4 text-right">
                        <div className="flex items-center justify-end gap-1">
                          <button
                            onClick={() => handlePlaySingle(track)}
                            className="p-1.5 rounded-lg text-slate-400 hover:text-white hover:bg-slate-800 transition"
                            title="播放此曲目"
                          >
                            <Play className="w-3.5 h-3.5 fill-current" />
                          </button>
                          <button
                            onClick={(e) => handleRemoveTrack(track.id, e)}
                            className="p-1.5 rounded-lg text-slate-500 hover:text-rose-400 hover:bg-slate-800 transition"
                            title="從此清單移除 (不刪除音樂庫或實體檔案)"
                          >
                            <X className="w-3.5 h-3.5" />
                          </button>
                        </div>
                      </td>
                    </tr>
                  );
                })}
              </tbody>
            </table>
          )}
        </div>
      </div>
    );
  }

  // Otherwise, render the Playlists Cards Grid View
  return (
    <div className="p-8 space-y-6 overflow-y-auto h-full custom-scrollbar">
      {/* Header */}
      <div className="flex items-center justify-between">
        <div>
          <h1 className="text-2xl font-bold text-white tracking-tight flex items-center gap-2">
            <ListMusic className="w-6 h-6 text-indigo-400" />
            <span>播放清單與素材分類</span>
          </h1>
          <p className="text-xs text-slate-400 mt-1">
            建立工作清單、專案配樂集或情緒分類。已儲存清單與播放佇列完全分離，安全不互相干擾。
          </p>
        </div>

        <button
          onClick={() => setShowCreateModal(true)}
          className="flex items-center gap-2 px-4 py-2 rounded-xl bg-gradient-to-r from-indigo-500 to-indigo-600 hover:from-indigo-600 hover:to-indigo-700 text-white text-xs font-semibold shadow-md shadow-indigo-600/20 active:scale-95 transition"
        >
          <Plus className="w-4 h-4" />
          <span>建立新清單</span>
        </button>
      </div>

      {/* Grid of Playlists */}
      {playlists.length === 0 ? (
        <div className="bg-slate-900/60 border border-slate-800 rounded-3xl p-12 text-center text-slate-500 text-xs">
          目前尚未建立任何播放清單。點擊右上角「建立新清單」開始規劃您的專案素材集。
        </div>
      ) : (
        <div className="grid grid-cols-1 sm:grid-cols-2 md:grid-cols-3 lg:grid-cols-4 gap-4">
          {playlists.map((pl) => (
            <div
              key={pl.id}
              onClick={() => setSelectedPlaylist(pl)}
              className="group bg-slate-900/70 border border-slate-800 hover:border-indigo-500/50 rounded-2xl p-4 flex flex-col justify-between transition shadow-sm hover:shadow-indigo-500/10 cursor-pointer"
            >
              <div>
                <div className="relative aspect-video w-full rounded-xl bg-slate-950 border border-slate-800 overflow-hidden mb-3 flex items-center justify-center">
                  <Disc3 className="w-10 h-10 text-indigo-500/40 group-hover:scale-110 group-hover:text-indigo-400 transition" />
                  
                  {/* Quick Play button overlay */}
                  <div
                    onClick={(e) => handleQuickPlayPlaylist(pl, e)}
                    className="absolute inset-0 bg-black/40 opacity-0 group-hover:opacity-100 flex items-center justify-center transition"
                    title="立即播放整份清單"
                  >
                    <div className="w-10 h-10 rounded-full bg-indigo-600 hover:bg-indigo-500 text-white flex items-center justify-center shadow-lg transform active:scale-90 transition">
                      <Play className="w-5 h-5 fill-current ml-0.5" />
                    </div>
                  </div>

                  <span className="absolute bottom-2 right-2 px-2 py-0.5 rounded text-[10px] font-mono font-medium bg-slate-900/90 text-slate-300 border border-slate-800">
                    {pl.track_count} 首素材
                  </span>
                </div>
                <h3 className="font-bold text-sm text-white truncate group-hover:text-indigo-300 transition">
                  {pl.name}
                </h3>
                <p className="text-xs text-slate-400 truncate mt-1">
                  {pl.description || '無描述說明'}
                </p>
              </div>

              <div className="mt-4 pt-3 border-t border-slate-800/80 flex items-center justify-between">
                <span className="text-[10px] text-slate-500">
                  {new Date(pl.created_at).toLocaleDateString()}
                </span>
                <div className="flex items-center gap-1">
                  <button
                    onClick={(e) => {
                      e.stopPropagation();
                      onDeletePlaylist(pl.id);
                    }}
                    className="p-1.5 rounded-lg text-slate-500 hover:text-rose-400 transition"
                    title="刪除播放清單 (不刪除曲目)"
                  >
                    <Trash2 className="w-3.5 h-3.5" />
                  </button>
                </div>
              </div>
            </div>
          ))}
        </div>
      )}

      {/* Create Modal */}
      {showCreateModal && (
        <div className="fixed inset-0 z-50 bg-black/70 backdrop-blur-sm flex items-center justify-center p-4">
          <div className="bg-slate-900 border border-slate-800 rounded-3xl p-6 w-full max-w-md shadow-2xl">
            <h2 className="text-lg font-bold text-white mb-4">建立新播放清單</h2>
            <form onSubmit={handleCreate} className="space-y-4">
              <div>
                <label className="block text-xs font-medium text-slate-400 mb-1">
                  清單名稱 *
                </label>
                <input
                  type="text"
                  required
                  value={newTitle}
                  onChange={(e) => setNewTitle(e.target.value)}
                  placeholder="例如: 動作遊戲戰鬥 BGM 集、Vlog 背景音"
                  className="w-full px-3 py-2 bg-slate-950 border border-slate-800 rounded-xl text-xs text-slate-200 focus:outline-none focus:border-indigo-500"
                />
              </div>
              <div>
                <label className="block text-xs font-medium text-slate-400 mb-1">
                  備註與用途說明
                </label>
                <textarea
                  rows={3}
                  value={newDesc}
                  onChange={(e) => setNewDesc(e.target.value)}
                  placeholder="備註專案授權範圍或風格需求..."
                  className="w-full px-3 py-2 bg-slate-950 border border-slate-800 rounded-xl text-xs text-slate-200 focus:outline-none focus:border-indigo-500"
                />
              </div>
              <div className="flex items-center justify-end gap-3 pt-2">
                <button
                  type="button"
                  onClick={() => setShowCreateModal(false)}
                  className="px-4 py-2 rounded-xl bg-slate-800 text-slate-300 text-xs hover:bg-slate-700 transition"
                >
                  取消
                </button>
                <button
                  type="submit"
                  className="px-4 py-2 rounded-xl bg-indigo-600 hover:bg-indigo-700 text-white text-xs font-semibold shadow-md transition"
                >
                  確認建立
                </button>
              </div>
            </form>
          </div>
        </div>
      )}
    </div>
  );
};
