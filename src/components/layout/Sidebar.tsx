import React from 'react';
import {
  LayoutDashboard,
  Music2,
  FolderTree,
  ListMusic,
  Heart,
  History,
  Tags,
  BarChart3,
  ShieldCheck,
  Settings,
  Cpu,
  ChevronLeft,
  ChevronRight,
  Disc3,
} from 'lucide-react';
import { NavView } from '../../types';
import { Language, translations } from '../../i18n';

interface SidebarProps {
  currentView: NavView;
  onSelectView: (view: NavView) => void;
  collapsed: boolean;
  onToggleCollapse: () => void;
  lang: Language;
  trackCount: number;
  favoritesCount: number;
}

export const Sidebar: React.FC<SidebarProps> = ({
  currentView,
  onSelectView,
  collapsed,
  onToggleCollapse,
  lang,
  trackCount,
  favoritesCount,
}) => {
  const t = translations[lang];

  const navItems = [
    { key: 'overview' as NavView, label: t.nav.overview, icon: LayoutDashboard, badge: null },
    { key: 'all' as NavView, label: t.nav.allMusic, icon: Music2, badge: trackCount > 0 ? trackCount : null },
    { key: 'albums' as NavView, label: t.nav.albums, icon: Disc3, badge: null },
    { key: 'folders' as NavView, label: t.nav.folders, icon: FolderTree, badge: null },
    { key: 'playlists' as NavView, label: t.nav.playlists, icon: ListMusic, badge: null },
    { key: 'favorites' as NavView, label: t.nav.favorites, icon: Heart, badge: favoritesCount > 0 ? favoritesCount : null },
    { key: 'history' as NavView, label: t.nav.history, icon: History, badge: null },
    { key: 'tags' as NavView, label: t.nav.tags, icon: Tags, badge: null },
    { key: 'analytics' as NavView, label: t.nav.analytics, icon: BarChart3, badge: null },
    { key: 'formats' as NavView, label: t.nav.formats, icon: Cpu, badge: '13' },
    { key: 'backups' as NavView, label: t.nav.backups, icon: ShieldCheck, badge: null },
    { key: 'settings' as NavView, label: t.nav.settings, icon: Settings, badge: null },
  ];

  return (
    <aside
      className={`relative flex flex-col bg-slate-950/80 backdrop-blur-md border-r border-slate-800/80 transition-all duration-300 z-20 ${
        collapsed ? 'w-20' : 'w-64'
      }`}
    >
      {/* Studio Header Brand */}
      <div className="flex items-center gap-3 px-5 py-5 border-b border-slate-800/60">
        <div className="relative flex items-center justify-center w-10 h-10 rounded-xl bg-gradient-to-br from-indigo-500 to-purple-600 shadow-lg shadow-indigo-500/20 text-white shrink-0">
          <Disc3 className="w-6 h-6 animate-spin-slow" />
        </div>
        {!collapsed && (
          <div className="flex flex-col overflow-hidden">
            <span className="font-bold text-sm tracking-wide text-white truncate">
              {t.appName}
            </span>
            <span className="text-xs text-indigo-400 font-medium tracking-tight">
              Studio V1.0 Pro
            </span>
          </div>
        )}
      </div>

      {/* Navigation List */}
      <nav className="flex-1 overflow-y-auto px-3 py-4 space-y-1 custom-scrollbar">
        {navItems.map((item) => {
          const Icon = item.icon;
          const isActive = currentView === item.key;
          return (
            <button
              key={item.key}
              onClick={() => onSelectView(item.key)}
              title={collapsed ? item.label : undefined}
              className={`group flex items-center w-full gap-3 px-3.5 py-2.5 rounded-xl text-sm font-medium transition-all ${
                isActive
                  ? 'bg-gradient-to-r from-indigo-600 to-indigo-700 text-white shadow-md shadow-indigo-600/30'
                  : 'text-slate-400 hover:text-slate-200 hover:bg-slate-900/60'
              }`}
            >
              <Icon
                className={`w-5 h-5 shrink-0 transition-transform group-hover:scale-110 ${
                  isActive ? 'text-white' : 'text-slate-400 group-hover:text-indigo-400'
                }`}
              />
              {!collapsed && (
                <div className="flex items-center justify-between flex-1 overflow-hidden">
                  <span className="truncate">{item.label}</span>
                  {item.badge !== null && (
                    <span
                      className={`text-[11px] font-semibold px-2 py-0.5 rounded-full ${
                        isActive
                          ? 'bg-indigo-900/60 text-indigo-200'
                          : 'bg-slate-800 text-slate-400'
                      }`}
                    >
                      {item.badge}
                    </span>
                  )}
                </div>
              )}
            </button>
          );
        })}
      </nav>

      {/* Collapse Toggle */}
      <div className="p-3 border-t border-slate-800/60 flex items-center justify-between">
        {!collapsed && (
          <span className="text-[11px] text-slate-500 font-mono">
            SQLite • WASAPI • SHA-256
          </span>
        )}
        <button
          onClick={onToggleCollapse}
          className="p-2 rounded-lg text-slate-400 hover:text-white hover:bg-slate-800 transition"
          title={collapsed ? '展開導覽列' : '收合導覽列'}
        >
          {collapsed ? <ChevronRight className="w-4 h-4" /> : <ChevronLeft className="w-4 h-4" />}
        </button>
      </div>
    </aside>
  );
};
