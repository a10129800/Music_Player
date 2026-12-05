import { useEffect, useRef, useState } from 'react';
import { invoke } from '@tauri-apps/api/core';
import type { Track } from '../types/index.ts';
import { BoundedCoverCache } from './useLazyTrackCovers.ts';

export const NOW_PLAYING_COVER_CACHE_MAX_ENTRIES = 96;

export interface NowPlayingCoverStore {
  cache: BoundedCoverCache;
  inFlight: Map<string, Promise<string | null>>;
  version: number;
  listeners: Set<(version: number) => void>;
}

export function createNowPlayingCoverStore(
  maxEntries = NOW_PLAYING_COVER_CACHE_MAX_ENTRIES,
  initialVersion = 0
): NowPlayingCoverStore {
  return {
    cache: new BoundedCoverCache(maxEntries, initialVersion),
    inFlight: new Map<string, Promise<string | null>>(),
    version: initialVersion,
    listeners: new Set<(version: number) => void>(),
  };
}

export function subscribeNowPlayingCoverVersion(
  store: NowPlayingCoverStore,
  listener: (version: number) => void
): () => void {
  store.listeners.add(listener);
  return () => {
    store.listeners.delete(listener);
  };
}

/**
 * Synchronizes the shared now-playing cover store with the active library version.
 * Clears stale cached covers and detaches older in-flight queries only when the version changes.
 */
export function syncNowPlayingCoverStoreVersion(
  store: NowPlayingCoverStore,
  nextVersion: number
): boolean {
  if (store.version === nextVersion) {
    return false;
  }
  store.version = nextVersion;
  store.cache.syncVersion(nextVersion);
  store.inFlight.clear();
  for (const listener of store.listeners) {
    listener(nextVersion);
  }
  return true;
}

// Module-level shared store so MiniPlayer and FullPlayer share resolved covers & in-flight requests
export const sharedNowPlayingCoverStore = createNowPlayingCoverStore();

function normalizeCoverValue(raw: string | null | undefined): string | null {
  return typeof raw === 'string' && raw.length > 0 ? raw : null;
}

/**
 * Resolves artwork for a track without storing large Base64 payloads into the playback queue:
 * 1. If `track.cover_path` is already present, returns it immediately without IPC.
 * 2. Checks the bounded LRU cache (preserving confirmed `null` misses).
 * 3. Deduplicates concurrent queries (e.g. MiniPlayer + FullPlayer) via `store.inFlight`.
 * 4. Degrades safely to `null` on IPC errors without breaking playback.
 */
export async function resolveNowPlayingCover(
  store: NowPlayingCoverStore,
  track: (Pick<Track, 'id'> & Partial<Pick<Track, 'cover_path'>>) | null | undefined,
  fetchCoverById: (trackId: string) => Promise<string | null>,
  options?: { libraryVersion?: number }
): Promise<string | null> {
  if (typeof options?.libraryVersion === 'number') {
    syncNowPlayingCoverStoreVersion(store, options.libraryVersion);
  }

  if (!track || !track.id) {
    return null;
  }

  const capturedVersion = store.version;
  if (store.cache.has(track.id)) {
    return store.cache.get(track.id) ?? null;
  }

  const existingPromise = store.inFlight.get(track.id);
  if (existingPromise) {
    return existingPromise;
  }

  const trackId = track.id;
  let fetchPromise!: Promise<string | null>;
  fetchPromise = (async (): Promise<string | null> => {
    try {
      const raw = await fetchCoverById(trackId);
      const normalized = normalizeCoverValue(raw);
      // Do not allow an older library version's delayed response to overwrite newer cache
      if (store.version !== capturedVersion || store.cache.version !== capturedVersion) {
        return null;
      }
      store.cache.setMany([[trackId, normalized]]);
      return normalized;
    } catch (err) {
      console.warn('[IPC Warning] get_track_cover_cmd failed, falling back to placeholder:', err);
      return null;
    } finally {
      if (store.inFlight.get(trackId) === fetchPromise) {
        store.inFlight.delete(trackId);
      }
    }
  })();

  store.inFlight.set(trackId, fetchPromise);
  return fetchPromise;
}

/**
 * Testable async controller for hook effects: guards against rapid track changes
 * (via `requestSeqRef`), library version invalidation, and component unmount (`isUnmounted`).
 */
export async function loadNowPlayingCoverForTrack(
  store: NowPlayingCoverStore,
  track: (Pick<Track, 'id'> & Partial<Pick<Track, 'cover_path'>>) | null | undefined,
  requestSeqRef: { current: number },
  isCancelled: () => boolean,
  fetchCoverById: (trackId: string) => Promise<string | null>,
  onCommit: (payload: { trackId: string | null; url: string | null }) => void
): Promise<void> {
  if (!track || !track.id) {
    requestSeqRef.current += 1;
    if (!isCancelled()) {
      onCommit({ trackId: null, url: null });
    }
    return;
  }

  if (store.cache.has(track.id)) {
    requestSeqRef.current += 1;
    if (!isCancelled()) {
      onCommit({ trackId: track.id, url: store.cache.get(track.id) ?? null });
    }
    return;
  }

  const capturedVersion = store.version;
  const reqId = ++requestSeqRef.current;
  const targetTrackId = track.id;
  const resolvedUrl = await resolveNowPlayingCover(store, track, fetchCoverById);

  if (isCancelled() || reqId !== requestSeqRef.current || store.version !== capturedVersion) {
    return;
  }

  onCommit({ trackId: targetTrackId, url: resolvedUrl });
}

export function useNowPlayingCover(
  track: (Pick<Track, 'id'> & Partial<Pick<Track, 'cover_path'>>) | null | undefined,
  store: NowPlayingCoverStore = sharedNowPlayingCoverStore
): string | null {
  const [storeVersion, setStoreVersion] = useState<number>(store.version);
  const [resolved, setResolved] = useState<{
    trackId: string | null;
    url: string | null;
    storeVersion: number;
  }>({
    trackId: track?.id ?? null,
    url: null,
    storeVersion: store.version,
  });
  const requestSeqRef = useRef(0);

  const trackId = track?.id ?? null;

  useEffect(() => {
    setStoreVersion(store.version);
    return subscribeNowPlayingCoverVersion(store, setStoreVersion);
  }, [store]);

  useEffect(() => {
    let cancelled = false;
    const effectVersion = store.version;
    loadNowPlayingCoverForTrack(
      store,
      track,
      requestSeqRef,
      () => cancelled,
      (id) => invoke<string | null>('get_track_cover_cmd', { trackId: id }),
      (payload) => setResolved({ ...payload, storeVersion: effectVersion })
    );

    return () => {
      cancelled = true;
    };
  }, [trackId, store, storeVersion]);

  if (!trackId) return null;
  if (store.cache.has(trackId)) {
    return store.cache.get(trackId) ?? null;
  }
  if (resolved.trackId === trackId && resolved.storeVersion === store.version) {
    return resolved.url;
  }
  return null;
}
