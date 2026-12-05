import React, { useEffect, useRef, useState } from 'react';
import { invoke } from '@tauri-apps/api/core';
import { open } from '@tauri-apps/plugin-dialog';

import {
  BackupRecord,
  LibraryStats,
  NavView,
  Playlist,
  ScanFolder,
  Tag,
  Track,
  WorkspaceConfig,
} from './types';
import { Language, translations } from './i18n';
import { AudioProvider, useAudio } from './context/AudioContext';
import {
  sharedNowPlayingCoverStore,
  syncNowPlayingCoverStoreVersion,
} from './hooks/useNowPlayingCover';
import { buildBatchKeepMetadataFields } from './utils/trackMetadataEdit';
import {
  resolveSyncedGlobalQueryOnSuccess,
  shouldTriggerGlobalTrackLoad,
} from './utils/albumBrowserState';

import { Sidebar } from './components/layout/Sidebar';
import { Header } from './components/layout/Header';
import { MiniPlayer } from './components/player/MiniPlayer';
import { FullPlayer } from './components/player/FullPlayer';

import { OverviewView } from './components/views/OverviewView';
import { AllMusicView } from './components/views/AllMusicView';
import { AlbumsView } from './components/views/AlbumsView';
import { FoldersView } from './components/views/FoldersView';
import { PlaylistsView } from './components/views/PlaylistsView';
import { FavoritesView } from './components/views/FavoritesView';
import { HistoryView } from './components/views/HistoryView';
import { TagsView } from './components/views/TagsView';
import { AnalyticsView } from './components/views/AnalyticsView';
import { FormatsView } from './components/views/FormatsView';
import { BackupsView } from './components/views/BackupsView';
import { SettingsView } from './components/views/SettingsView';

import { TrackDetailModal } from './components/modals/TrackDetailModal';
import { ImportModal } from './components/modals/ImportModal';

function AppShell() {
  const {
    syncTrackMetadata,
    syncTrackFavorite,
    handleTracksDeleted,
    resetPlaybackForRestore,
    refreshPlaybackFromDatabase,
  } = useAudio();
  const [currentView, setCurrentView] = useState<NavView>('overview');
  const [sidebarCollapsed, setSidebarCollapsed] = useState(false);
  const [theme, setTheme] = useState<'dark' | 'light' | 'system'>('dark');
  const [lang, setLang] = useState<Language>('zh-TW');

  // Core Data State
  const [tracks, setTracks] = useState<Track[]>([]);
  const [tags, setTags] = useState<Tag[]>([]);
  const [playlists, setPlaylists] = useState<Playlist[]>([]);
  const [workspaces, setWorkspaces] = useState<WorkspaceConfig[]>([]);
  const [currentWorkspace, setCurrentWorkspace] = useState('');
  const [scanFolders, setScanFolders] = useState<ScanFolder[]>([]);
  const [backupRecords, setBackupRecords] = useState<BackupRecord[]>([]);
  const [stats, setStats] = useState<LibraryStats | null>(null);

  // Search & Filter
  const [searchQuery, setSearchQuery] = useState('');
  const [trackLoadError, setTrackLoadError] = useState<string | null>(null);
  const [isTrackLoading, setIsTrackLoading] = useState(false);
  const [libraryVersion, setLibraryVersion] = useState(0);
  const searchRequestIdRef = useRef(0);
  const lastSyncedGlobalQueryRef = useRef<string | null>(null);

  useEffect(() => {
    syncNowPlayingCoverStoreVersion(sharedNowPlayingCoverStore, libraryVersion);
  }, [libraryVersion]);

  // Modals state
  const [detailTrack, setDetailTrack] = useState<Track | null>(null);
  const [showImportModal, setShowImportModal] = useState(false);

  // Status & Integrity
  const [isVerifying, setIsVerifying] = useState(false);
  const [integrityResult, setIntegrityResult] = useState<{
    intact: number;
    missing: number;
    modified: number;
  } | null>(null);
  const [isScanning, setIsScanning] = useState(false);

  // Load all data from SQLite via Tauri with strict fault isolation
  const loadData = async (overrideQuery?: string) => {
    const query = overrideQuery !== undefined ? overrideQuery : searchQuery;
    const currentReqId = ++searchRequestIdRef.current;

    // 1. Independent Core Track Loading
    setIsTrackLoading(true);
    setTrackLoadError(null);
    if (overrideQuery === undefined) {
      setLibraryVersion((v) => v + 1);
    }
    invoke<Track[]>('get_tracks', {
      keyword: query.trim() || null,
    })
      .then((tList) => {
        // Prevent stale search response from overwriting newer query
        if (currentReqId === searchRequestIdRef.current) {
          lastSyncedGlobalQueryRef.current = resolveSyncedGlobalQueryOnSuccess(
            currentReqId,
            searchRequestIdRef.current,
            query,
            lastSyncedGlobalQueryRef.current
          );
          setTracks(tList);
          setTrackLoadError(null);
        }
      })
      .catch((err) => {
        if (currentReqId === searchRequestIdRef.current) {
          const errMsg = String(err);
          console.error('[IPC Error] get_tracks failed:', errMsg);
          setTrackLoadError(`音樂庫曲目載入失敗 (get_tracks): ${errMsg}`);
        }
      })
      .finally(() => {
        if (currentReqId === searchRequestIdRef.current) {
          setIsTrackLoading(false);
        }
      });

    // 2. Independent Secondary Data Loaders (Each isolated, failure of one does not block others)
    invoke<Tag[]>('get_tags_cmd')
      .then((tgList) => setTags(tgList))
      .catch((err) => console.error('[IPC Error] get_tags_cmd failed:', err));

    invoke<Playlist[]>('get_playlists_cmd')
      .then((pList) => setPlaylists(pList))
      .catch((err) => console.error('[IPC Error] get_playlists_cmd failed:', err));

    invoke<WorkspaceConfig[]>('get_workspaces_cmd')
      .then((wsList) => {
        setWorkspaces(wsList);
        if (wsList.length > 0 && !currentWorkspace) {
          const def = wsList.find((w) => w.is_default) || wsList[0];
          setCurrentWorkspace(def.id);
        }
      })
      .catch((err) => console.error('[IPC Error] get_workspaces_cmd failed:', err));

    invoke<ScanFolder[]>('get_scan_folders')
      .then((sfList) => setScanFolders(sfList))
      .catch((err) => console.error('[IPC Error] get_scan_folders failed:', err));

    invoke<BackupRecord[]>('get_backup_records_cmd')
      .then((bkList) => setBackupRecords(bkList))
      .catch((err) => console.error('[IPC Error] get_backup_records_cmd failed:', err));

    invoke<LibraryStats>('get_library_stats')
      .then((st) => setStats(st))
      .catch((err) => console.error('[IPC Error] get_library_stats failed:', err));
  };

  useEffect(() => {
    if (shouldTriggerGlobalTrackLoad(currentView, searchQuery, lastSyncedGlobalQueryRef.current)) {
      loadData(searchQuery);
    }
  }, [searchQuery, currentView]);

  // Favorites toggle
  const handleToggleFavorite = async (trackId: string, current: boolean) => {
    try {
      const nextFavorite = !current;
      await invoke('set_favorite', { trackId, isFavorite: nextFavorite });
      setTracks((prev) =>
        prev.map((t) => (t.id === trackId ? { ...t, is_favorite: nextFavorite } : t))
      );
      setDetailTrack((prev) =>
        prev && prev.id === trackId ? { ...prev, is_favorite: nextFavorite } : prev
      );
      syncTrackFavorite(trackId, nextFavorite);
      if (stats) {
        setStats({
          ...stats,
          total_favorites: stats.total_favorites + (nextFavorite ? 1 : -1),
        });
      }
    } catch (e) {
      console.error('Failed to toggle favorite:', e);
    }
  };

  // Delete single track (DB only, preserves physical file)
  const handleDeleteTrack = async (trackId: string) => {
    if (!window.confirm('確定要從音樂庫移除此曲目紀錄嗎？\n注意：這只會移除軟體管理紀錄，不會刪除您的實體原始音檔。')) {
      return;
    }
    try {
      await invoke('delete_track', { id: trackId });
      setTracks((prev) => prev.filter((t) => t.id !== trackId));
      setDetailTrack((prev) => (prev && prev.id === trackId ? null : prev));
      handleTracksDeleted([trackId]);
      loadData();
    } catch (e) {
      console.error('Failed to delete track record:', e);
    }
  };

  // Batch delete tracks (handles partial failures cleanly)
  const handleBatchDelete = async (trackIds: string[]) => {
    if (trackIds.length === 0) return;
    if (
      !window.confirm(
        `確定要從音樂庫批次移除選取的 ${trackIds.length} 首曲目紀錄嗎？\n注意：這只會移除軟體管理紀錄，不會刪除您的實體原始音檔。`
      )
    ) {
      return;
    }
    const results = await Promise.allSettled(
      trackIds.map((id) =>
        invoke('delete_track', { id }).then(
          () => ({ id, ok: true as const }),
          (err) => ({ id, ok: false as const, error: String(err) })
        )
      )
    );

    const succeededIds: string[] = [];
    const failedErrors: string[] = [];
    for (const res of results) {
      if (res.status === 'fulfilled') {
        if (res.value.ok) {
          succeededIds.push(res.value.id);
        } else {
          failedErrors.push(res.value.error);
        }
      } else {
        failedErrors.push(String(res.reason));
      }
    }

    if (succeededIds.length > 0) {
      const deletedSet = new Set(succeededIds);
      setTracks((prev) => prev.filter((t) => !deletedSet.has(t.id)));
      setDetailTrack((prev) => (prev && deletedSet.has(prev.id) ? null : prev));
      handleTracksDeleted(succeededIds);
      loadData();
    }

    if (failedErrors.length > 0) {
      console.error('Batch delete encountered failures:', failedErrors);
      const tPlayer = translations[lang].player;
      if (succeededIds.length > 0) {
        alert(tPlayer.batchDeletePartialError(succeededIds.length, failedErrors.length, failedErrors[0]));
      } else {
        alert(tPlayer.batchDeleteFailedError(failedErrors[0]));
      }
    }
  };

  // Batch update material type
  const handleBatchUpdateMaterial = async (trackIds: string[], materialType: string) => {
    const keepFields = buildBatchKeepMetadataFields();
    const results = await Promise.allSettled(
      trackIds.map((id) => {
        const t = tracks.find((tr) => tr.id === id);
        if (!t) return Promise.resolve<Track | null>(null);
        return invoke<Track>('update_track_metadata', {
          id,
          title: t.title,
          artist: t.artist,
          album: keepFields.album,
          albumArtist: keepFields.albumArtist,
          trackNumber: keepFields.trackNumber,
          discNumber: keepFields.discNumber,
          releaseYear: keepFields.releaseYear,
          materialType,
          source: t.source,
          licenseType: t.license_type,
          licenseUrl: t.license_url,
          licenseProof: t.license_proof,
          aiTool: t.ai_tool,
          aiPrompt: t.ai_prompt,
          aiDate: t.ai_date,
          rating: t.rating,
          notes: t.notes,
        });
      })
    );

    const updatedTracks: Track[] = [];
    for (const res of results) {
      if (res.status === 'fulfilled' && res.value) {
        updatedTracks.push(res.value);
      } else if (res.status === 'rejected') {
        console.error('Batch update material item failed:', res.reason);
      }
    }

    if (updatedTracks.length > 0) {
      for (const updated of updatedTracks) {
        syncTrackMetadata(updated);
      }
      loadData();
    }
  };

  // Playlist actions
  const handleCreatePlaylist = async (name: string, desc?: string) => {
    try {
      const pl = await invoke<Playlist>('create_playlist_cmd', { name, description: desc || null });
      setPlaylists((prev) => [...prev, pl]);
    } catch (e) {
      console.error('Failed to create playlist:', e);
    }
  };

  const handleDeletePlaylist = async (id: string) => {
    if (!window.confirm('確定要刪除此播放清單嗎？清單內的音訊素材仍會保留在音樂庫中。')) return;
    try {
      await invoke('delete_playlist_cmd', { id });
      setPlaylists((prev) => prev.filter((p) => p.id !== id));
    } catch (e) {
      console.error('Failed to delete playlist:', e);
    }
  };

  const handleAddToPlaylist = async (playlistId: string, trackIds: string[]) => {
    const count = await invoke<number>('add_tracks_to_playlist_cmd', { playlistId, trackIds });
    await loadData();
    return count;
  };

  const handleCreateAndAddPlaylist = async (name: string, desc: string | undefined, trackIds: string[]) => {
    const pl = await invoke<Playlist>('create_playlist_cmd', { name, description: desc || null });
    if (trackIds.length > 0) {
      await invoke('add_tracks_to_playlist_cmd', { playlistId: pl.id, trackIds });
    }
    await loadData();
    return pl;
  };

  const handleRemoveTrackFromPlaylist = async (playlistId: string, trackId: string) => {
    await invoke('remove_track_from_playlist_cmd', { playlistId, trackId });
    await loadData();
  };

  // Tag actions
  const handleCreateTag = async (name: string, category: Tag['category'], color: string) => {
    try {
      const tg = await invoke<Tag>('create_tag_cmd', { name, category, color });
      setTags((prev) => [...prev, tg]);
    } catch (e) {
      console.error('Failed to create tag:', e);
    }
  };

  const handleUpdateTag = async (id: string, name: string, category: Tag['category'], color: string) => {
    try {
      await invoke('update_tag_cmd', { id, name, category, color });
      setTags((prev) =>
        prev.map((t) => (t.id === id ? { ...t, name, category, color } : t))
      );
    } catch (e) {
      console.error('Failed to update tag:', e);
    }
  };

  const handleDeleteTag = async (id: string) => {
    if (!window.confirm('確定要刪除此標籤嗎？所有曲目的此標籤關聯將同步移除。')) return;
    try {
      await invoke('delete_tag_cmd', { id });
      setTags((prev) => prev.filter((t) => t.id !== id));
      loadData();
    } catch (e) {
      console.error('Failed to delete tag:', e);
    }
  };

  // Folder actions
  const handleAddFolder = async () => {
    try {
      const selected = await open({
        directory: true,
        multiple: false,
        title: '選取要納入索引監控的音樂目錄',
      });
      if (selected && typeof selected === 'string') {
        setIsScanning(true);
        await invoke('scan_folder_cmd', {
          folderPath: selected,
          isRecursive: true,
          copyImport: false,
        });
        await refreshPlaybackFromDatabase();
        loadData();
      }
    } catch (e) {
      console.warn('Folder picker cancelled or error:', e);
    } finally {
      setIsScanning(false);
    }
  };

  const handleRescanFolder = async (folderPath: string, isRecursive: boolean) => {
    setIsScanning(true);
    try {
      await invoke('scan_folder_cmd', {
        folderPath,
        isRecursive,
        copyImport: false,
      });
      await refreshPlaybackFromDatabase();
      loadData();
    } catch (e) {
      console.error('Rescan error:', e);
    } finally {
      setIsScanning(false);
    }
  };

  // Backup & Restore
  const handleCreateBackup = async (destDir: string, type: 'data_only' | 'full') => {
    try {
      const rec = await invoke<BackupRecord>('create_backup_cmd', {
        destinationFolder: destDir,
        backupType: type,
      });
      setBackupRecords((prev) => [rec, ...prev]);
      alert(`備份建立成功！已產生備份檔案: ${rec.backup_path}`);
    } catch (e) {
      alert(`備份建立失敗: ${String(e)}`);
    }
  };

  const handleRestoreBackup = async (filePath: string) => {
    if (
      !window.confirm(
        `確定要從備份檔案還原資料庫嗎？\n系統將自動建立目前狀態快照 (pre_restore_backup.db)。\n注意：這不會刪除任何實體音檔。`
      )
    ) {
      return;
    }
    try {
      await invoke('restore_backup_cmd', { backupFilePath: filePath });
      resetPlaybackForRestore();
      setDetailTrack(null);
      loadData();
      alert('還原成功！系統將重新載入音樂庫資料。');
    } catch (e) {
      alert(`還原失敗: ${String(e)}`);
    }
  };

  // Integrity Check
  const handleVerifyIntegrity = async () => {
    setIsVerifying(true);
    try {
      const res = await invoke<{ intact: number; missing: number; modified: number }>(
        'verify_integrity_cmd'
      );
      setIntegrityResult(res);
      await refreshPlaybackFromDatabase();
      loadData();
    } catch (e) {
      console.error('Integrity check failed:', e);
    } finally {
      setIsVerifying(false);
    }
  };

  const favoritesCount = tracks.filter((t) => t.is_favorite).length;

  return (
      <div className="flex h-screen w-screen overflow-hidden bg-slate-950 text-slate-100 select-none">
        {/* Left: Sidebar Navigation */}
        <Sidebar
          currentView={currentView}
          onSelectView={setCurrentView}
          collapsed={sidebarCollapsed}
          onToggleCollapse={() => setSidebarCollapsed(!sidebarCollapsed)}
          lang={lang}
          trackCount={tracks.length}
          favoritesCount={favoritesCount}
        />

        {/* Center: Main App Column */}
        <div className="flex-1 flex flex-col min-w-0 h-full overflow-hidden">
          {/* Top Header */}
          <Header
            searchQuery={searchQuery}
            onSearchChange={setSearchQuery}
            onOpenImport={() => setShowImportModal(true)}
            workspaces={workspaces}
            currentWorkspace={currentWorkspace}
            onSelectWorkspace={setCurrentWorkspace}
            theme={theme}
            onToggleTheme={() =>
              setTheme((th) => (th === 'dark' ? 'light' : th === 'light' ? 'system' : 'dark'))
            }
            lang={lang}
            onChangeLang={setLang}
            integrityStatus={
              integrityResult
                ? { missing: integrityResult.missing, modified: integrityResult.modified }
                : null
            }
          />

          {/* Central Workspace Content */}
          <main className="flex-1 overflow-hidden bg-slate-900/40">
            {currentView === 'overview' && (
              <OverviewView
                stats={stats}
                tracks={tracks}
                onNavigate={setCurrentView}
                onOpenImport={() => setShowImportModal(true)}
                lang={lang}
              />
            )}
            {currentView === 'all' && (
              <AllMusicView
                tracks={tracks}
                playlists={playlists}
                onToggleFavorite={handleToggleFavorite}
                onOpenDetail={(track) => setDetailTrack(track)}
                onDeleteTrack={handleDeleteTrack}
                onBatchDelete={handleBatchDelete}
                onBatchUpdateMaterial={handleBatchUpdateMaterial}
                onAddToPlaylist={handleAddToPlaylist}
                onCreateAndAddPlaylist={handleCreateAndAddPlaylist}
                lang={lang}
                trackLoadError={trackLoadError}
                onRetry={() => loadData()}
              />
            )}
            {currentView === 'albums' && (
              <AlbumsView
                lang={lang}
                libraryVersion={libraryVersion}
                isGlobalOverlayOpen={showImportModal || Boolean(detailTrack)}
              />
            )}
            {currentView === 'folders' && (
              <FoldersView
                folders={scanFolders}
                onAddFolder={handleAddFolder}
                onRescanFolder={handleRescanFolder}
                onDeleteFolder={async (id) => {
                  await invoke('delete_scan_folder', { id });
                  setScanFolders((prev) => prev.filter((f) => f.id !== id));
                }}
                isScanning={isScanning}
                lang={lang}
              />
            )}
            {currentView === 'playlists' && (
              <PlaylistsView
                playlists={playlists}
                tracks={tracks}
                onCreatePlaylist={handleCreatePlaylist}
                onDeletePlaylist={handleDeletePlaylist}
                onRemoveTrackFromPlaylist={handleRemoveTrackFromPlaylist}
                lang={lang}
              />
            )}
            {currentView === 'favorites' && (
              <FavoritesView
                tracks={tracks}
                onToggleFavorite={handleToggleFavorite}
                onOpenDetail={(track) => setDetailTrack(track)}
                lang={lang}
              />
            )}
            {currentView === 'history' && <HistoryView tracks={tracks} lang={lang} />}
            {currentView === 'tags' && (
              <TagsView
                tags={tags}
                onCreateTag={handleCreateTag}
                onUpdateTag={handleUpdateTag}
                onDeleteTag={handleDeleteTag}
                lang={lang}
              />
            )}
            {currentView === 'analytics' && (
              <AnalyticsView stats={stats} tracks={tracks} lang={lang} />
            )}
            {currentView === 'formats' && <FormatsView lang={lang} />}
            {currentView === 'backups' && (
              <BackupsView
                backupRecords={backupRecords}
                onCreateBackup={handleCreateBackup}
                onRestoreBackup={handleRestoreBackup}
                onVerifyIntegrity={handleVerifyIntegrity}
                integrityResult={integrityResult}
                isVerifying={isVerifying}
                lang={lang}
              />
            )}
            {currentView === 'settings' && (
              <SettingsView
                theme={theme}
                onSetTheme={setTheme}
                lang={lang}
                onSetLang={setLang}
              />
            )}
          </main>

          {/* Bottom Persistent Mini Player */}
          <MiniPlayer lang={lang} />
        </div>

        {/* Full Player Overlay */}
        <FullPlayer lang={lang} />

        {/* Detail & Edit Modal */}
        {detailTrack && (
          <TrackDetailModal
            track={detailTrack}
            allTags={tags}
            onClose={() => setDetailTrack(null)}
            onUpdateTrack={(updated) => {
              setTracks((prev) => prev.map((t) => (t.id === updated.id ? updated : t)));
              setDetailTrack(updated);
              setLibraryVersion((v) => v + 1);
              syncTrackMetadata(updated);
            }}
            lang={lang}
          />
        )}

        {/* Import Modal */}
        {showImportModal && (
          <ImportModal
            onClose={() => setShowImportModal(false)}
            onImportComplete={() => {
              void refreshPlaybackFromDatabase();
              loadData();
              setShowImportModal(false);
            }}
            lang={lang}
          />
        )}
      </div>
  );
}

export function App() {
  return (
    <AudioProvider>
      <AppShell />
    </AudioProvider>
  );
}

export default App;
