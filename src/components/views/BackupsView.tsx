import React, { useState } from 'react';
import {
  ShieldCheck,
  Download,
  Upload,
  RefreshCw,
  HardDrive,
  FileCheck2,
  AlertTriangle,
  CheckCircle2,
  Lock,
} from 'lucide-react';
import { BackupRecord } from '../../types';
import { Language, translations } from '../../i18n';

interface BackupsViewProps {
  backupRecords: BackupRecord[];
  onCreateBackup: (destDir: string, type: 'data_only' | 'full') => void;
  onRestoreBackup: (filePath: string) => void;
  onVerifyIntegrity: () => void;
  integrityResult: { intact: number; missing: number; modified: number } | null;
  isVerifying: boolean;
  lang: Language;
}

export const BackupsView: React.FC<BackupsViewProps> = ({
  backupRecords,
  onCreateBackup,
  onRestoreBackup,
  onVerifyIntegrity,
  integrityResult,
  isVerifying,
  lang,
}) => {
  const t = translations[lang];
  const [backupType, setBackupType] = useState<'data_only' | 'full'>('data_only');
  const [destPath, setDestPath] = useState('F:\\IDE\\Music Studio Manager\\.backups');

  const formatBytes = (bytes: number) => {
    if (bytes === 0) return '0 B';
    const k = 1024;
    const sizes = ['B', 'KB', 'MB', 'GB'];
    const i = Math.floor(Math.log(bytes) / Math.log(k));
    return parseFloat((bytes / Math.pow(k, i)).toFixed(2)) + ' ' + sizes[i];
  };

  return (
    <div className="p-8 space-y-8 overflow-y-auto h-full custom-scrollbar">
      <div>
        <h1 className="text-2xl font-bold text-white tracking-tight flex items-center gap-2">
          <ShieldCheck className="w-6 h-6 text-emerald-400" />
          <span>資料備份、還原與檔案完整性</span>
        </h1>
        <p className="text-xs text-slate-400 mt-1">
          遵循規格書第 10 條與第 15 條：採用 SHA-256 驗證、自動保留快照、還原管理資料不得刪除原始音檔。
        </p>
      </div>

      {/* Integrity Verification Card */}
      <div className="bg-slate-900/70 border border-slate-800 rounded-3xl p-6 shadow-sm">
        <div className="flex flex-col sm:flex-row sm:items-center justify-between gap-4 pb-6 border-b border-slate-800">
          <div>
            <h2 className="text-base font-bold text-white flex items-center gap-2">
              <FileCheck2 className="w-5 h-5 text-indigo-400" />
              <span>全庫 SHA-256 檔案完整性重新校驗</span>
            </h2>
            <p className="text-xs text-slate-400 mt-1">
              比對實體檔案雜湊與資料庫紀錄，即時偵測外部檔案移動、竄改或損毀。
            </p>
          </div>

          <button
            onClick={onVerifyIntegrity}
            disabled={isVerifying}
            className="flex items-center gap-2 px-5 py-2.5 rounded-xl bg-indigo-600 hover:bg-indigo-700 text-white text-xs font-semibold shadow-md active:scale-95 transition disabled:opacity-50 shrink-0"
          >
            <RefreshCw className={`w-4 h-4 ${isVerifying ? 'animate-spin' : ''}`} />
            <span>{isVerifying ? '校驗比對中...' : '立即執行完整性檢查'}</span>
          </button>
        </div>

        {integrityResult && (
          <div className="grid grid-cols-1 sm:grid-cols-3 gap-4 pt-6">
            <div className="p-4 rounded-2xl bg-emerald-500/10 border border-emerald-500/20 flex items-center gap-3">
              <CheckCircle2 className="w-5 h-5 text-emerald-400" />
              <div>
                <span className="text-[11px] text-slate-400 block">正常完整音檔</span>
                <span className="text-lg font-bold font-mono text-emerald-300">
                  {integrityResult.intact} 筆
                </span>
              </div>
            </div>

            <div className="p-4 rounded-2xl bg-rose-500/10 border border-rose-500/20 flex items-center gap-3">
              <AlertTriangle className="w-5 h-5 text-rose-400" />
              <div>
                <span className="text-[11px] text-slate-400 block">路徑失效或遺失</span>
                <span className="text-lg font-bold font-mono text-rose-400">
                  {integrityResult.missing} 筆
                </span>
              </div>
            </div>

            <div className="p-4 rounded-2xl bg-amber-500/10 border border-amber-500/20 flex items-center gap-3">
              <AlertTriangle className="w-5 h-5 text-amber-400" />
              <div>
                <span className="text-[11px] text-slate-400 block">外部修改或雜湊不符</span>
                <span className="text-lg font-bold font-mono text-amber-400">
                  {integrityResult.modified} 筆
                </span>
              </div>
            </div>
          </div>
        )}
      </div>

      {/* Create Backup */}
      <div className="bg-slate-900/70 border border-slate-800 rounded-3xl p-6 shadow-sm space-y-4">
        <h2 className="text-base font-bold text-white flex items-center gap-2">
          <Download className="w-5 h-5 text-indigo-400" />
          <span>建立新版本備份</span>
        </h2>

        <div className="grid grid-cols-1 sm:grid-cols-2 gap-4">
          <div
            onClick={() => setBackupType('data_only')}
            className={`p-4 rounded-2xl border cursor-pointer transition ${
              backupType === 'data_only'
                ? 'bg-indigo-600/15 border-indigo-500 text-white'
                : 'bg-slate-950/60 border-slate-800 text-slate-400 hover:border-slate-700'
            }`}
          >
            <span className="font-bold text-xs block mb-1">
              僅管理資料備份 (推薦 • 體積極小)
            </span>
            <p className="text-[11px] text-slate-400 leading-relaxed">
              備份 SQLite 資料庫、自訂標籤、版本關聯、播放清單與工作區設定。
            </p>
          </div>

          <div
            onClick={() => setBackupType('full')}
            className={`p-4 rounded-2xl border cursor-pointer transition ${
              backupType === 'full'
                ? 'bg-indigo-600/15 border-indigo-500 text-white'
                : 'bg-slate-950/60 border-slate-800 text-slate-400 hover:border-slate-700'
            }`}
          >
            <span className="font-bold text-xs block mb-1">完整備份</span>
            <p className="text-[11px] text-slate-400 leading-relaxed">
              封裝管理紀錄並包含音樂庫專屬資料庫完整副本。
            </p>
          </div>
        </div>

        <div className="flex items-center gap-3 pt-2">
          <input
            type="text"
            value={destPath}
            onChange={(e) => setDestPath(e.target.value)}
            placeholder="備份目標目錄"
            className="flex-1 px-4 py-2 bg-slate-950 border border-slate-800 rounded-xl text-xs text-slate-200 font-mono focus:outline-none focus:border-indigo-500"
          />
          <button
            onClick={() => onCreateBackup(destPath, backupType)}
            className="flex items-center gap-2 px-5 py-2 rounded-xl bg-indigo-600 hover:bg-indigo-700 text-white text-xs font-semibold transition"
          >
            <Download className="w-4 h-4" />
            <span>開始產生備份</span>
          </button>
        </div>
      </div>

      {/* Backup Records History */}
      <div className="bg-slate-900/70 border border-slate-800 rounded-3xl p-6 shadow-sm">
        <h2 className="text-base font-bold text-white mb-4">歷史備份封存清單</h2>
        {backupRecords.length === 0 ? (
          <div className="text-center py-8 text-slate-500 text-xs">
            尚無備份紀錄。建議定期建立備份以保護音樂素材與標籤資料。
          </div>
        ) : (
          <div className="space-y-3">
            {backupRecords.map((rec) => (
              <div
                key={rec.id}
                className="bg-slate-950/60 border border-slate-800/80 rounded-2xl p-4 flex items-center justify-between"
              >
                <div className="flex flex-col">
                  <span className="font-mono text-xs font-bold text-white break-all">
                    {rec.backup_path}
                  </span>
                  <div className="flex items-center gap-3 text-[11px] text-slate-400 mt-1">
                    <span>類型: {rec.backup_type === 'data_only' ? '管理資料' : '完整'}</span>
                    <span>•</span>
                    <span>曲目數: {rec.track_count} 筆</span>
                    <span>•</span>
                    <span>大小: {formatBytes(rec.size_bytes)}</span>
                    <span>•</span>
                    <span>時間: {new Date(rec.created_at).toLocaleString()}</span>
                  </div>
                  {rec.sha256 && (
                    <span className="text-[10px] text-indigo-400 font-mono mt-1 select-all truncate max-w-lg">
                      SHA-256: {rec.sha256}
                    </span>
                  )}
                </div>

                <button
                  onClick={() => onRestoreBackup(rec.backup_path)}
                  className="flex items-center gap-1.5 px-3 py-1.5 rounded-xl bg-slate-800 hover:bg-indigo-600 text-slate-200 hover:text-white text-xs font-medium transition"
                  title="還原至此版本 (還原前將自動保存現行快照)"
                >
                  <Upload className="w-3.5 h-3.5" />
                  <span>還原此備份</span>
                </button>
              </div>
            ))}
          </div>
        )}
      </div>
    </div>
  );
};
