import type { AlbumDetail, AlbumTrackItem, Track } from '../types/index.ts';
import { isTrackPlayable, stripTrackCoverForQueue } from './playbackQueue.ts';

export interface AlbumDiscSection {
  key: string;
  discNumber: number | null;
  isUnknownDisc: boolean;
  tracks: AlbumTrackItem[];
  totalDurationMs: number;
}

export interface GroupedAlbumTracksResult {
  isMultiDisc: boolean;
  sections: AlbumDiscSection[];
  orderedTracks: AlbumTrackItem[];
  playableTracks: AlbumTrackItem[];
  unplayableCount: number;
}

export type AlbumPlaybackFailureReason =
  | 'target_not_found'
  | 'no_playable_tracks'
  | 'tracks_not_found';

export interface AlbumPlaybackResolution {
  targetTrack: Track | null;
  queueTracks: Track[];
  usedLightweightQueue: boolean;
  failureReason: AlbumPlaybackFailureReason | null;
}

/**
 * Formats millisecond durations consistently as `m:ss` or `h:mm:ss`.
 */
export function formatAlbumDuration(ms: number): string {
  const safeMs = Number.isFinite(ms) && ms > 0 ? ms : 0;
  const totalSecs = Math.floor(safeMs / 1000);
  const hours = Math.floor(totalSecs / 3600);
  const mins = Math.floor((totalSecs % 3600) / 60);
  const secs = totalSecs % 60;
  if (hours > 0) {
    return `${hours}:${mins.toString().padStart(2, '0')}:${secs.toString().padStart(2, '0')}`;
  }
  return `${mins}:${secs.toString().padStart(2, '0')}`;
}

/**
 * Displays a positive track number, or `-` when unknown/missing.
 */
export function formatTrackNumberDisplay(trackNumber: number | null | undefined): string {
  if (typeof trackNumber === 'number' && Number.isInteger(trackNumber) && trackNumber > 0) {
    return String(trackNumber);
  }
  return '-';
}

/**
 * Formats concise technical audio metadata for an album track row.
 */
export function formatTrackAudioSpec(
  item: Pick<AlbumTrackItem, 'format' | 'sample_rate' | 'bit_depth' | 'bitrate'>
): string {
  const parts: string[] = [];
  const fmt = item.format?.trim();
  if (fmt) {
    parts.push(fmt.toUpperCase());
  }

  const techParts: string[] = [];
  if (typeof item.bit_depth === 'number' && item.bit_depth > 0) {
    techParts.push(`${item.bit_depth}bit`);
  }
  if (typeof item.sample_rate === 'number' && item.sample_rate > 0) {
    const khz = item.sample_rate / 1000;
    techParts.push(`${Number.isInteger(khz) ? khz : khz.toFixed(1)}kHz`);
  }
  if (techParts.length === 0 && typeof item.bitrate === 'number' && item.bitrate > 0) {
    const kbps = item.bitrate > 10000 ? Math.round(item.bitrate / 1000) : item.bitrate;
    techParts.push(`${kbps}kbps`);
  }

  if (techParts.length > 0) {
    parts.push(techParts.join(' / '));
  }

  return parts.join(' · ');
}

function normalizePositiveInt(value: number | null | undefined): number | null {
  if (typeof value === 'number' && Number.isInteger(value) && value > 0) {
    return value;
  }
  return null;
}

function compareTrackWithinSection(a: AlbumTrackItem, b: AlbumTrackItem): number {
  const aTrack = normalizePositiveInt(a.track_number);
  const bTrack = normalizePositiveInt(b.track_number);

  const aMissing = aTrack === null ? 1 : 0;
  const bMissing = bTrack === null ? 1 : 0;
  if (aMissing !== bMissing) {
    return aMissing - bMissing;
  }

  if (aTrack !== null && bTrack !== null && aTrack !== bTrack) {
    return aTrack - bTrack;
  }

  const aPathLower = (a.file_path ?? '').toLowerCase();
  const bPathLower = (b.file_path ?? '').toLowerCase();
  if (aPathLower !== bPathLower) {
    return aPathLower < bPathLower ? -1 : 1;
  }

  const aTitleLower = (a.title ?? '').toLowerCase();
  const bTitleLower = (b.title ?? '').toLowerCase();
  if (aTitleLower !== bTitleLower) {
    return aTitleLower < bTitleLower ? -1 : 1;
  }

  if (a.id === b.id) return 0;
  return a.id < b.id ? -1 : 1;
}

/**
 * Deduplicates by track ID, groups tracks cleanly for single-disc vs multi-disc display,
 * and preserves a deterministic order even when `disc_number` or `track_number` is null.
 */
export function sortAndGroupAlbumTracks(
  tracks: readonly AlbumTrackItem[],
  discCountHint = 1
): GroupedAlbumTracksResult {
  const seenIds = new Set<string>();
  const uniqueTracks: AlbumTrackItem[] = [];
  for (const item of tracks) {
    if (!item || typeof item.id !== 'string' || seenIds.has(item.id)) continue;
    seenIds.add(item.id);
    uniqueTracks.push(item);
  }

  if (uniqueTracks.length === 0) {
    return {
      isMultiDisc: false,
      sections: [],
      orderedTracks: [],
      playableTracks: [],
      unplayableCount: 0,
    };
  }

  const knownDiscs = new Set<number>();
  let hasUnknownDisc = false;
  for (const item of uniqueTracks) {
    const disc = normalizePositiveInt(item.disc_number);
    if (disc !== null) {
      knownDiscs.add(disc);
    } else {
      hasUnknownDisc = true;
    }
  }

  const isMultiDisc =
    knownDiscs.size > 1 ||
    discCountHint > 1 ||
    (knownDiscs.size === 1 && hasUnknownDisc && !knownDiscs.has(1));

  let sections: AlbumDiscSection[];

  if (!isMultiDisc) {
    const sortedSingle = [...uniqueTracks].sort(compareTrackWithinSection);
    sections = [
      {
        key: 'single-disc',
        discNumber: knownDiscs.size === 1 ? Array.from(knownDiscs)[0] : null,
        isUnknownDisc: false,
        tracks: sortedSingle,
        totalDurationMs: sortedSingle.reduce((sum, t) => sum + Math.max(0, t.duration_ms), 0),
      },
    ];
  } else {
    const buckets = new Map<number, AlbumTrackItem[]>();
    const unknownTracks: AlbumTrackItem[] = [];

    for (const item of uniqueTracks) {
      const disc = normalizePositiveInt(item.disc_number);
      if (disc !== null) {
        const list = buckets.get(disc);
        if (list) {
          list.push(item);
        } else {
          buckets.set(disc, [item]);
        }
      } else {
        unknownTracks.push(item);
      }
    }

    const sortedDiscNumbers = Array.from(buckets.keys()).sort((a, b) => a - b);
    sections = sortedDiscNumbers.map((discNum) => {
      const discTracks = [...(buckets.get(discNum) ?? [])].sort(compareTrackWithinSection);
      return {
        key: `disc-${discNum}`,
        discNumber: discNum,
        isUnknownDisc: false,
        tracks: discTracks,
        totalDurationMs: discTracks.reduce((sum, t) => sum + Math.max(0, t.duration_ms), 0),
      };
    });

    if (unknownTracks.length > 0) {
      const sortedUnknown = [...unknownTracks].sort(compareTrackWithinSection);
      sections.push({
        key: 'disc-unknown',
        discNumber: null,
        isUnknownDisc: true,
        tracks: sortedUnknown,
        totalDurationMs: sortedUnknown.reduce((sum, t) => sum + Math.max(0, t.duration_ms), 0),
      });
    }
  }

  const orderedTracks = sections.flatMap((section) => section.tracks);
  const playableTracks = orderedTracks.filter((item) =>
    isTrackPlayable({ status: item.status as Track['status'] })
  );

  return {
    isMultiDisc,
    sections,
    orderedTracks,
    playableTracks,
    unplayableCount: orderedTracks.length - playableTracks.length,
  };
}

/**
 * Fetches album detail with stale-request protection so rapid album switching or retries
 * cannot let an older IPC response overwrite newer view state.
 */
export async function runAlbumDetailQuery(
  albumId: string,
  requestSeqRef: { current: number },
  invokeDetail: (albumId: string) => Promise<AlbumDetail | null>,
  callbacks: {
    onLoadingChange: (loading: boolean) => void;
    onError: (msg: string | null) => void;
    onSuccess: (detail: AlbumDetail | null) => void;
  }
): Promise<void> {
  const reqId = ++requestSeqRef.current;
  callbacks.onLoadingChange(true);
  callbacks.onError(null);

  try {
    const detail = await invokeDetail(albumId);
    if (reqId !== requestSeqRef.current) return;
    callbacks.onSuccess(detail);
  } catch (err) {
    if (reqId !== requestSeqRef.current) return;
    callbacks.onError(String(err));
  } finally {
    if (reqId === requestSeqRef.current) {
      callbacks.onLoadingChange(false);
    }
  }
}

/**
 * Resolves lightweight `Track` objects via `get_tracks_by_ids_cmd(..., includeCovers = false)`
 * for playback or queuing. Now-playing artwork is lazy-loaded uniformly by `useNowPlayingCover`.
 */
export async function fetchAlbumTracksForPlayback(
  playableItems: readonly AlbumTrackItem[],
  targetTrackId: string | null,
  invokeGetTracksByIds: (trackIds: string[], includeCovers: boolean) => Promise<Track[]>
): Promise<AlbumPlaybackResolution> {
  const seen = new Set<string>();
  const orderedIds: string[] = [];
  for (const item of playableItems) {
    if (
      item &&
      typeof item.id === 'string' &&
      isTrackPlayable({ status: item.status as Track['status'] }) &&
      !seen.has(item.id)
    ) {
      seen.add(item.id);
      orderedIds.push(item.id);
    }
  }

  if (targetTrackId !== null && !seen.has(targetTrackId)) {
    return {
      targetTrack: null,
      queueTracks: [],
      usedLightweightQueue: false,
      failureReason: orderedIds.length === 0 ? 'no_playable_tracks' : 'target_not_found',
    };
  }

  if (orderedIds.length === 0) {
    return {
      targetTrack: null,
      queueTracks: [],
      usedLightweightQueue: false,
      failureReason: 'no_playable_tracks',
    };
  }

  const tracks = await invokeGetTracksByIds(orderedIds, false);
  if (tracks.length === 0) {
    return {
      targetTrack: null,
      queueTracks: [],
      usedLightweightQueue: true,
      failureReason: targetTrackId !== null ? 'target_not_found' : 'tracks_not_found',
    };
  }

  const queueTracks = tracks.map(stripTrackCoverForQueue);
  const targetTrack =
    targetTrackId !== null
      ? (queueTracks.find((t) => t.id === targetTrackId) ?? null)
      : (queueTracks[0] ?? null);
  if (!targetTrack) {
    return {
      targetTrack: null,
      queueTracks: [],
      usedLightweightQueue: true,
      failureReason: 'target_not_found',
    };
  }

  return {
    targetTrack,
    queueTracks,
    usedLightweightQueue: true,
    failureReason: null,
  };
}

/**
 * Resolves a clear user-facing error message when album playback cannot start.
 */
export function resolveAlbumPlayErrorMessage(
  failureReason: AlbumPlaybackFailureReason | null | undefined,
  messages: {
    trackNotFoundError: string;
    albumTracksNotFoundError: string;
    playNoPlayableTracks: string;
    unplayableAlbumHint: string;
  },
  hasAnyTracksInAlbum = true
): string {
  switch (failureReason) {
    case 'target_not_found':
      return messages.trackNotFoundError;
    case 'tracks_not_found':
      return messages.albumTracksNotFoundError;
    case 'no_playable_tracks':
    default:
      return hasAnyTracksInAlbum ? messages.unplayableAlbumHint : messages.playNoPlayableTracks;
  }
}

/**
 * Executes an async playback or queue resolution task with monotonic request-ID guarding
 * so rapid clicks on different tracks or repeated Play clicks cannot commit stale results.
 */
export async function runLatestAlbumPlayAction<T>(
  actionSeqRef: { current: number },
  task: () => Promise<T>,
  onLatestSuccess: (result: T) => void,
  onLatestError?: (err: unknown) => void
): Promise<boolean> {
  const reqId = ++actionSeqRef.current;
  try {
    const result = await task();
    if (reqId !== actionSeqRef.current) {
      return false;
    }
    onLatestSuccess(result);
    return true;
  } catch (err) {
    if (reqId === actionSeqRef.current) {
      onLatestError?.(err);
    }
    return false;
  }
}

export interface AlbumDetailEscapeParams {
  key: string;
  defaultPrevented: boolean;
  isExpanded: boolean;
  isGlobalOverlayOpen: boolean;
  targetTagName: string | null | undefined;
  isContentEditable: boolean;
}

const EDITABLE_ESCAPE_TAG_NAMES = new Set(['INPUT', 'TEXTAREA', 'SELECT']);

/**
 * Determines whether a keydown event on AlbumDetailView should trigger `onBack()`.
 * Blocks navigation when overlays/modals are open, events are prevented, or editable targets hold focus.
 */
export function shouldHandleAlbumDetailEscape(params: AlbumDetailEscapeParams): boolean {
  if (params.key !== 'Escape' || params.defaultPrevented) {
    return false;
  }
  if (params.isExpanded || params.isGlobalOverlayOpen) {
    return false;
  }
  const normalizedTag = params.targetTagName ? params.targetTagName.toUpperCase() : '';
  if (EDITABLE_ESCAPE_TAG_NAMES.has(normalizedTag) || params.isContentEditable) {
    return false;
  }
  return true;
}
