import React, { useEffect, useState } from 'react';
import {
  X,
  Save,
  FileCheck,
  Shield,
  Sparkles,
  GitBranch,
  FolderGit2,
  AlertTriangle,
  Plus,
  Star,
  Check,
} from 'lucide-react';
import { invoke } from '@tauri-apps/api/core';
import { ProjectUsage, Tag, Track, TrackVersion, WriteBackPreview } from '../../types';
import { Language, translations } from '../../i18n';
import {
  buildTrackMetadataPatchInput,
  formatPositiveIntInput,
} from '../../utils/trackMetadataEdit';

interface TrackDetailModalProps {
  track: Track;
  allTags: Tag[];
  onClose: () => void;
  onUpdateTrack: (updated: Track) => void;
  lang: Language;
}

export const TrackDetailModal: React.FC<TrackDetailModalProps> = ({
  track,
  allTags,
  onClose,
  onUpdateTrack,
  lang,
}) => {
  const t = translations[lang];

  const [activeTab, setActiveTab] = useState<'metadata' | 'versions' | 'projects' | 'writeback'>('metadata');

  // Form fields
  const [title, setTitle] = useState(track.title);
  const [artist, setArtist] = useState(track.artist || '');
  const [album, setAlbum] = useState(track.album || '');
  const [albumArtist, setAlbumArtist] = useState(track.album_artist || '');
  const [trackNumber, setTrackNumber] = useState(formatPositiveIntInput(track.track_number));
  const [discNumber, setDiscNumber] = useState(formatPositiveIntInput(track.disc_number));
  const [releaseYear, setReleaseYear] = useState(formatPositiveIntInput(track.release_year));
  const [materialType, setMaterialType] = useState(track.material_type);
  const [source, setSource] = useState(track.source);
  const [licenseType, setLicenseType] = useState(track.license_type);
  const [licenseUrl, setLicenseUrl] = useState(track.license_url || '');
  const [licenseProof, setLicenseProof] = useState(track.license_proof || '');
  const [aiTool, setAiTool] = useState(track.ai_tool || '');
  const [aiPrompt, setAiPrompt] = useState(track.ai_prompt || '');
  const [rating, setRating] = useState(track.rating);
  const [notes, setNotes] = useState(track.notes || '');
  const [isSaving, setIsSaving] = useState(false);
  const [saveError, setSaveError] = useState<string | null>(null);

  // Versions state
  const [versions, setVersions] = useState<TrackVersion[]>([]);
  const [newVersionName, setNewVersionName] = useState('');
  const [newVersionType, setNewVersionType] = useState<TrackVersion['version_type']>('modified');
  const [newVersionPath, setNewVersionPath] = useState('');

  // Projects state
  const [projectUsages, setProjectUsages] = useState<ProjectUsage[]>([]);
  const [newProjectName, setNewProjectName] = useState('');
  const [newProjectRole, setNewProjectRole] = useState('');

  // Write-back state
  const [writeBackPreview, setWriteBackPreview] = useState<WriteBackPreview | null>(null);
  const [isWritingBack, setIsWritingBack] = useState(false);
  const [writeBackResult, setWriteBackResult] = useState<string | null>(null);

  // Load versions & projects
  useEffect(() => {
    invoke<TrackVersion[]>('get_track_versions_cmd', { trackId: track.id })
      .then(setVersions)
      .catch(console.error);

    invoke<ProjectUsage[]>('get_project_usages_cmd', { trackId: track.id })
      .then(setProjectUsages)
      .catch(console.error);
  }, [track.id]);

  // Save to SQLite
  const handleSaveMetadata = async () => {
    const built = buildTrackMetadataPatchInput(track, {
      title,
      artist,
      album,
      albumArtist,
      trackNumber,
      discNumber,
      releaseYear,
    });
    if (!built.ok) {
      setSaveError(built.error);
      return;
    }

    setSaveError(null);
    setIsSaving(true);
    try {
      const updatedTrack = (await invoke('update_track_metadata', {
        id: track.id,
        title: built.payload.title,
        artist: built.payload.artist,
        album: built.payload.album,
        albumArtist: built.payload.albumArtist,
        trackNumber: built.payload.trackNumber,
        discNumber: built.payload.discNumber,
        releaseYear: built.payload.releaseYear,
        materialType,
        source,
        licenseType,
        licenseUrl: licenseUrl.trim() || null,
        licenseProof: licenseProof.trim() || null,
        aiTool: aiTool.trim() || null,
        aiPrompt: aiPrompt.trim() || null,
        aiDate: null,
        rating,
        notes: notes.trim() || null,
      })) as Track;

      onUpdateTrack(updatedTrack);
      onClose();
    } catch (e) {
      console.error('Failed to update metadata:', e);
      setSaveError(`儲存失敗: ${String(e)}`);
    } finally {
      setIsSaving(false);
    }
  };

  // Add version
  const handleAddVersion = async (e: React.FormEvent) => {
    e.preventDefault();
    if (!newVersionName.trim() || !newVersionPath.trim()) return;

    try {
      const v = await invoke<TrackVersion>('add_track_version_cmd', {
        trackId: track.id,
        versionType: newVersionType,
        versionName: newVersionName.trim(),
        filePath: newVersionPath.trim(),
        notes: null,
        isPrimary: false,
      });
      setVersions((prev) => [v, ...prev]);
      setNewVersionName('');
      setNewVersionPath('');
    } catch (e) {
      console.error('Failed to add version:', e);
    }
  };

  // Add project usage
  const handleAddProject = async (e: React.FormEvent) => {
    e.preventDefault();
    if (!newProjectName.trim()) return;

    try {
      const pu = await invoke<ProjectUsage>('add_project_usage_cmd', {
        trackId: track.id,
        projectName: newProjectName.trim(),
        projectRole: newProjectRole.trim() || null,
        notes: null,
      });
      setProjectUsages((prev) => [pu, ...prev]);
      setNewProjectName('');
      setNewProjectRole('');
    } catch (e) {
      console.error('Failed to add project usage:', e);
    }
  };

  // Prepare write-back preview
  const handleOpenWriteBack = async () => {
    try {
      const preview = await invoke<WriteBackPreview>('preview_write_back', { trackId: track.id });
      setWriteBackPreview(preview);
      setActiveTab('writeback');
    } catch (e) {
      console.error('Failed to preview write-back:', e);
    }
  };

  // Execute safe write-back
  const handleExecuteWriteBack = async () => {
    setIsWritingBack(true);
    setWriteBackResult(null);

    try {
      const newSha = await invoke<string>('execute_write_back', {
        trackId: track.id,
        title,
        artist: artist.trim() || null,
        album: album.trim() || null,
      });
      setWriteBackResult(`寫回成功！原始音檔已通過校驗並更新，新 SHA-256: ${newSha}`);
      onUpdateTrack({
        ...track,
        title,
        artist: artist.trim() || null,
        album: album.trim() || null,
        sha256: newSha,
      });
    } catch (err: unknown) {
      setWriteBackResult(`寫回失敗: ${String(err)}。原始音檔已安全復原。`);
    } finally {
      setIsWritingBack(false);
    }
  };

  return (
    <div className="fixed inset-0 z-50 bg-black/75 backdrop-blur-md flex items-center justify-center p-4">
      <div className="bg-slate-900 border border-slate-800 rounded-3xl w-full max-w-2xl max-h-[90vh] flex flex-col shadow-2xl overflow-hidden">
        {/* Top Header */}
        <div className="flex items-center justify-between px-6 py-4 border-b border-slate-800 shrink-0">
          <div className="flex items-center gap-2">
            <h2 className="text-base font-bold text-white">編輯素材中繼資料與版本</h2>
            <span className="text-xs px-2 py-0.5 rounded font-mono bg-slate-800 text-indigo-300">
              {track.format}
            </span>
          </div>
          <button onClick={onClose} className="p-1 rounded-lg text-slate-400 hover:text-white">
            <X className="w-5 h-5" />
          </button>
        </div>

        {/* Tab switcher */}
        <div className="flex items-center gap-2 px-6 pt-3 border-b border-slate-800/80 bg-slate-950/40 shrink-0 text-xs">
          <button
            onClick={() => setActiveTab('metadata')}
            className={`pb-2.5 px-3 font-semibold border-b-2 transition ${
              activeTab === 'metadata'
                ? 'border-indigo-500 text-white'
                : 'border-transparent text-slate-400 hover:text-slate-200'
            }`}
          >
            基礎與進階屬性
          </button>
          <button
            onClick={() => setActiveTab('versions')}
            className={`pb-2.5 px-3 font-semibold border-b-2 transition ${
              activeTab === 'versions'
                ? 'border-indigo-500 text-white'
                : 'border-transparent text-slate-400 hover:text-slate-200'
            }`}
          >
            版本管理 ({versions.length})
          </button>
          <button
            onClick={() => setActiveTab('projects')}
            className={`pb-2.5 px-3 font-semibold border-b-2 transition ${
              activeTab === 'projects'
                ? 'border-indigo-500 text-white'
                : 'border-transparent text-slate-400 hover:text-slate-200'
            }`}
          >
            專案使用歷史 ({projectUsages.length})
          </button>
          <button
            onClick={handleOpenWriteBack}
            className={`pb-2.5 px-3 font-semibold border-b-2 transition ${
              activeTab === 'writeback'
                ? 'border-indigo-500 text-white'
                : 'border-transparent text-slate-400 hover:text-slate-200'
            }`}
          >
            寫回音檔標籤
          </button>
        </div>

        {/* Tab Body */}
        <div className="flex-1 overflow-y-auto p-6 space-y-4 custom-scrollbar text-xs">
          {activeTab === 'metadata' && (
            <div className="space-y-4">
              <div className="grid grid-cols-2 gap-4">
                <div>
                  <label className="block text-slate-400 font-medium mb-1">素材標題 *</label>
                  <input
                    type="text"
                    value={title}
                    onChange={(e) => setTitle(e.target.value)}
                    className="w-full px-3 py-2 bg-slate-950 border border-slate-800 rounded-xl text-white focus:outline-none focus:border-indigo-500"
                  />
                </div>
                <div>
                  <label className="block text-slate-400 font-medium mb-1">作者 / 歌手</label>
                  <input
                    type="text"
                    value={artist}
                    onChange={(e) => setArtist(e.target.value)}
                    className="w-full px-3 py-2 bg-slate-950 border border-slate-800 rounded-xl text-white focus:outline-none focus:border-indigo-500"
                  />
                </div>
              </div>

              <div className="p-3.5 rounded-2xl bg-slate-950/60 border border-slate-800/90 space-y-3">
                <div className="flex items-center justify-between gap-2">
                  <span className="font-semibold text-slate-300">專輯與發行資訊（僅更新資料庫，不改動音檔）</span>
                  <span className="text-[11px] text-slate-500">留白儲存將清除該欄位</span>
                </div>
                <div className="grid grid-cols-2 gap-3">
                  <div>
                    <label className="block text-slate-400 font-medium mb-1">專輯 (Album)</label>
                    <input
                      type="text"
                      value={album}
                      onChange={(e) => setAlbum(e.target.value)}
                      placeholder="留空歸類為獨立單曲"
                      className="w-full px-3 py-1.5 bg-slate-950 border border-slate-800 rounded-xl text-white focus:outline-none focus:border-indigo-500"
                    />
                  </div>
                  <div>
                    <label className="block text-slate-400 font-medium mb-1">專輯演出者 (Album Artist)</label>
                    <input
                      type="text"
                      value={albumArtist}
                      onChange={(e) => setAlbumArtist(e.target.value)}
                      placeholder="例如: Various Artists 或專輯主創"
                      className="w-full px-3 py-1.5 bg-slate-950 border border-slate-800 rounded-xl text-white focus:outline-none focus:border-indigo-500"
                    />
                  </div>
                </div>
                <div className="grid grid-cols-3 gap-3">
                  <div>
                    <label className="block text-slate-400 font-medium mb-1">音軌編號 (Track #)</label>
                    <input
                      type="text"
                      inputMode="numeric"
                      value={trackNumber}
                      onChange={(e) => setTrackNumber(e.target.value)}
                      placeholder="正整數"
                      className="w-full px-3 py-1.5 bg-slate-950 border border-slate-800 rounded-xl text-white focus:outline-none focus:border-indigo-500"
                    />
                  </div>
                  <div>
                    <label className="block text-slate-400 font-medium mb-1">碟片編號 (Disc #)</label>
                    <input
                      type="text"
                      inputMode="numeric"
                      value={discNumber}
                      onChange={(e) => setDiscNumber(e.target.value)}
                      placeholder="正整數"
                      className="w-full px-3 py-1.5 bg-slate-950 border border-slate-800 rounded-xl text-white focus:outline-none focus:border-indigo-500"
                    />
                  </div>
                  <div>
                    <label className="block text-slate-400 font-medium mb-1">發行年份 (Release Year)</label>
                    <input
                      type="text"
                      inputMode="numeric"
                      value={releaseYear}
                      onChange={(e) => setReleaseYear(e.target.value)}
                      placeholder="正整數"
                      className="w-full px-3 py-1.5 bg-slate-950 border border-slate-800 rounded-xl text-white focus:outline-none focus:border-indigo-500"
                    />
                  </div>
                </div>
              </div>

              <div className="grid grid-cols-3 gap-4">
                <div>
                  <label className="block text-slate-400 font-medium mb-1">素材類型</label>
                  <select
                    value={materialType}
                    onChange={(e) => setMaterialType(e.target.value)}
                    className="w-full px-3 py-2 bg-slate-950 border border-slate-800 rounded-xl text-white focus:outline-none focus:border-indigo-500"
                  >
                    <option value="一般歌曲">一般歌曲</option>
                    <option value="背景音樂 BGM">背景音樂 BGM</option>
                    <option value="音效 SFX">音效 SFX</option>
                    <option value="環境音">環境音</option>
                    <option value="影片配樂">影片配樂</option>
                    <option value="遊戲音樂">遊戲音樂</option>
                    <option value="演奏／純音樂">演奏／純音樂</option>
                  </select>
                </div>

                <div>
                  <label className="block text-slate-400 font-medium mb-1">素材來源</label>
                  <select
                    value={source}
                    onChange={(e) => setSource(e.target.value)}
                    className="w-full px-3 py-2 bg-slate-950 border border-slate-800 rounded-xl text-white focus:outline-none focus:border-indigo-500"
                  >
                    <option value="個人收藏">個人收藏</option>
                    <option value="網路下載">網路下載</option>
                    <option value="AI 生成">AI 生成</option>
                    <option value="遊戲音樂">遊戲音樂</option>
                    <option value="自行錄製">自行錄製</option>
                    <option value="自訂">自訂</option>
                  </select>
                </div>

                <div>
                  <label className="block text-slate-400 font-medium mb-1">評分 (1-5 星)</label>
                  <div className="flex items-center gap-1 py-1 text-amber-400">
                    {[1, 2, 3, 4, 5].map((star) => (
                      <button
                        key={star}
                        type="button"
                        onClick={() => setRating(star === rating ? 0 : star)}
                        className="p-1 hover:scale-110 transition"
                      >
                        <Star
                          className={`w-4 h-4 ${star <= rating ? 'fill-amber-400 text-amber-400' : 'text-slate-700'}`}
                        />
                      </button>
                    ))}
                  </div>
                </div>
              </div>

              {/* AI Generation Details */}
              <div className="p-4 rounded-2xl bg-indigo-950/20 border border-indigo-500/20 space-y-3">
                <span className="font-bold text-indigo-300 block flex items-center gap-1.5">
                  <Sparkles className="w-3.5 h-3.5" />
                  <span>AI 生成素材專屬資訊</span>
                </span>
                <div className="grid grid-cols-2 gap-3">
                  <div>
                    <label className="block text-slate-400 font-medium mb-1">AI 生成工具</label>
                    <input
                      type="text"
                      value={aiTool}
                      onChange={(e) => setAiTool(e.target.value)}
                      placeholder="例如: Suno v3.5, Udio 1.5, MusicGen"
                      className="w-full px-3 py-1.5 bg-slate-950 border border-slate-800 rounded-xl text-white focus:outline-none"
                    />
                  </div>
                  <div>
                    <label className="block text-slate-400 font-medium mb-1">授權類型</label>
                    <input
                      type="text"
                      value={licenseType}
                      onChange={(e) => setLicenseType(e.target.value)}
                      className="w-full px-3 py-1.5 bg-slate-950 border border-slate-800 rounded-xl text-white focus:outline-none"
                    />
                  </div>
                </div>
                <div>
                  <label className="block text-slate-400 font-medium mb-1">AI Prompt 提示詞</label>
                  <textarea
                    rows={2}
                    value={aiPrompt}
                    onChange={(e) => setAiPrompt(e.target.value)}
                    placeholder="輸入生成此曲時所使用的完整提示詞與風格標籤..."
                    className="w-full px-3 py-1.5 bg-slate-950 border border-slate-800 rounded-xl text-white focus:outline-none"
                  />
                </div>
              </div>

              <div>
                <label className="block text-slate-400 font-medium mb-1">備註紀錄</label>
                <textarea
                  rows={2}
                  value={notes}
                  onChange={(e) => setNotes(e.target.value)}
                  placeholder="備註剪輯片段、BPM 或特殊注意事項..."
                  className="w-full px-3 py-2 bg-slate-950 border border-slate-800 rounded-xl text-white focus:outline-none"
                />
              </div>
            </div>
          )}

          {activeTab === 'versions' && (
            <div className="space-y-4">
              <form onSubmit={handleAddVersion} className="p-4 rounded-2xl bg-slate-950/60 border border-slate-800 space-y-3">
                <span className="font-bold text-white block">新增衍生或修改版本</span>
                <div className="grid grid-cols-3 gap-3">
                  <div>
                    <label className="block text-slate-400 mb-1">版本名稱 *</label>
                    <input
                      type="text"
                      required
                      value={newVersionName}
                      onChange={(e) => setNewVersionName(e.target.value)}
                      placeholder="例如: 伴奏版, 混音版, 短版 30s"
                      className="w-full px-3 py-1.5 bg-slate-900 border border-slate-800 rounded-xl text-white"
                    />
                  </div>
                  <div>
                    <label className="block text-slate-400 mb-1">版本分類</label>
                    <select
                      value={newVersionType}
                      onChange={(e) => setNewVersionType(e.target.value as TrackVersion['version_type'])}
                      className="w-full px-3 py-1.5 bg-slate-900 border border-slate-800 rounded-xl text-white"
                    >
                      <option value="original">原始版</option>
                      <option value="modified">修改版</option>
                      <option value="remix">混音版</option>
                      <option value="derivative">衍生版</option>
                    </select>
                  </div>
                  <div>
                    <label className="block text-slate-400 mb-1">檔案路徑 *</label>
                    <input
                      type="text"
                      required
                      value={newVersionPath}
                      onChange={(e) => setNewVersionPath(e.target.value)}
                      placeholder="新版本音檔完整路徑"
                      className="w-full px-3 py-1.5 bg-slate-900 border border-slate-800 rounded-xl text-white"
                    />
                  </div>
                </div>
                <div className="flex justify-end">
                  <button
                    type="submit"
                    className="px-3.5 py-1.5 rounded-xl bg-indigo-600 hover:bg-indigo-700 text-white font-medium"
                  >
                    儲存新版本
                  </button>
                </div>
              </form>

              <div className="space-y-2">
                {versions.map((ver) => (
                  <div
                    key={ver.id}
                    className="p-3 rounded-xl bg-slate-950/80 border border-slate-800 flex items-center justify-between"
                  >
                    <div className="flex flex-col">
                      <div className="flex items-center gap-2">
                        <span className="font-bold text-white">{ver.version_name}</span>
                        <span className="text-[10px] px-2 py-0.5 rounded-full bg-slate-800 text-slate-300">
                          {ver.version_type}
                        </span>
                        {ver.is_primary && (
                          <span className="text-[10px] px-2 py-0.5 rounded-full bg-emerald-500/20 text-emerald-400 border border-emerald-500/40">
                            主要版本
                          </span>
                        )}
                      </div>
                      <span className="font-mono text-[10px] text-slate-400 mt-1 truncate max-w-md">
                        {ver.file_path}
                      </span>
                    </div>
                  </div>
                ))}
              </div>
            </div>
          )}

          {activeTab === 'projects' && (
            <div className="space-y-4">
              <form onSubmit={handleAddProject} className="p-4 rounded-2xl bg-slate-950/60 border border-slate-800 space-y-3">
                <span className="font-bold text-white block">紀錄專案使用歷史</span>
                <div className="grid grid-cols-2 gap-3">
                  <div>
                    <label className="block text-slate-400 mb-1">專案名稱 *</label>
                    <input
                      type="text"
                      required
                      value={newProjectName}
                      onChange={(e) => setNewProjectName(e.target.value)}
                      placeholder="例如: 2026 夏季新番動畫、手遊第三章"
                      className="w-full px-3 py-1.5 bg-slate-900 border border-slate-800 rounded-xl text-white"
                    />
                  </div>
                  <div>
                    <label className="block text-slate-400 mb-1">素材用途 / 角色</label>
                    <input
                      type="text"
                      value={newProjectRole}
                      onChange={(e) => setNewProjectRole(e.target.value)}
                      placeholder="例如: 主選單 BGM、Boss 戰音效"
                      className="w-full px-3 py-1.5 bg-slate-900 border border-slate-800 rounded-xl text-white"
                    />
                  </div>
                </div>
                <div className="flex justify-end">
                  <button
                    type="submit"
                    className="px-3.5 py-1.5 rounded-xl bg-indigo-600 hover:bg-indigo-700 text-white font-medium"
                  >
                    新增使用紀錄
                  </button>
                </div>
              </form>

              <div className="space-y-2">
                {projectUsages.map((pu) => (
                  <div
                    key={pu.id}
                    className="p-3 rounded-xl bg-slate-950/80 border border-slate-800 flex items-center justify-between"
                  >
                    <div>
                      <span className="font-bold text-white">{pu.project_name}</span>
                      <span className="text-slate-400 ml-2">({pu.project_role || '未指定用途'})</span>
                      <span className="text-[10px] text-slate-500 block mt-0.5">
                        {new Date(pu.usage_date).toLocaleDateString()}
                      </span>
                    </div>
                  </div>
                ))}
              </div>
            </div>
          )}

          {activeTab === 'writeback' && (
            <div className="space-y-4">
              <div className="p-4 rounded-2xl bg-amber-500/10 border border-amber-500/30 flex items-start gap-3">
                <AlertTriangle className="w-5 h-5 text-amber-400 shrink-0 mt-0.5" />
                <div className="text-xs text-amber-200 leading-relaxed">
                  <span className="font-bold">安全寫回規範 (規格書第 8 條)：</span>
                  寫回前系統將自動建立原始音檔備份檔 (.bak)；寫回標籤後會重新計算 SHA-256 雜湊值並重新校驗；
                  若寫入或校驗發生任何異常，系統將自動復原原始音檔，保護原始音樂零損壞。
                </div>
              </div>

              {writeBackPreview && (
                <div className="p-4 rounded-2xl bg-slate-950 border border-slate-800 space-y-2 text-xs">
                  <span className="font-bold text-white block">寫回預覽資訊</span>
                  <div className="flex justify-between text-slate-400">
                    <span>目標音檔:</span>
                    <span className="font-mono text-slate-200 truncate max-w-sm">{writeBackPreview.file_path}</span>
                  </div>
                  <div className="flex justify-between text-slate-400">
                    <span>將寫入標題:</span>
                    <span className="text-slate-200">{title}</span>
                  </div>
                  <div className="flex justify-between text-slate-400">
                    <span>將寫入作者:</span>
                    <span className="text-slate-200">{artist || '(空)'}</span>
                  </div>
                  <div className="flex justify-between text-slate-400">
                    <span>將寫入專輯:</span>
                    <span className="text-slate-200">{album.trim() || '(空)'}</span>
                  </div>
                  <div className="flex justify-between text-slate-400">
                    <span>自動備份保護:</span>
                    <span className="text-emerald-400 font-semibold">✓ 寫入前自動建立 .bak 副本</span>
                  </div>
                </div>
              )}

              {writeBackResult && (
                <div className="p-3 rounded-xl bg-indigo-950/40 border border-indigo-500/40 text-indigo-300 font-mono text-[11px]">
                  {writeBackResult}
                </div>
              )}

              <div className="pt-2">
                <button
                  type="button"
                  onClick={handleExecuteWriteBack}
                  disabled={isWritingBack}
                  className="w-full py-2.5 rounded-xl bg-gradient-to-r from-indigo-500 to-indigo-600 hover:from-indigo-600 hover:to-indigo-700 text-white font-semibold shadow-md active:scale-95 transition disabled:opacity-50"
                >
                  {isWritingBack ? '安全寫回與驗證中...' : '確認安全寫回至音訊檔案'}
                </button>
              </div>
            </div>
          )}
        </div>

        {/* Validation / Save Error Banner */}
        {saveError && (
          <div className="mx-6 mb-3 px-3.5 py-2.5 rounded-xl bg-rose-500/10 border border-rose-500/35 text-xs text-rose-300 flex items-center gap-2 shrink-0">
            <AlertTriangle className="w-4 h-4 shrink-0 text-rose-400" />
            <span>{saveError}</span>
          </div>
        )}

        {/* Bottom Actions */}
        <div className="flex items-center justify-end gap-3 px-6 py-4 border-t border-slate-800 shrink-0 bg-slate-950/60">
          <button
            type="button"
            disabled={isSaving}
            onClick={onClose}
            className="px-4 py-2 rounded-xl bg-slate-800 hover:bg-slate-700 disabled:opacity-50 text-slate-300 text-xs transition"
          >
            關閉
          </button>
          <button
            type="button"
            disabled={isSaving}
            onClick={handleSaveMetadata}
            className="flex items-center gap-1.5 px-5 py-2 rounded-xl bg-indigo-600 hover:bg-indigo-700 disabled:opacity-50 text-white text-xs font-semibold shadow-md transition"
          >
            <Save className="w-4 h-4" />
            <span>{isSaving ? '儲存中...' : '儲存至資料庫'}</span>
          </button>
        </div>
      </div>
    </div>
  );
};
