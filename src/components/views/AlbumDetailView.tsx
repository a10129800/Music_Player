import React, { useCallback, useEffect, useMemo, useRef, useState } from 'react';
import { invoke } from '@tauri-apps/api/core';
import {
  AlertCircle,
  ArrowLeft,
  Calendar,
  CheckCircle2,
  Clock,
  Disc3,
  HelpCircle,
  ListPlus,
  Music2,
  Play,
  Plus,
  RefreshCw,
  Sparkles,
  Volume2,
} from 'lucide-react';
import { AlbumDetail, AlbumTrackItem, Track } from '../../types';
import { Language, translations } from '../../i18n';
import { useAudio } from '../../context/AudioContext';
import { useLazyTrackCovers } from '../../hooks/useLazyTrackCovers';
import { TrackCoverImage } from '../common/TrackCoverImage';
import { isTrackPlayable } from '../../utils/playbackQueue';
import {
  fetchAlbumTracksForPlayback,
  formatAlbumDuration,
  formatTrackAudioSpec,
  formatTrackNumberDisplay,
  resolveAlbumPlayErrorMessage,
  runAlbumDetailQuery,
  runLatestAlbumPlayAction,
  shouldHandleAlbumDetailEscape,
  sortAndGroupAlbumTracks,
} from '../../utils/albumDetailState';

interface AlbumDetailViewProps {
  albumId: string;
  initialCoverUrl?: string | null;
  lang: Language;
  libraryVersion?: number;
  isGlobalOverlayOpen?: boolean;
  onBack: () => void;
}

export const AlbumDetailView: React.FC<AlbumDetailViewProps> = ({
  albumId,
  initialCoverUrl = null,
  lang,
  libraryVersion = 0,
  isGlobalOverlayOpen = false,
  onBack,
}) => {
  const t = translations[lang];
  const copy = t.albumDetail;
  const { playTrack, addTracksToQueue, currentTrack, isPlaying, isExpanded } = useAudio();

  const [detail, setDetail] = useState<AlbumDetail | null>(null);
  const [isLoading, setIsLoading] = useState<boolean>(true);
  const [errorMsg, setErrorMsg] = useState<string | null>(null);
  const [actionNotice, setActionNotice] = useState<{
    type: 'success' | 'error';
    text: string;
  } | null>(null);
  const [isResolvingPlayback, setIsResolvingPlayback] = useState<boolean>(false);

  const detailSeqRef = useRef(0);
  const playActionSeqRef = useRef(0);
  const mountedRef = useRef(true);

  useEffect(() => {
    mountedRef.current = true;
    return () => {
      mountedRef.current = false;
      detailSeqRef.current += 1;
      playActionSeqRef.current += 1;
    };
  }, []);

  // Support Escape key to return to the album grid cleanly unless blocked by overlays/inputs
  useEffect(() => {
    const onKeyDown = (e: KeyboardEvent) => {
      const rawTarget = e.target;
      const targetEl =
        rawTarget instanceof HTMLElement
          ? rawTarget
          : rawTarget instanceof Node
            ? rawTarget.parentElement
            : null;

      if (
        !shouldHandleAlbumDetailEscape({
          key: e.key,
          defaultPrevented: e.defaultPrevented,
          isExpanded,
          isGlobalOverlayOpen,
          targetTagName: targetEl?.tagName ?? null,
          isContentEditable: Boolean(targetEl?.isContentEditable),
        })
      ) {
        return;
      }

      onBack();
    };
    window.addEventListener('keydown', onKeyDown);
    return () => window.removeEventListener('keydown', onKeyDown);
  }, [onBack, isExpanded, isGlobalOverlayOpen]);

  const fetchDetail = useCallback(async () => {
    setDetail(null);
    setActionNotice(null);
    await runAlbumDetailQuery(
      albumId,
      detailSeqRef,
      (id) => invoke<AlbumDetail | null>('get_album_detail_cmd', { albumId: id }),
      {
        onLoadingChange: (loading) => {
          if (mountedRef.current) setIsLoading(loading);
        },
        onError: (msg) => {
          if (mountedRef.current) setErrorMsg(msg);
        },
        onSuccess: (res) => {
          if (mountedRef.current) setDetail(res);
        },
      }
    );
  }, [albumId, libraryVersion]);

  useEffect(() => {
    fetchDetail();
  }, [fetchDetail]);

  const heroTrackIds = useMemo(
    () => (detail?.summary.representative_track_id ? [detail.summary.representative_track_id] : []),
    [detail?.summary.representative_track_id]
  );
  const { getCover } = useLazyTrackCovers(heroTrackIds, { libraryVersion });

  const grouped = useMemo(
    () =>
      detail
        ? sortAndGroupAlbumTracks(detail.tracks, detail.summary.disc_count)
        : sortAndGroupAlbumTracks([], 1),
    [detail]
  );

  const invokeGetTracksByIds = useCallback(
    (trackIds: string[], includeCovers: boolean) =>
      invoke<Track[]>('get_tracks_by_ids_cmd', { trackIds, includeCovers }),
    []
  );

  const startPlaybackWithAlbumQueue = async (targetTrackId: string | null) => {
    setActionNotice(null);
    if (grouped.playableTracks.length === 0) {
      setActionNotice({
        type: 'error',
        text: resolveAlbumPlayErrorMessage(
          'no_playable_tracks',
          copy,
          Boolean(detail && detail.tracks.length > 0)
        ),
      });
      return;
    }

    setIsResolvingPlayback(true);
    const seqSnapshot = playActionSeqRef.current + 1;

    await runLatestAlbumPlayAction(
      playActionSeqRef,
      () =>
        fetchAlbumTracksForPlayback(grouped.playableTracks, targetTrackId, invokeGetTracksByIds),
      (res) => {
        if (!mountedRef.current) return;
        if (res.targetTrack && res.queueTracks.length > 0) {
          playTrack(res.targetTrack, res.queueTracks);
          return;
        }
        setActionNotice({
          type: 'error',
          text: resolveAlbumPlayErrorMessage(
            res.failureReason,
            copy,
            Boolean(detail && detail.tracks.length > 0)
          ),
        });
      },
      (err) => {
        if (!mountedRef.current) return;
        console.error('[IPC Error] get_tracks_by_ids_cmd playback failed:', err);
        setActionNotice({ type: 'error', text: `${copy.playLoadError}: ${String(err)}` });
      }
    );

    if (mountedRef.current && playActionSeqRef.current === seqSnapshot) {
      setIsResolvingPlayback(false);
    }
  };

  const enqueueAlbumItems = async (itemsToEnqueue: readonly AlbumTrackItem[]) => {
    const playableItems = itemsToEnqueue.filter((item) =>
      isTrackPlayable({ status: item.status as Track['status'] })
    );
    if (playableItems.length === 0) {
      setActionNotice({ type: 'error', text: copy.addedZeroToQueue });
      return;
    }

    setActionNotice(null);
    setIsResolvingPlayback(true);
    const seqSnapshot = playActionSeqRef.current + 1;

    await runLatestAlbumPlayAction(
      playActionSeqRef,
      () =>
        fetchAlbumTracksForPlayback(playableItems, null, invokeGetTracksByIds),
      (res) => {
        if (!mountedRef.current) return;
        const added = addTracksToQueue(res.queueTracks);
        setActionNotice({
          type: added > 0 ? 'success' : 'error',
          text: added > 0 ? copy.addedToQueue(added) : copy.addedZeroToQueue,
        });
      },
      (err) => {
        if (!mountedRef.current) return;
        console.error('[IPC Error] get_tracks_by_ids_cmd enqueue failed:', err);
        setActionNotice({ type: 'error', text: `${copy.playLoadError}: ${String(err)}` });
      }
    );

    if (mountedRef.current && playActionSeqRef.current === seqSnapshot) {
      setIsResolvingPlayback(false);
    }
  };

  const statusBadgeLabel = (status: string): string => {
    switch (status) {
      case 'missing':
        return copy.statusMissing;
      case 'unreadable':
        return copy.statusUnreadable;
      case 'pending_relocation':
        return copy.statusPendingRelocation;
      default:
        return status;
    }
  };

  const summary = detail?.summary;
  const heroCoverUrl =
    (summary?.representative_track_id ? getCover(summary.representative_track_id) : null) ??
    initialCoverUrl;
  const displayTitle = summary
    ? summary.is_virtual_singles
      ? copy.virtualSinglesTitle
      : summary.title
    : '';
  const artistDisplay = summary?.effective_album_artist || copy.unknownArtist;

  return (
    <div className="flex flex-col h-full overflow-hidden p-6 space-y-4">
      {/* Top Back Navigation Bar */}
      <div className="flex items-center justify-between gap-3 shrink-0">
        <button
          type="button"
          onClick={onBack}
          className="inline-flex items-center gap-2 px-3.5 py-2 rounded-xl bg-slate-900/90 hover:bg-slate-800 border border-slate-800 hover:border-slate-700 text-xs font-medium text-slate-200 transition cursor-pointer"
        >
          <ArrowLeft className="w-4 h-4 text-indigo-400" />
          <span>{copy.backToAlbums}</span>
        </button>

        {summary && (
          <span className="text-xs text-slate-400 truncate max-w-md font-medium">
            {displayTitle}
          </span>
        )}
      </div>

      {/* Main Content */}
      <div className="flex-1 overflow-y-auto pr-1 space-y-4">
        {errorMsg ? (
          <div className="flex flex-col items-center justify-center h-72 bg-slate-900/60 border border-rose-500/30 rounded-2xl p-6 text-center space-y-3">
            <AlertCircle className="w-10 h-10 text-rose-400" />
            <div className="space-y-1">
              <p className="text-sm font-semibold text-rose-200">{copy.loadError}</p>
              <p className="text-xs text-rose-300/80 font-mono break-all max-w-xl">{errorMsg}</p>
            </div>
            <div className="flex items-center gap-2">
              <button
                type="button"
                onClick={fetchDetail}
                className="flex items-center gap-1.5 px-4 py-2 rounded-xl bg-rose-500/20 hover:bg-rose-500/30 border border-rose-500/40 text-rose-200 text-xs font-medium transition cursor-pointer"
              >
                <RefreshCw className="w-3.5 h-3.5" />
                <span>{copy.retry}</span>
              </button>
              <button
                type="button"
                onClick={onBack}
                className="px-4 py-2 rounded-xl bg-slate-800 hover:bg-slate-700 text-slate-200 text-xs font-medium transition cursor-pointer"
              >
                {copy.backToAlbums}
              </button>
            </div>
          </div>
        ) : isLoading ? (
          <div className="space-y-4 animate-pulse">
            <div className="bg-slate-900/80 border border-slate-800/80 rounded-2xl p-6 flex flex-col sm:flex-row gap-6">
              <div className="w-40 h-40 rounded-2xl bg-slate-800 shrink-0" />
              <div className="flex-1 space-y-3 py-2">
                <div className="h-5 bg-slate-800 rounded w-1/4" />
                <div className="h-7 bg-slate-800 rounded w-1/2" />
                <div className="h-4 bg-slate-800/70 rounded w-1/3" />
                <div className="flex gap-2 pt-3">
                  <div className="h-9 bg-slate-800 rounded-xl w-32" />
                  <div className="h-9 bg-slate-800 rounded-xl w-32" />
                </div>
              </div>
            </div>
            <div className="bg-slate-900/70 border border-slate-800/80 rounded-2xl p-4 space-y-2.5">
              {Array.from({ length: 6 }).map((_, i) => (
                <div key={i} className="h-10 bg-slate-800/60 rounded-xl" />
              ))}
            </div>
          </div>
        ) : !detail || !summary ? (
          <div className="flex flex-col items-center justify-center h-72 bg-slate-900/50 border border-slate-800/70 rounded-2xl p-6 text-center space-y-3">
            <Disc3 className="w-10 h-10 text-slate-600" />
            <div className="space-y-1">
              <p className="text-sm font-semibold text-slate-200">{copy.notFoundTitle}</p>
              <p className="text-xs text-slate-400">{copy.notFoundDesc}</p>
            </div>
            <button
              type="button"
              onClick={onBack}
              className="inline-flex items-center gap-1.5 px-4 py-2 rounded-xl bg-slate-800 hover:bg-slate-700 text-slate-200 text-xs font-medium transition cursor-pointer"
            >
              <ArrowLeft className="w-3.5 h-3.5" />
              <span>{copy.backToAlbums}</span>
            </button>
          </div>
        ) : (
          <>
            {/* Album Hero Header Card */}
            <div
              className={`rounded-2xl p-6 border flex flex-col md:flex-row gap-6 ${
                summary.is_virtual_singles
                  ? 'bg-gradient-to-br from-violet-950/40 via-slate-900/90 to-slate-900 border-violet-500/30'
                  : summary.is_uncertain
                    ? 'bg-slate-900/90 border-amber-500/30'
                    : 'bg-slate-900/85 border-slate-800/80'
              }`}
            >
              {/* Artwork */}
              <div className="w-40 h-40 sm:w-44 sm:h-44 rounded-2xl overflow-hidden bg-slate-950 border border-slate-800/80 shadow-xl shrink-0">
                <TrackCoverImage
                  coverUrl={heroCoverUrl}
                  alt={displayTitle}
                  isVirtualSingles={summary.is_virtual_singles}
                  iconClassName="w-14 h-14"
                />
              </div>

              {/* Metadata & Actions */}
              <div className="flex-1 flex flex-col justify-between min-w-0 space-y-4">
                <div className="space-y-2">
                  {/* Classification Badges */}
                  <div className="flex flex-wrap items-center gap-2">
                    {summary.is_virtual_singles ? (
                      <span className="inline-flex items-center gap-1 px-2.5 py-0.5 rounded-full bg-violet-600/90 text-white text-[11px] font-semibold">
                        <Music2 className="w-3 h-3" />
                        {copy.virtualSinglesBadge}
                      </span>
                    ) : summary.is_uncertain ? (
                      <span
                        title={copy.uncertainTitle}
                        className="inline-flex items-center gap-1 px-2.5 py-0.5 rounded-full bg-amber-500/90 text-slate-950 text-[11px] font-bold"
                      >
                        <HelpCircle className="w-3 h-3" />
                        {copy.uncertainBadge}
                      </span>
                    ) : (
                      <span className="inline-flex items-center gap-1 px-2.5 py-0.5 rounded-full bg-indigo-500/15 border border-indigo-500/30 text-indigo-300 text-[11px] font-semibold">
                        <Disc3 className="w-3 h-3" />
                        {copy.explicitAlbumBadge}
                      </span>
                    )}

                    {summary.disc_count > 1 && (
                      <span className="inline-flex items-center px-2 py-0.5 rounded-full bg-slate-950 border border-slate-700/70 text-[11px] font-mono text-slate-200">
                        {summary.disc_count} {copy.discsUnit}
                      </span>
                    )}
                  </div>

                  {/* Album Title */}
                  <h1 className="text-2xl font-bold text-white tracking-tight break-words">
                    {displayTitle}
                  </h1>

                  {/* Artist & Inferred Distinction */}
                  <div className="flex flex-wrap items-center gap-2">
                    <span
                      className={`text-sm font-medium ${
                        summary.effective_album_artist ? 'text-slate-200' : 'text-slate-500'
                      }`}
                    >
                      {artistDisplay}
                    </span>
                    {summary.is_album_artist_inferred &&
                      summary.effective_album_artist &&
                      !summary.effective_album_artist.includes('推定') && (
                        <span className="inline-flex items-center gap-1 px-2 py-0.5 rounded-md bg-slate-800 text-[11px] text-slate-300 border border-slate-700/70">
                          <Sparkles className="w-3 h-3 text-indigo-400" />
                          {copy.inferredTag}
                        </span>
                      )}
                  </div>

                  {/* Uncertain Hint Disclaimer */}
                  {summary.is_uncertain && summary.suggested_album_artist_hint && (
                    <div className="inline-flex items-center gap-1.5 px-2.5 py-1 rounded-lg bg-amber-500/10 border border-amber-500/25 text-xs text-amber-300">
                      <HelpCircle className="w-3.5 h-3.5 shrink-0" />
                      <span>
                        {copy.hintPrefix}: {summary.suggested_album_artist_hint} (
                        {copy.hintDisclaimer})
                      </span>
                    </div>
                  )}

                  {/* Stats Line */}
                  <div className="flex flex-wrap items-center gap-x-4 gap-y-1 text-xs text-slate-400 font-mono pt-1">
                    {(summary.release_date || summary.release_year !== null) && (
                      <span className="inline-flex items-center gap-1">
                        <Calendar className="w-3.5 h-3.5 text-slate-500" />
                        {summary.release_date || summary.release_year}
                      </span>
                    )}
                    <span>
                      {summary.track_count} {copy.tracksUnit}
                    </span>
                    <span className="inline-flex items-center gap-1">
                      <Clock className="w-3.5 h-3.5 text-slate-500" />
                      {formatAlbumDuration(summary.total_duration_ms)}
                    </span>
                  </div>
                </div>

                {/* Album Playback & Queue Buttons */}
                <div className="flex flex-wrap items-center gap-2.5 pt-2">
                  <button
                    type="button"
                    disabled={grouped.playableTracks.length === 0 || isResolvingPlayback}
                    onClick={() => startPlaybackWithAlbumQueue(null)}
                    className="inline-flex items-center gap-2 px-4 py-2.5 rounded-xl bg-indigo-600 hover:bg-indigo-500 disabled:bg-slate-800 disabled:text-slate-500 text-white text-xs font-semibold shadow-lg shadow-indigo-600/20 transition cursor-pointer disabled:cursor-not-allowed"
                  >
                    <Play className="w-3.5 h-3.5 fill-current" />
                    <span>{copy.playAlbum}</span>
                  </button>

                  <button
                    type="button"
                    disabled={grouped.playableTracks.length === 0 || isResolvingPlayback}
                    onClick={() => enqueueAlbumItems(grouped.playableTracks)}
                    className="inline-flex items-center gap-2 px-4 py-2.5 rounded-xl bg-slate-800 hover:bg-slate-700 disabled:bg-slate-900 disabled:text-slate-600 border border-slate-700/80 text-slate-100 text-xs font-medium transition cursor-pointer disabled:cursor-not-allowed"
                  >
                    <ListPlus className="w-4 h-4 text-indigo-400" />
                    <span>{copy.addAlbumToQueue}</span>
                  </button>
                </div>
              </div>
            </div>

            {/* Unplayable Album Notice / Action Feedback */}
            {grouped.playableTracks.length === 0 && detail.tracks.length > 0 && (
              <div className="flex items-center gap-2 px-4 py-2.5 rounded-xl bg-amber-500/10 border border-amber-500/30 text-xs text-amber-300">
                <AlertCircle className="w-4 h-4 shrink-0" />
                <span>{copy.unplayableAlbumHint}</span>
              </div>
            )}

            {actionNotice && (
              <div
                className={`flex items-center gap-2 px-4 py-2.5 rounded-xl border text-xs ${
                  actionNotice.type === 'success'
                    ? 'bg-emerald-500/10 border-emerald-500/30 text-emerald-300'
                    : 'bg-rose-500/10 border-rose-500/30 text-rose-300'
                }`}
              >
                {actionNotice.type === 'success' ? (
                  <CheckCircle2 className="w-4 h-4 shrink-0" />
                ) : (
                  <AlertCircle className="w-4 h-4 shrink-0" />
                )}
                <span>{actionNotice.text}</span>
              </div>
            )}

            {/* Tracklist Sections */}
            {detail.tracks.length === 0 ? (
              <div className="flex flex-col items-center justify-center h-48 bg-slate-900/50 border border-slate-800/70 rounded-2xl p-6 text-center space-y-2">
                <Music2 className="w-8 h-8 text-slate-600" />
                <p className="text-sm text-slate-400">{copy.emptyTracks}</p>
              </div>
            ) : (
              <div className="space-y-4">
                {grouped.sections.map((section) => (
                  <div
                    key={section.key}
                    className="bg-slate-900/75 border border-slate-800/80 rounded-2xl overflow-hidden"
                  >
                    {grouped.isMultiDisc && (
                      <div className="flex items-center justify-between px-4 py-2.5 bg-slate-950/70 border-b border-slate-800/80">
                        <div className="flex items-center gap-2 text-xs font-semibold text-slate-200">
                          <Disc3 className="w-3.5 h-3.5 text-indigo-400" />
                          <span>
                            {section.isUnknownDisc
                              ? copy.unknownDiscLabel
                              : copy.discLabel(section.discNumber!)}
                          </span>
                        </div>
                        <div className="flex items-center gap-3 text-[11px] font-mono text-slate-400">
                          <span>
                            {section.tracks.length} {copy.tracksUnit}
                          </span>
                          <span>{formatAlbumDuration(section.totalDurationMs)}</span>
                        </div>
                      </div>
                    )}

                    <div className="overflow-x-auto">
                      <table className="w-full text-left border-collapse">
                        <thead className="text-[11px] uppercase tracking-wider text-slate-500 border-b border-slate-800/60 bg-slate-950/30">
                          <tr>
                            <th className="py-2.5 pl-4 pr-2 w-12 text-center">{copy.colNumber}</th>
                            <th className="py-2.5 px-3">{copy.colTitle}</th>
                            <th className="py-2.5 px-3 hidden sm:table-cell">{copy.colArtist}</th>
                            <th className="py-2.5 px-3 hidden lg:table-cell">{copy.colFormat}</th>
                            <th className="py-2.5 px-3 text-right w-20">{copy.colDuration}</th>
                            <th className="py-2.5 pl-2 pr-4 text-right w-24">{copy.colActions}</th>
                          </tr>
                        </thead>
                        <tbody className="divide-y divide-slate-800/40 text-xs">
                          {section.tracks.map((item) => {
                            const playable = isTrackPlayable({
                              status: item.status as Track['status'],
                            });
                            const isCurrent = currentTrack?.id === item.id;
                            const spec = formatTrackAudioSpec(item);

                            return (
                              <tr
                                key={item.id}
                                onClick={() => {
                                  if (playable && !isResolvingPlayback) {
                                    startPlaybackWithAlbumQueue(item.id);
                                  }
                                }}
                                className={`group transition ${
                                  playable
                                    ? isCurrent
                                      ? 'bg-indigo-950/35 hover:bg-indigo-950/50 cursor-pointer'
                                      : 'hover:bg-slate-800/50 cursor-pointer'
                                    : 'opacity-55 bg-slate-950/30 cursor-not-allowed'
                                }`}
                              >
                                {/* Track Number / Play State */}
                                <td className="py-2.5 pl-4 pr-2 text-center font-mono">
                                  {isCurrent && isPlaying ? (
                                    <Volume2 className="w-3.5 h-3.5 text-indigo-400 mx-auto animate-pulse" />
                                  ) : playable ? (
                                    <>
                                      <span className="group-hover:hidden text-slate-400">
                                        {formatTrackNumberDisplay(item.track_number)}
                                      </span>
                                      <Play className="w-3.5 h-3.5 hidden group-hover:block text-indigo-400 fill-current mx-auto" />
                                    </>
                                  ) : (
                                    <span className="text-slate-600">
                                      {formatTrackNumberDisplay(item.track_number)}
                                    </span>
                                  )}
                                </td>

                                {/* Title + Status Badge */}
                                <td className="py-2.5 px-3 max-w-[280px]">
                                  <div className="flex items-center gap-2 min-w-0">
                                    <span
                                      className={`truncate font-medium ${
                                        isCurrent
                                          ? 'text-indigo-300 font-semibold'
                                          : playable
                                            ? 'text-slate-100'
                                            : 'text-slate-400 line-through'
                                      }`}
                                      title={item.title}
                                    >
                                      {item.title}
                                    </span>
                                    {!playable && (
                                      <span className="shrink-0 px-1.5 py-0.5 rounded bg-rose-500/15 border border-rose-500/30 text-[10px] text-rose-300 font-medium">
                                        {statusBadgeLabel(item.status)}
                                      </span>
                                    )}
                                  </div>
                                </td>

                                {/* Artist */}
                                <td className="py-2.5 px-3 hidden sm:table-cell max-w-[180px]">
                                  <span
                                    className="block truncate text-slate-400"
                                    title={item.artist || copy.unknownArtist}
                                  >
                                    {item.artist || copy.unknownArtist}
                                  </span>
                                </td>

                                {/* Format & Spec */}
                                <td className="py-2.5 px-3 hidden lg:table-cell font-mono text-[11px] text-slate-400">
                                  {spec || '-'}
                                </td>

                                {/* Duration */}
                                <td className="py-2.5 px-3 text-right font-mono text-slate-400">
                                  {formatAlbumDuration(item.duration_ms)}
                                </td>

                                {/* Actions */}
                                <td
                                  className="py-2.5 pl-2 pr-4 text-right"
                                  onClick={(e) => e.stopPropagation()}
                                >
                                  <div className="inline-flex items-center justify-end gap-1">
                                    <button
                                      type="button"
                                      disabled={!playable || isResolvingPlayback}
                                      onClick={() => startPlaybackWithAlbumQueue(item.id)}
                                      title={copy.playTrackAction}
                                      className="p-1.5 rounded-lg text-slate-400 hover:text-white hover:bg-slate-800 disabled:opacity-40 disabled:pointer-events-none transition cursor-pointer"
                                    >
                                      <Play className="w-3.5 h-3.5 fill-current" />
                                    </button>
                                    <button
                                      type="button"
                                      disabled={!playable || isResolvingPlayback}
                                      onClick={() => enqueueAlbumItems([item])}
                                      title={copy.addTrackToQueue}
                                      className="p-1.5 rounded-lg text-slate-400 hover:text-indigo-300 hover:bg-slate-800 disabled:opacity-40 disabled:pointer-events-none transition cursor-pointer"
                                    >
                                      <Plus className="w-3.5 h-3.5" />
                                    </button>
                                  </div>
                                </td>
                              </tr>
                            );
                          })}
                        </tbody>
                      </table>
                    </div>
                  </div>
                ))}
              </div>
            )}
          </>
        )}
      </div>
    </div>
  );
};
