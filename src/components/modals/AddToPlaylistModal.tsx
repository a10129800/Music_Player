import React, { useState } from 'react';
import { ListPlus, Plus, Check, AlertCircle, X, Disc3, Loader2 } from 'lucide-react';
import { Playlist } from '../../types';

interface AddToPlaylistModalProps {
  isOpen: boolean;
  onClose: () => void;
  trackIds: string[];
  playlists: Playlist[];
  onAddToPlaylist: (playlistId: string, trackIds: string[]) => Promise<number>;
  onCreateAndAdd: (name: string, desc: string | undefined, trackIds: string[]) => Promise<Playlist>;
}

export const AddToPlaylistModal: React.FC<AddToPlaylistModalProps> = ({
  isOpen,
  onClose,
  trackIds,
  playlists,
  onAddToPlaylist,
  onCreateAndAdd,
}) => {
  const [mode, setMode] = useState<'select' | 'create'>(playlists.length > 0 ? 'select' : 'create');
  const [selectedPlaylistId, setSelectedPlaylistId] = useState<string>(playlists[0]?.id || '');
  const [newTitle, setNewTitle] = useState('');
  const [newDesc, setNewDesc] = useState('');
  const [isSubmitting, setIsSubmitting] = useState(false);
  const [feedback, setFeedback] = useState<{ type: 'success' | 'error'; message: string } | null>(null);

  if (!isOpen) return null;

  const handleSelectSubmit = async (e: React.FormEvent) => {
    e.preventDefault();
    if (!selectedPlaylistId) {
      setFeedback({ type: 'error', message: '請選擇一個播放清單' });
      return;
    }

    setIsSubmitting(true);
    setFeedback(null);
    try {
      const count = await onAddToPlaylist(selectedPlaylistId, trackIds);
      const targetPl = playlists.find((p) => p.id === selectedPlaylistId);
      setFeedback({
        type: 'success',
        message: `成功將 ${count} 首曲目加入清單「${targetPl?.name || ''}」！`,
      });
      setTimeout(() => {
        onClose();
      }, 1000);
    } catch (err) {
      setFeedback({
        type: 'error',
        message: `加入失敗: ${err instanceof Error ? err.message : String(err)}`,
      });
    } finally {
      setIsSubmitting(false);
    }
  };

  const handleCreateSubmit = async (e: React.FormEvent) => {
    e.preventDefault();
    if (!newTitle.trim()) {
      setFeedback({ type: 'error', message: '請輸入清單名稱' });
      return;
    }

    setIsSubmitting(true);
    setFeedback(null);
    try {
      const pl = await onCreateAndAdd(newTitle.trim(), newDesc.trim() || undefined, trackIds);
      setFeedback({
        type: 'success',
        message: `成功建立清單「${pl.name}」並加入 ${trackIds.length} 首曲目！`,
      });
      setTimeout(() => {
        onClose();
      }, 1000);
    } catch (err) {
      setFeedback({
        type: 'error',
        message: `建立失敗: ${err instanceof Error ? err.message : String(err)}`,
      });
    } finally {
      setIsSubmitting(false);
    }
  };

  return (
    <div className="fixed inset-0 z-50 bg-black/75 backdrop-blur-sm flex items-center justify-center p-4">
      <div className="bg-slate-900 border border-slate-800 rounded-3xl p-6 w-full max-w-md shadow-2xl space-y-4">
        {/* Header */}
        <div className="flex items-center justify-between pb-3 border-b border-slate-800">
          <div className="flex items-center gap-2.5">
            <div className="w-8 h-8 rounded-xl bg-indigo-500/10 border border-indigo-500/20 flex items-center justify-center text-indigo-400">
              <ListPlus className="w-4 h-4" />
            </div>
            <div>
              <h2 className="text-sm font-bold text-white">加入播放清單</h2>
              <p className="text-[11px] text-slate-400">已選取 {trackIds.length} 首音訊素材</p>
            </div>
          </div>
          <button
            onClick={onClose}
            className="p-1 rounded-lg text-slate-500 hover:text-white transition"
          >
            <X className="w-4 h-4" />
          </button>
        </div>

        {/* Tab switch */}
        <div className="flex items-center bg-slate-950 border border-slate-800 rounded-xl p-1 gap-1 text-xs">
          <button
            type="button"
            disabled={playlists.length === 0}
            onClick={() => {
              setMode('select');
              setFeedback(null);
            }}
            className={`flex-1 py-1.5 rounded-lg font-medium transition ${
              mode === 'select'
                ? 'bg-indigo-600 text-white shadow-sm'
                : 'text-slate-400 hover:text-slate-200 disabled:opacity-40'
            }`}
          >
            現有清單 ({playlists.length})
          </button>
          <button
            type="button"
            onClick={() => {
              setMode('create');
              setFeedback(null);
            }}
            className={`flex-1 py-1.5 rounded-lg font-medium transition ${
              mode === 'create'
                ? 'bg-indigo-600 text-white shadow-sm'
                : 'text-slate-400 hover:text-slate-200'
            }`}
          >
            ＋ 建立新清單並加入
          </button>
        </div>

        {/* Feedback alert */}
        {feedback && (
          <div
            className={`p-3 rounded-xl border text-xs flex items-center gap-2 ${
              feedback.type === 'success'
                ? 'bg-emerald-500/10 border-emerald-500/30 text-emerald-300'
                : 'bg-rose-500/10 border-rose-500/30 text-rose-300'
            }`}
          >
            {feedback.type === 'success' ? (
              <Check className="w-4 h-4 shrink-0 text-emerald-400" />
            ) : (
              <AlertCircle className="w-4 h-4 shrink-0 text-rose-400" />
            )}
            <span>{feedback.message}</span>
          </div>
        )}

        {/* Mode: Select existing playlist */}
        {mode === 'select' && (
          <form onSubmit={handleSelectSubmit} className="space-y-4">
            <div className="space-y-2 max-h-56 overflow-y-auto custom-scrollbar pr-1">
              {playlists.map((pl) => {
                const isSelected = selectedPlaylistId === pl.id;
                return (
                  <div
                    key={pl.id}
                    onClick={() => setSelectedPlaylistId(pl.id)}
                    className={`flex items-center justify-between p-3 rounded-xl border cursor-pointer transition ${
                      isSelected
                        ? 'bg-indigo-950/60 border-indigo-500 text-white'
                        : 'bg-slate-950/60 border-slate-800 text-slate-300 hover:border-slate-700'
                    }`}
                  >
                    <div className="flex items-center gap-2.5 overflow-hidden">
                      <Disc3
                        className={`w-4 h-4 shrink-0 ${
                          isSelected ? 'text-indigo-400' : 'text-slate-500'
                        }`}
                      />
                      <div className="truncate">
                        <div className="text-xs font-semibold truncate">{pl.name}</div>
                        {pl.description && (
                          <div className="text-[10px] text-slate-500 truncate">{pl.description}</div>
                        )}
                      </div>
                    </div>
                    <span className="text-[10px] font-mono px-2 py-0.5 rounded bg-slate-900 border border-slate-800 text-slate-400 shrink-0">
                      {pl.track_count} 首
                    </span>
                  </div>
                );
              })}
            </div>

            <div className="flex items-center justify-end gap-2.5 pt-2 border-t border-slate-800/80">
              <button
                type="button"
                onClick={onClose}
                className="px-4 py-2 rounded-xl bg-slate-800 text-slate-300 text-xs hover:bg-slate-700 transition"
              >
                取消
              </button>
              <button
                type="submit"
                disabled={isSubmitting || !selectedPlaylistId}
                className="flex items-center gap-1.5 px-4 py-2 rounded-xl bg-indigo-600 hover:bg-indigo-700 text-white text-xs font-semibold shadow-md transition disabled:opacity-50"
              >
                {isSubmitting ? <Loader2 className="w-3.5 h-3.5 animate-spin" /> : <Check className="w-3.5 h-3.5" />}
                <span>確認加入</span>
              </button>
            </div>
          </form>
        )}

        {/* Mode: Create new playlist and add */}
        {mode === 'create' && (
          <form onSubmit={handleCreateSubmit} className="space-y-3">
            <div>
              <label className="block text-xs font-medium text-slate-400 mb-1">清單名稱 *</label>
              <input
                type="text"
                required
                value={newTitle}
                onChange={(e) => setNewTitle(e.target.value)}
                placeholder="例如: 動作遊戲配樂、賽博龐克風格"
                className="w-full px-3 py-2 bg-slate-950 border border-slate-800 rounded-xl text-xs text-slate-200 focus:outline-none focus:border-indigo-500"
              />
            </div>
            <div>
              <label className="block text-xs font-medium text-slate-400 mb-1">備註說明</label>
              <textarea
                rows={2}
                value={newDesc}
                onChange={(e) => setNewDesc(e.target.value)}
                placeholder="簡述此清單的用途或專案名稱..."
                className="w-full px-3 py-2 bg-slate-950 border border-slate-800 rounded-xl text-xs text-slate-200 focus:outline-none focus:border-indigo-500"
              />
            </div>

            <div className="flex items-center justify-end gap-2.5 pt-2 border-t border-slate-800/80">
              <button
                type="button"
                onClick={onClose}
                className="px-4 py-2 rounded-xl bg-slate-800 text-slate-300 text-xs hover:bg-slate-700 transition"
              >
                取消
              </button>
              <button
                type="submit"
                disabled={isSubmitting || !newTitle.trim()}
                className="flex items-center gap-1.5 px-4 py-2 rounded-xl bg-indigo-600 hover:bg-indigo-700 text-white text-xs font-semibold shadow-md transition disabled:opacity-50"
              >
                {isSubmitting ? <Loader2 className="w-3.5 h-3.5 animate-spin" /> : <Plus className="w-3.5 h-3.5" />}
                <span>建立並加入</span>
              </button>
            </div>
          </form>
        )}
      </div>
    </div>
  );
};
