import React, { useState } from 'react';
import {
  X,
  FolderOpen,
  FileCheck2,
  HardDrive,
  Copy,
  Layers,
  Sparkles,
  ShieldCheck,
  CheckCircle2,
} from 'lucide-react';
import { open } from '@tauri-apps/plugin-dialog';
import { invoke } from '@tauri-apps/api/core';
import { Language, translations } from '../../i18n';

interface ImportModalProps {
  onClose: () => void;
  onImportComplete: () => void;
  lang: Language;
}

export const ImportModal: React.FC<ImportModalProps> = ({
  onClose,
  onImportComplete,
  lang,
}) => {
  const t = translations[lang];

  const [folderPath, setFolderPath] = useState('');
  const [importMode, setImportMode] = useState<'inplace' | 'copy'>('inplace');
  const [isRecursive, setIsRecursive] = useState(true);
  const [isScanning, setIsScanning] = useState(false);
  const [scanResult, setScanResult] = useState<{
    total: number;
    added: number;
    errors: number;
  } | null>(null);

  const handlePickDirectory = async () => {
    try {
      const selected = await open({
        directory: true,
        multiple: false,
        title: '選取要索引或匯入的音樂素材資料夾',
      });
      if (selected && typeof selected === 'string') {
        setFolderPath(selected);
      }
    } catch (e) {
      console.warn('Native dialog error or cancelled:', e);
    }
  };

  const handleStartImport = async () => {
    if (!folderPath.trim()) return;

    setIsScanning(true);
    setScanResult(null);

    try {
      const result: {
        total_files: number;
        added_count: number;
        error_count: number;
      } = await invoke('scan_folder_cmd', {
        folderPath: folderPath.trim(),
        isRecursive,
        copyImport: importMode === 'copy',
      });

      setScanResult({
        total: result.total_files,
        added: result.added_count,
        errors: result.error_count,
      });

      onImportComplete();
    } catch (err) {
      console.error('Import error:', err);
    } finally {
      setIsScanning(false);
    }
  };

  return (
    <div className="fixed inset-0 z-50 bg-black/75 backdrop-blur-md flex items-center justify-center p-4">
      <div className="bg-slate-900 border border-slate-800 rounded-3xl w-full max-w-lg p-6 shadow-2xl flex flex-col space-y-5">
        {/* Header */}
        <div className="flex items-center justify-between pb-3 border-b border-slate-800">
          <div className="flex items-center gap-2">
            <h2 className="text-base font-bold text-white">匯入音訊素材至音樂庫</h2>
            <span className="text-[10px] px-2 py-0.5 rounded-full bg-indigo-500/20 text-indigo-300 font-mono">
              V1.0
            </span>
          </div>
          <button onClick={onClose} className="p-1 rounded-lg text-slate-400 hover:text-white">
            <X className="w-5 h-5" />
          </button>
        </div>

        {/* Import Mode Selection */}
        <div className="space-y-2">
          <label className="block text-xs font-semibold text-slate-300">
            匯入方式 (依規格書第 4.3 條)
          </label>
          <div className="grid grid-cols-2 gap-3">
            <div
              onClick={() => setImportMode('inplace')}
              className={`p-3.5 rounded-2xl border cursor-pointer transition ${
                importMode === 'inplace'
                  ? 'bg-indigo-600/15 border-indigo-500 text-white'
                  : 'bg-slate-950/60 border-slate-800 text-slate-400 hover:border-slate-700'
              }`}
            >
              <div className="flex items-center gap-2 mb-1">
                <HardDrive className="w-4 h-4 text-indigo-400" />
                <span className="font-bold text-xs">原地索引 (推薦)</span>
              </div>
              <p className="text-[11px] text-slate-400 leading-relaxed">
                不搬動、不複製原始音樂，只記錄檔案路徑與 SHA-256 雜湊值。
              </p>
            </div>

            <div
              onClick={() => setImportMode('copy')}
              className={`p-3.5 rounded-2xl border cursor-pointer transition ${
                importMode === 'copy'
                  ? 'bg-indigo-600/15 border-indigo-500 text-white'
                  : 'bg-slate-950/60 border-slate-800 text-slate-400 hover:border-slate-700'
              }`}
            >
              <div className="flex items-center gap-2 mb-1">
                <Copy className="w-4 h-4 text-purple-400" />
                <span className="font-bold text-xs">複製匯入</span>
              </div>
              <p className="text-[11px] text-slate-400 leading-relaxed">
                複製音檔至軟體專屬資料庫目錄，獨立管理。
              </p>
            </div>
          </div>
        </div>

        {/* Directory Picker */}
        <div className="space-y-2">
          <label className="block text-xs font-semibold text-slate-300">
            素材來源資料夾路徑 *
          </label>
          <div className="flex items-center gap-2">
            <input
              type="text"
              value={folderPath}
              onChange={(e) => setFolderPath(e.target.value)}
              placeholder="例如: F:\AudioLibrary\SFX 或 D:\Music"
              className="flex-1 px-3.5 py-2 bg-slate-950 border border-slate-800 rounded-xl text-xs text-white font-mono focus:outline-none focus:border-indigo-500"
            />
            <button
              type="button"
              onClick={handlePickDirectory}
              className="flex items-center gap-1.5 px-3.5 py-2 bg-slate-800 hover:bg-slate-700 text-slate-200 text-xs font-medium rounded-xl transition shrink-0"
            >
              <FolderOpen className="w-4 h-4 text-indigo-400" />
              <span>瀏覽...</span>
            </button>
          </div>
        </div>

        {/* Options */}
        <div className="flex items-center gap-2 text-xs text-slate-300">
          <input
            type="checkbox"
            id="recursiveCheck"
            checked={isRecursive}
            onChange={(e) => setIsRecursive(e.target.checked)}
            className="rounded bg-slate-950 border-slate-800 accent-indigo-500"
          />
          <label htmlFor="recursiveCheck" className="cursor-pointer">
            同時遞迴掃描所有子資料夾 (支援 MP3, WAV, FLAC, OGG, OPUS, AAC, M4A, ALAC, AIFF, APE, WMA, DSF, DFF)
          </label>
        </div>

        {/* Progress / Result */}
        {isScanning && (
          <div className="p-4 rounded-2xl bg-slate-950 border border-slate-800 space-y-2 text-xs">
            <div className="flex justify-between text-indigo-300 font-semibold">
              <span>正在讀取中繼資料與計算 SHA-256 雜湊...</span>
            </div>
            <div className="w-full h-2 rounded-full bg-slate-800 overflow-hidden">
              <div className="h-full bg-indigo-500 animate-pulse w-3/4 rounded-full" />
            </div>
          </div>
        )}

        {scanResult && (
          <div className="p-4 rounded-2xl bg-emerald-500/10 border border-emerald-500/20 text-xs space-y-1">
            <div className="flex items-center gap-2 text-emerald-400 font-bold">
              <CheckCircle2 className="w-4 h-4" />
              <span>掃描與索引作業完成！</span>
            </div>
            <div className="text-slate-300 flex items-center gap-3 pt-1">
              <span>偵測音檔: {scanResult.total} 筆</span>
              <span>•</span>
              <span className="text-emerald-400 font-bold">成功匯入: {scanResult.added} 筆</span>
              {scanResult.errors > 0 && (
                <>
                  <span>•</span>
                  <span className="text-rose-400">失敗: {scanResult.errors} 筆</span>
                </>
              )}
            </div>
          </div>
        )}

        {/* Actions */}
        <div className="flex items-center justify-end gap-3 pt-2">
          <button
            type="button"
            onClick={onClose}
            className="px-4 py-2 rounded-xl bg-slate-800 hover:bg-slate-700 text-slate-300 text-xs transition"
          >
            {scanResult ? '關閉' : '取消'}
          </button>
          <button
            type="button"
            onClick={handleStartImport}
            disabled={isScanning || !folderPath.trim()}
            className="px-5 py-2 rounded-xl bg-gradient-to-r from-indigo-500 to-indigo-600 hover:from-indigo-600 hover:to-indigo-700 text-white text-xs font-semibold shadow-md active:scale-95 transition disabled:opacity-50"
          >
            {isScanning ? '處理中...' : '開始掃描匯入'}
          </button>
        </div>
      </div>
    </div>
  );
};
