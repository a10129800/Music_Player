import React, { useCallback, useEffect, useMemo, useRef, useState } from 'react';
import { invoke } from '@tauri-apps/api/core';
import {
  AlertCircle,
  ArrowDownAZ,
  ArrowUpAZ,
  Clock,
  Disc3,
  HelpCircle,
  Music2,
  RefreshCw,
  Search,
  Sparkles,
} from 'lucide-react';
import { AlbumSummary, PagedResult } from '../../types';
import { Language, translations } from '../../i18n';
import { useLazyTrackCovers } from '../../hooks/useLazyTrackCovers';
import { DEFAULT_ALBUMS_PAGE_SIZE, runAlbumPagedQuery } from '../../utils/albumBrowserState';
import { AlbumDetailView } from './AlbumDetailView';
import { TrackCoverImage } from '../common/TrackCoverImage';
import { PaginationBar } from '../common/PaginationBar';

export const ALBUMS_PAGE_SIZE = DEFAULT_ALBUMS_PAGE_SIZE;

type PagedAlbumsResult = PagedResult<AlbumSummary>;
type AlbumSortBy = 'title' | 'artist' | 'year' | 'track_count' | 'duration';

interface AlbumsViewProps {
  lang: Language;
  libraryVersion?: number;
  isGlobalOverlayOpen?: boolean;
}

function defaultAscForSort(sort: AlbumSortBy): boolean {
  return sort === 'title' || sort === 'artist';
}

function formatTotalDuration(ms: number): string {
  const totalSecs = Math.max(0, Math.floor(ms / 1000));
  const hours = Math.floor(totalSecs / 3600);
  const mins = Math.floor((totalSecs % 3600) / 60);
  const secs = totalSecs % 60;
  if (hours > 0) {
    return `${hours}:${mins.toString().padStart(2, '0')}:${secs.toString().padStart(2, '0')}`;
  }
  return `${mins}:${secs.toString().padStart(2, '0')}`;
}

export const AlbumsView: React.FC<AlbumsViewProps> = ({
  lang,
  libraryVersion = 0,
  isGlobalOverlayOpen = false,
}) => {
  const t = translations[lang];
  const copy = t.albumsView;

  const [searchInput, setSearchInput] = useState('');
  const [debouncedKeyword, setDebouncedKeyword] = useState('');
  const [sortBy, setSortBy] = useState<AlbumSortBy>('title');
  const [sortAsc, setSortAsc] = useState<boolean>(true);
  const [offset, setOffset] = useState<number>(0);
  const [selectedAlbumId, setSelectedAlbumId] = useState<string | null>(null);
  const [selectedInitialCover, setSelectedInitialCover] = useState<string | null>(null);

  const [pagedResult, setPagedResult] = useState<PagedResult<AlbumSummary>>({
    items: [],
    total: 0,
    offset: 0,
    limit: ALBUMS_PAGE_SIZE,
    has_more: false,
  });
  const [isLoading, setIsLoading] = useState<boolean>(true);
  const [errorMsg, setErrorMsg] = useState<string | null>(null);

  const requestSeqRef = useRef(0);
  const lastDebouncedKwRef = useRef('');

  // Debounce in-page search input cleanly without touching App-level full-library get_tracks
  useEffect(() => {
    const timer = window.setTimeout(() => {
      const nextKw = searchInput.trim();
      if (lastDebouncedKwRef.current !== nextKw) {
        lastDebouncedKwRef.current = nextKw;
        setDebouncedKeyword(nextKw);
        setOffset(0);
      }
    }, 250);
    return () => window.clearTimeout(timer);
  }, [searchInput]);

  const fetchAlbums = useCallback(async () => {
    await runAlbumPagedQuery(
      {
        keyword: debouncedKeyword,
        sortBy,
        sortAsc,
        offset,
        limit: ALBUMS_PAGE_SIZE,
      },
      requestSeqRef,
      (args) => invoke<PagedAlbumsResult>('get_albums_paged_cmd', args),
      {
        onLoadingChange: setIsLoading,
        onError: setErrorMsg,
        onSuccess: setPagedResult,
        onOffsetAdjusted: (correctedOffset) => setOffset(correctedOffset),
      }
    );
  }, [debouncedKeyword, sortBy, sortAsc, offset, libraryVersion]);

  useEffect(() => {
    fetchAlbums();
  }, [fetchAlbums]);

  const representativeTrackIds = useMemo(
    () => pagedResult.items.map((album) => album.representative_track_id),
    [pagedResult.items]
  );

  const { getCover } = useLazyTrackCovers(representativeTrackIds, { libraryVersion });

  const handleSortChange = (nextSort: AlbumSortBy) => {
    setSortBy(nextSort);
    setSortAsc(defaultAscForSort(nextSort));
    setOffset(0);
  };

  const handleToggleDirection = () => {
    setSortAsc((prev) => !prev);
    setOffset(0);
  };

  const handleOpenAlbumDetail = (albumId: string, coverUrl: string | null) => {
    setSelectedInitialCover(coverUrl);
    setSelectedAlbumId(albumId);
  };

  const handleBackToAlbums = useCallback(() => {
    setSelectedAlbumId(null);
  }, []);

  return (
    <>
      {selectedAlbumId && (
        <AlbumDetailView
          key={selectedAlbumId}
          albumId={selectedAlbumId}
          initialCoverUrl={selectedInitialCover}
          lang={lang}
          libraryVersion={libraryVersion}
          isGlobalOverlayOpen={isGlobalOverlayOpen}
          onBack={handleBackToAlbums}
        />
      )}
      <div
        className={
          selectedAlbumId ? 'hidden' : 'flex flex-col h-full overflow-hidden p-6 space-y-4'
        }
      >
      {/* Header & Controls Toolbar */}
      <div className="flex flex-wrap items-center justify-between gap-3 bg-slate-900/80 border border-slate-800/80 p-4 rounded-2xl shrink-0">
        <div>
          <h1 className="text-lg font-bold text-white flex items-center gap-2">
            <Disc3 className="w-5 h-5 text-indigo-400" />
            <span>{copy.title}</span>
          </h1>
          <p className="text-xs text-slate-400 mt-0.5">{copy.subtitle}</p>
        </div>

        <div className="flex flex-wrap items-center gap-2.5">
          {/* Independent In-Page Album Search */}
          <div className="relative w-64 max-w-full">
            <Search className="absolute left-3 top-1/2 -translate-y-1/2 w-3.5 h-3.5 text-slate-400" />
            <input
              type="text"
              value={searchInput}
              onChange={(e) => setSearchInput(e.target.value)}
              placeholder={copy.searchPlaceholder}
              className="w-full pl-9 pr-12 py-1.5 bg-slate-950 border border-slate-800 rounded-xl text-xs text-slate-200 placeholder-slate-500 focus:outline-none focus:border-indigo-500 focus:ring-1 focus:ring-indigo-500/40 transition"
            />
            {searchInput && (
              <button
                type="button"
                onClick={() => setSearchInput('')}
                className="absolute right-2 top-1/2 -translate-y-1/2 text-[10px] text-slate-400 hover:text-white px-1.5 py-0.5 rounded bg-slate-800"
              >
                ESC
              </button>
            )}
          </div>

          {/* Sort Field Selector */}
          <div className="flex items-center gap-1.5 bg-slate-950 border border-slate-800 px-3 py-1.5 rounded-xl text-xs">
            <select
              value={sortBy}
              onChange={(e) => handleSortChange(e.target.value as AlbumSortBy)}
              className="bg-transparent border-none text-slate-200 focus:outline-none cursor-pointer"
            >
              <option value="title" className="bg-slate-900 text-white">
                {copy.sortByTitle}
              </option>
              <option value="artist" className="bg-slate-900 text-white">
                {copy.sortByArtist}
              </option>
              <option value="year" className="bg-slate-900 text-white">
                {copy.sortByYear}
              </option>
              <option value="track_count" className="bg-slate-900 text-white">
                {copy.sortByTrackCount}
              </option>
              <option value="duration" className="bg-slate-900 text-white">
                {copy.sortByDuration}
              </option>
            </select>
          </div>

          {/* Ascending / Descending Toggle */}
          <button
            type="button"
            onClick={handleToggleDirection}
            title={sortAsc ? copy.asc : copy.desc}
            className="flex items-center gap-1.5 px-3 py-1.5 rounded-xl bg-slate-950 border border-slate-800 text-xs text-slate-300 hover:text-white hover:border-slate-700 transition"
          >
            {sortAsc ? (
              <ArrowUpAZ className="w-3.5 h-3.5 text-indigo-400" />
            ) : (
              <ArrowDownAZ className="w-3.5 h-3.5 text-indigo-400" />
            )}
            <span>{sortAsc ? copy.asc : copy.desc}</span>
          </button>
        </div>
      </div>

      {/* Main Content Area */}
      <div className="flex-1 overflow-y-auto pr-1">
        {errorMsg ? (
          <div className="flex flex-col items-center justify-center h-64 bg-slate-900/60 border border-rose-500/30 rounded-2xl p-6 text-center space-y-3">
            <AlertCircle className="w-10 h-10 text-rose-400" />
            <div className="space-y-1">
              <p className="text-sm font-semibold text-rose-200">{copy.loadError}</p>
              <p className="text-xs text-rose-300/80 font-mono break-all max-w-xl">{errorMsg}</p>
            </div>
            <button
              type="button"
              onClick={fetchAlbums}
              className="flex items-center gap-1.5 px-4 py-2 rounded-xl bg-rose-500/20 hover:bg-rose-500/30 border border-rose-500/40 text-rose-200 text-xs font-medium transition"
            >
              <RefreshCw className="w-3.5 h-3.5" />
              <span>{copy.retry}</span>
            </button>
          </div>
        ) : isLoading && pagedResult.items.length === 0 ? (
          <div className="grid grid-cols-2 sm:grid-cols-3 md:grid-cols-4 lg:grid-cols-5 xl:grid-cols-6 gap-4">
            {Array.from({ length: 12 }).map((_, i) => (
              <div
                key={i}
                className="bg-slate-900/70 border border-slate-800/80 rounded-2xl p-3 space-y-3 animate-pulse"
              >
                <div className="aspect-square rounded-xl bg-slate-800/80" />
                <div className="h-3.5 bg-slate-800 rounded w-3/4" />
                <div className="h-3 bg-slate-800/70 rounded w-1/2" />
              </div>
            ))}
          </div>
        ) : pagedResult.items.length === 0 ? (
          <div className="flex flex-col items-center justify-center h-64 bg-slate-900/50 border border-slate-800/70 rounded-2xl p-6 text-center space-y-2">
            <Disc3 className="w-10 h-10 text-slate-600" />
            <p className="text-sm font-medium text-slate-300">
              {debouncedKeyword ? copy.emptySearch : copy.emptyLibrary}
            </p>
          </div>
        ) : (
          <div
            className={`grid grid-cols-2 sm:grid-cols-3 md:grid-cols-4 lg:grid-cols-5 xl:grid-cols-6 gap-4 transition-opacity ${
              isLoading ? 'opacity-60' : 'opacity-100'
            }`}
          >
            {pagedResult.items.map((album) => {
              const coverUrl = getCover(album.representative_track_id);
              const displayTitle = album.is_virtual_singles
                ? copy.virtualSinglesTitle
                : album.title;

              const artistDisplay = album.effective_album_artist || copy.unknownArtist;

              return (
                <div
                  key={album.album_id}
                  role="button"
                  tabIndex={0}
                  onClick={() => handleOpenAlbumDetail(album.album_id, coverUrl)}
                  onKeyDown={(e) => {
                    if (e.key === 'Enter' || e.key === ' ') {
                      e.preventDefault();
                      handleOpenAlbumDetail(album.album_id, coverUrl);
                    }
                  }}
                  className={`group flex flex-col rounded-2xl p-3 border transition cursor-pointer select-none focus:outline-none focus:ring-2 focus:ring-indigo-500/50 ${
                    album.is_virtual_singles
                      ? 'bg-gradient-to-b from-violet-950/30 to-slate-900/80 border-violet-500/30 hover:border-violet-400/60'
                      : album.is_uncertain
                        ? 'bg-slate-900/85 border-amber-500/30 hover:border-amber-400/60'
                        : 'bg-slate-900/80 border-slate-800/80 hover:border-indigo-500/50'
                  }`}
                >
                  {/* Cover Art */}
                  <div className="relative aspect-square rounded-xl overflow-hidden bg-slate-950 border border-slate-800/80 mb-3 shrink-0">
                    <TrackCoverImage
                      coverUrl={coverUrl}
                      alt={displayTitle}
                      isVirtualSingles={album.is_virtual_singles}
                    />

                    {/* Top-Left Status Badges */}
                    <div className="absolute top-2 left-2 flex flex-wrap gap-1">
                      {album.is_virtual_singles && (
                        <span className="inline-flex items-center gap-1 px-2 py-0.5 rounded-md bg-violet-600/90 text-white text-[10px] font-semibold shadow">
                          <Music2 className="w-2.5 h-2.5" />
                          {copy.virtualSinglesBadge}
                        </span>
                      )}
                      {album.is_uncertain && (
                        <span
                          title={copy.uncertainTitle}
                          className="inline-flex items-center gap-1 px-2 py-0.5 rounded-md bg-amber-500/90 text-slate-950 text-[10px] font-bold shadow"
                        >
                          <HelpCircle className="w-2.5 h-2.5" />
                          {copy.uncertainBadge}
                        </span>
                      )}
                    </div>

                    {/* Top-Right Multi-disc Badge */}
                    {album.disc_count > 1 && (
                      <span className="absolute top-2 right-2 px-1.5 py-0.5 rounded-md bg-slate-950/80 border border-slate-700/70 text-[10px] font-mono text-slate-200">
                        {album.disc_count} {copy.discsUnit}
                      </span>
                    )}
                  </div>

                  {/* Album Title */}
                  <h3
                    className="text-sm font-semibold text-white truncate"
                    title={displayTitle}
                  >
                    {displayTitle}
                  </h3>

                  {/* Effective Album Artist (clear inferred distinction) */}
                  <div className="flex items-center gap-1 mt-0.5 min-w-0">
                    <span
                      className={`text-xs truncate ${
                        album.effective_album_artist ? 'text-slate-300' : 'text-slate-500'
                      }`}
                      title={artistDisplay}
                    >
                      {artistDisplay}
                    </span>
                    {album.is_album_artist_inferred &&
                      album.effective_album_artist &&
                      !album.effective_album_artist.includes('推定') && (
                        <span className="shrink-0 inline-flex items-center gap-0.5 px-1.5 py-0.2 rounded bg-slate-800 text-[10px] text-slate-400 border border-slate-700/60">
                          <Sparkles className="w-2.5 h-2.5" />
                          {copy.inferredTag}
                        </span>
                      )}
                  </div>

                  {/* Uncertain speculative hint (clearly marked as unconfirmed speculation) */}
                  {album.is_uncertain && album.suggested_album_artist_hint && (
                    <div
                      className="mt-1.5 px-2 py-1 rounded-lg bg-amber-500/10 border border-amber-500/20 text-[10px] text-amber-300/90 truncate"
                      title={`${copy.hintPrefix}: ${album.suggested_album_artist_hint} (${copy.hintDisclaimer})`}
                    >
                      {copy.hintPrefix}: {album.suggested_album_artist_hint} ({copy.hintDisclaimer})
                    </div>
                  )}

                  {/* Metadata Footer */}
                  <div className="mt-auto pt-2.5 flex items-center justify-between text-[11px] text-slate-400 font-mono border-t border-slate-800/60">
                    <span>
                      {album.track_count} {copy.tracksUnit}
                    </span>
                    <div className="flex items-center gap-2">
                      {album.release_year !== null && <span>{album.release_year}</span>}
                      <span className="inline-flex items-center gap-0.5 text-slate-500">
                        <Clock className="w-3 h-3" />
                        {formatTotalDuration(album.total_duration_ms)}
                      </span>
                    </div>
                  </div>
                </div>
              );
            })}
          </div>
        )}
      </div>

      {/* Shared Pagination Bar */}
      <PaginationBar
        total={pagedResult.total}
        offset={pagedResult.offset}
        limit={pagedResult.limit}
        onPageChange={(nextOffset) => setOffset(nextOffset)}
        disabled={isLoading}
        labels={{
          totalItems: copy.totalAlbums(pagedResult.total),
          firstPage: copy.firstPage,
          prevPage: copy.prevPage,
          nextPage: copy.nextPage,
          lastPage: copy.lastPage,
          pageSummary: copy.pageOf,
        }}
      />
    </div>
    </>
  );
};
