import React from 'react';
import {
  Search,
  PlusCircle,
  Sun,
  Moon,
  Monitor,
  Globe,
  Layout,
  CheckCircle2,
  AlertTriangle,
} from 'lucide-react';
import { Language, translations } from '../../i18n';
import { WorkspaceConfig } from '../../types';

interface HeaderProps {
  searchQuery: string;
  onSearchChange: (q: string) => void;
  onOpenImport: () => void;
  workspaces: WorkspaceConfig[];
  currentWorkspace: string;
  onSelectWorkspace: (wsId: string) => void;
  theme: 'dark' | 'light' | 'system';
  onToggleTheme: () => void;
  lang: Language;
  onChangeLang: (l: Language) => void;
  integrityStatus: { missing: number; modified: number } | null;
}

export const Header: React.FC<HeaderProps> = ({
  searchQuery,
  onSearchChange,
  onOpenImport,
  workspaces,
  currentWorkspace,
  onSelectWorkspace,
  theme,
  onToggleTheme,
  lang,
  onChangeLang,
  integrityStatus,
}) => {
  const t = translations[lang];

  return (
    <header className="flex items-center justify-between px-6 py-3.5 bg-slate-900/60 backdrop-blur-md border-b border-slate-800/80 shrink-0 z-10">
      {/* Search Bar */}
      <div className="relative w-96 max-w-full">
        <Search className="absolute left-3.5 top-1/2 -translate-y-1/2 w-4 h-4 text-slate-400" />
        <input
          type="text"
          value={searchQuery}
          onChange={(e) => onSearchChange(e.target.value)}
          placeholder={t.common.search}
          className="w-full pl-10 pr-4 py-2 bg-slate-950/70 border border-slate-700/60 rounded-xl text-sm text-slate-200 placeholder-slate-500 focus:outline-none focus:border-indigo-500 focus:ring-1 focus:ring-indigo-500/50 transition-all"
        />
        {searchQuery && (
          <button
            onClick={() => onSearchChange('')}
            className="absolute right-3 top-1/2 -translate-y-1/2 text-xs text-slate-400 hover:text-white px-1.5 py-0.5 rounded bg-slate-800"
          >
            ESC
          </button>
        )}
      </div>

      {/* Right Controls */}
      <div className="flex items-center gap-3">
        {/* Integrity status alert pill if any file missing/corrupt */}
        {integrityStatus && (integrityStatus.missing > 0 || integrityStatus.modified > 0) ? (
          <div className="flex items-center gap-1.5 px-3 py-1.5 rounded-lg bg-amber-500/10 border border-amber-500/30 text-amber-400 text-xs font-medium">
            <AlertTriangle className="w-3.5 h-3.5" />
            <span>
              {integrityStatus.missing > 0 && `遺失: ${integrityStatus.missing} `}
              {integrityStatus.modified > 0 && `損毀: ${integrityStatus.modified}`}
            </span>
          </div>
        ) : (
          <div className="hidden sm:flex items-center gap-1.5 px-3 py-1.5 rounded-lg bg-emerald-500/10 border border-emerald-500/20 text-emerald-400 text-xs font-medium">
            <CheckCircle2 className="w-3.5 h-3.5" />
            <span>全庫完整</span>
          </div>
        )}

        {/* Workspace selector */}
        {workspaces.length > 0 && (
          <div className="flex items-center gap-1.5 bg-slate-800/80 border border-slate-700/60 px-3 py-1.5 rounded-xl text-xs text-slate-300">
            <Layout className="w-3.5 h-3.5 text-indigo-400" />
            <select
              value={currentWorkspace}
              onChange={(e) => onSelectWorkspace(e.target.value)}
              className="bg-transparent border-none text-xs text-slate-200 focus:outline-none cursor-pointer"
            >
              {workspaces.map((ws) => (
                <option key={ws.id} value={ws.id} className="bg-slate-900 text-white">
                  {ws.name}
                </option>
              ))}
            </select>
          </div>
        )}

        {/* Import Button */}
        <button
          onClick={onOpenImport}
          className="flex items-center gap-2 px-4 py-2 rounded-xl bg-gradient-to-r from-indigo-500 to-indigo-600 hover:from-indigo-600 hover:to-indigo-700 text-white text-xs font-semibold shadow-md shadow-indigo-600/20 active:scale-95 transition-all"
        >
          <PlusCircle className="w-4 h-4" />
          <span>{t.common.import}</span>
        </button>

        {/* Language Switcher */}
        <div className="flex items-center bg-slate-800/80 border border-slate-700/60 rounded-xl px-2 py-1.5 text-xs text-slate-300">
          <Globe className="w-3.5 h-3.5 text-slate-400 mr-1.5" />
          <select
            value={lang}
            onChange={(e) => onChangeLang(e.target.value as Language)}
            className="bg-transparent border-none text-xs text-slate-200 focus:outline-none cursor-pointer"
          >
            <option value="zh-TW" className="bg-slate-900 text-white">繁體中文</option>
            <option value="zh-CN" className="bg-slate-900 text-white">简体中文</option>
            <option value="en" className="bg-slate-900 text-white">English</option>
          </select>
        </div>

        {/* Theme Toggle */}
        <button
          onClick={onToggleTheme}
          title={`目前主題: ${theme}`}
          className="p-2 rounded-xl bg-slate-800/80 border border-slate-700/60 text-slate-300 hover:text-white hover:bg-slate-700 transition"
        >
          {theme === 'dark' ? (
            <Moon className="w-4 h-4 text-indigo-400" />
          ) : theme === 'light' ? (
            <Sun className="w-4 h-4 text-amber-400" />
          ) : (
            <Monitor className="w-4 h-4 text-slate-400" />
          )}
        </button>
      </div>
    </header>
  );
};
