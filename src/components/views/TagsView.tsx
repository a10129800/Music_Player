import React, { useState } from 'react';
import { Tags, Plus, Trash2, Edit2, Check, Sparkles } from 'lucide-react';
import { Tag } from '../../types';
import { Language, translations } from '../../i18n';

interface TagsViewProps {
  tags: Tag[];
  onCreateTag: (name: string, category: Tag['category'], color: string) => void;
  onUpdateTag: (id: string, name: string, category: Tag['category'], color: string) => void;
  onDeleteTag: (id: string) => void;
  lang: Language;
}

export const TagsView: React.FC<TagsViewProps> = ({
  tags,
  onCreateTag,
  onUpdateTag,
  onDeleteTag,
  lang,
}) => {
  const t = translations[lang];

  const [showCreateModal, setShowCreateModal] = useState(false);
  const [tagName, setTagName] = useState('');
  const [tagCategory, setTagCategory] = useState<Tag['category']>('Emotion');
  const [tagColor, setTagColor] = useState('#6366f1');

  const categories: Tag['category'][] = ['Emotion', 'Scene', 'Genre', 'Custom'];
  const categoryNames: Record<Tag['category'], string> = {
    Emotion: '情緒標籤 (Emotion)',
    Scene: '場景標籤 (Scene)',
    Genre: '曲風標籤 (Genre)',
    Custom: '自訂與 AI 標籤 (Custom)',
  };

  const handleCreate = (e: React.FormEvent) => {
    e.preventDefault();
    if (!tagName.trim()) return;
    onCreateTag(tagName.trim(), tagCategory, tagColor);
    setTagName('');
    setShowCreateModal(false);
  };

  return (
    <div className="p-8 space-y-6 overflow-y-auto h-full custom-scrollbar">
      {/* Header */}
      <div className="flex items-center justify-between">
        <div>
          <h1 className="text-2xl font-bold text-white tracking-tight flex items-center gap-2">
            <Tags className="w-6 h-6 text-indigo-400" />
            <span>標籤庫分類管理</span>
          </h1>
          <p className="text-xs text-slate-400 mt-1">
            混合式標籤架構：支援情緒、場景、曲風與自訂標籤，一首素材可多標籤關聯。
          </p>
        </div>

        <button
          onClick={() => setShowCreateModal(true)}
          className="flex items-center gap-2 px-4 py-2 rounded-xl bg-gradient-to-r from-indigo-500 to-indigo-600 hover:from-indigo-600 hover:to-indigo-700 text-white text-xs font-semibold shadow-md shadow-indigo-600/20 active:scale-95 transition"
        >
          <Plus className="w-4 h-4" />
          <span>建立新標籤</span>
        </button>
      </div>

      {/* Categories */}
      <div className="space-y-6">
        {categories.map((cat) => {
          const catTags = tags.filter((tg) => tg.category === cat);
          return (
            <div key={cat} className="bg-slate-900/60 border border-slate-800 rounded-3xl p-6">
              <h2 className="text-sm font-bold text-white mb-4 flex items-center gap-2">
                <span className="w-2.5 h-2.5 rounded-full bg-indigo-500" />
                <span>{categoryNames[cat]}</span>
                <span className="text-xs font-normal text-slate-500 font-mono">
                  ({catTags.length})
                </span>
              </h2>

              <div className="flex flex-wrap gap-2.5">
                {catTags.map((tg) => (
                  <div
                    key={tg.id}
                    className="group flex items-center gap-2 px-3 py-1.5 rounded-xl border transition shadow-sm"
                    style={{
                      backgroundColor: `${tg.color}15`,
                      borderColor: `${tg.color}40`,
                      color: tg.color,
                    }}
                  >
                    <span className="text-xs font-semibold">{tg.name}</span>
                    <button
                      onClick={() => onDeleteTag(tg.id)}
                      className="opacity-0 group-hover:opacity-100 p-0.5 hover:text-rose-400 transition"
                      title="刪除標籤"
                    >
                      <Trash2 className="w-3 h-3" />
                    </button>
                  </div>
                ))}
              </div>
            </div>
          );
        })}
      </div>

      {/* Create Modal */}
      {showCreateModal && (
        <div className="fixed inset-0 z-50 bg-black/70 backdrop-blur-sm flex items-center justify-center p-4">
          <div className="bg-slate-900 border border-slate-800 rounded-3xl p-6 w-full max-w-sm shadow-2xl">
            <h2 className="text-base font-bold text-white mb-4">建立素材標籤</h2>
            <form onSubmit={handleCreate} className="space-y-4">
              <div>
                <label className="block text-xs font-medium text-slate-400 mb-1">
                  標籤名稱 *
                </label>
                <input
                  type="text"
                  required
                  value={tagName}
                  onChange={(e) => setTagName(e.target.value)}
                  placeholder="例如: 史詩, 轉場, 8-Bit, Suno"
                  className="w-full px-3 py-2 bg-slate-950 border border-slate-800 rounded-xl text-xs text-slate-200 focus:outline-none focus:border-indigo-500"
                />
              </div>

              <div>
                <label className="block text-xs font-medium text-slate-400 mb-1">
                  標籤分類
                </label>
                <select
                  value={tagCategory}
                  onChange={(e) => setTagCategory(e.target.value as Tag['category'])}
                  className="w-full px-3 py-2 bg-slate-950 border border-slate-800 rounded-xl text-xs text-slate-200 focus:outline-none focus:border-indigo-500"
                >
                  <option value="Emotion">情緒 (Emotion)</option>
                  <option value="Scene">場景 (Scene)</option>
                  <option value="Genre">曲風 (Genre)</option>
                  <option value="Custom">自訂 / AI (Custom)</option>
                </select>
              </div>

              <div>
                <label className="block text-xs font-medium text-slate-400 mb-1">
                  標籤色彩
                </label>
                <div className="flex items-center gap-2">
                  <input
                    type="color"
                    value={tagColor}
                    onChange={(e) => setTagColor(e.target.value)}
                    className="w-10 h-8 rounded-lg cursor-pointer bg-transparent border-0"
                  />
                  <span className="font-mono text-xs text-slate-400">{tagColor}</span>
                </div>
              </div>

              <div className="flex items-center justify-end gap-3 pt-3">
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
                  建立標籤
                </button>
              </div>
            </form>
          </div>
        </div>
      )}
    </div>
  );
};
