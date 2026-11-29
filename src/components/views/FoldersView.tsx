import React, { useState } from 'react';
import {
  FolderTree,
  FolderPlus,
  RefreshCw,
  Trash2,
  HardDrive,
  CheckCircle,
  FileMusic,
  ShieldCheck,
} from 'lucide-react';
import { ScanFolder } from '../../types';
import { Language, translations } from '../../i18n';

interface FoldersViewProps {
  folders: ScanFolder[];
  onAddFolder: () => void;
  onRescanFolder: (folderPath: string, isRecursive: boolean) => void;
  onDeleteFolder: (id: string) => void;
  isScanning: boolean;
  lang: Language;
}

export const FoldersView: React.FC<FoldersViewProps> = ({
  folders,
  onAddFolder,
  onRescanFolder,
  onDeleteFolder,
  isScanning,
  lang,
}) => {
  const t = translations[lang];

  return (
    <div className="p-8 space-y-6 overflow-y-auto h-full custom-scrollbar">
      {/* Header */}
      <div className="flex items-center justify-between">
        <div>
          <h1 className="text-2xl font-bold text-white tracking-tight flex items-center gap-2">
            <FolderTree className="w-6 h-6 text-indigo-400" />
            <span>素材資料夾管理</span>
          </h1>
          <p className="text-xs text-slate-400 mt-1">
            採用原地索引機制，記錄檔案位置而不移動原始音檔，保護您的實體目錄結構。
          </p>
        </div>

        <button
          onClick={onAddFolder}
          disabled={isScanning}
          className="flex items-center gap-2 px-4 py-2 rounded-xl bg-gradient-to-r from-indigo-500 to-indigo-600 hover:from-indigo-600 hover:to-indigo-700 text-white text-xs font-semibold shadow-md shadow-indigo-600/20 active:scale-95 transition disabled:opacity-50"
        >
          <FolderPlus className="w-4 h-4" />
          <span>新增索引資料夾</span>
        </button>
      </div>

      {/* Safety Notice Callout */}
      <div className="p-4 rounded-2xl bg-indigo-950/30 border border-indigo-500/20 flex items-start gap-3">
        <ShieldCheck className="w-5 h-5 text-indigo-400 shrink-0 mt-0.5" />
        <div className="text-xs text-indigo-200 leading-relaxed">
          <span className="font-bold">原始檔案保護原則：</span>
          原地索引模式只讀取檔案中繼資料與計算 SHA-256 雜湊值，絕對不會複製、移動或修改您的原始檔案。
          移除音樂庫索引記錄時，也預設嚴格保留實體檔案。
        </div>
      </div>

      {/* Folder Cards List */}
      <div className="space-y-3">
        {folders.length === 0 ? (
          <div className="bg-slate-900/60 border border-slate-800 rounded-3xl p-12 text-center text-slate-500 text-xs">
            尚未新增任何監控資料夾。點擊右上角「新增索引資料夾」選取本機音樂目錄。
          </div>
        ) : (
          folders.map((folder) => (
            <div
              key={folder.id}
              className="bg-slate-900/70 border border-slate-800 rounded-2xl p-4 flex items-center justify-between hover:border-slate-700 transition"
            >
              <div className="flex items-center gap-3 overflow-hidden">
                <div className="p-3 rounded-xl bg-indigo-500/10 text-indigo-400 shrink-0">
                  <HardDrive className="w-5 h-5" />
                </div>
                <div className="flex flex-col overflow-hidden">
                  <span className="font-mono text-sm font-semibold text-white truncate">
                    {folder.folder_path}
                  </span>
                  <div className="flex items-center gap-3 text-xs text-slate-400 mt-1">
                    <span>模式: {folder.is_recursive ? '遞迴子目錄' : '單一目錄'}</span>
                    <span>•</span>
                    <span>已索引: {folder.file_count} 筆</span>
                    {folder.last_scanned_at && (
                      <>
                        <span>•</span>
                        <span>上次掃描: {new Date(folder.last_scanned_at).toLocaleString()}</span>
                      </>
                    )}
                  </div>
                </div>
              </div>

              <div className="flex items-center gap-2">
                <button
                  onClick={() => onRescanFolder(folder.folder_path, folder.is_recursive)}
                  disabled={isScanning}
                  className="flex items-center gap-1.5 px-3 py-1.5 rounded-xl bg-slate-800 hover:bg-slate-700 text-slate-200 text-xs font-medium transition disabled:opacity-50"
                  title="重新掃描此資料夾新增或異動之音檔"
                >
                  <RefreshCw className={`w-3.5 h-3.5 ${isScanning ? 'animate-spin' : ''}`} />
                  <span>重新掃描</span>
                </button>
                <button
                  onClick={() => onDeleteFolder(folder.id)}
                  className="p-2 rounded-xl text-slate-400 hover:text-rose-400 hover:bg-slate-800 transition"
                  title="從掃描名單移除 (不刪除實體檔案)"
                >
                  <Trash2 className="w-4 h-4" />
                </button>
              </div>
            </div>
          ))
        )}
      </div>
    </div>
  );
};
