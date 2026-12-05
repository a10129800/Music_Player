import { useCallback, useEffect, useMemo, useRef, useState } from 'react';
import { invoke } from '@tauri-apps/api/core';

type CoverBatchMap = Record<string, string | null>;

export const DEFAULT_COVER_CACHE_MAX_ENTRIES = 240;

/**
 * Insertion-order LRU cache backed by ES Map.
 * Tracks both hits (string data URL) and confirmed misses (`null`) so missing/deleted track IDs
 * are not re-queried on re-renders while memory stays bounded.
 */
export class BoundedCoverCache {
  private readonly maxEntries: number;
  private readonly store = new Map<string, string | null>();
  private currentVersion = 0;

  constructor(maxEntries = DEFAULT_COVER_CACHE_MAX_ENTRIES, initialVersion = 0) {
    this.maxEntries = Math.max(1, maxEntries);
    this.currentVersion = initialVersion;
  }

  get version(): number {
    return this.currentVersion;
  }

  syncVersion(version: number): boolean {
    if (version === this.currentVersion) {
      return false;
    }
    this.currentVersion = version;
    this.store.clear();
    return true;
  }

  clear(): void {
    this.store.clear();
  }

  has(trackId: string): boolean {
    return this.store.has(trackId);
  }

  get(trackId: string): string | null | undefined {
    if (!this.store.has(trackId)) return undefined;
    const val = this.store.get(trackId) ?? null;
    // Refresh recency
    this.store.delete(trackId);
    this.store.set(trackId, val);
    return val;
  }

  setMany(entries: Array<[string, string | null]>): void {
    for (const [id, value] of entries) {
      if (this.store.has(id)) {
        this.store.delete(id);
      }
      this.store.set(id, value);
      while (this.store.size > this.maxEntries) {
        const oldestKey = this.store.keys().next().value;
        if (oldestKey === undefined) break;
        this.store.delete(oldestKey);
      }
    }
  }

  snapshotFor(trackIds: string[]): Record<string, string | null> {
    const out: Record<string, string | null> = {};
    for (const id of trackIds) {
      const value = this.get(id);
      if (value !== undefined) {
        out[id] = value;
      }
    }
    return out;
  }

  get size(): number {
    return this.store.size;
  }
}

export async function fetchMissingCoversBatch(
  cache: BoundedCoverCache,
  uniqueRequestedIds: string[],
  requestSeqRef: { current: number },
  invokeBatch: (trackIds: string[]) => Promise<CoverBatchMap>,
  callbacks: {
    onMapUpdate: (nextMap: Record<string, string | null>) => void;
    onLoadingChange: (loading: boolean) => void;
    onError?: (err: unknown) => void;
  },
  options?: { libraryVersion?: number }
): Promise<void> {
  if (typeof options?.libraryVersion === 'number') {
    cache.syncVersion(options.libraryVersion);
  }
  const capturedVersion = cache.version;

  callbacks.onMapUpdate(cache.snapshotFor(uniqueRequestedIds));

  const missingIds = uniqueRequestedIds.filter((id) => !cache.has(id));
  if (missingIds.length === 0) {
    requestSeqRef.current += 1;
    callbacks.onLoadingChange(false);
    return;
  }

  const reqId = ++requestSeqRef.current;
  callbacks.onLoadingChange(true);

  try {
    const result = await invokeBatch(missingIds);
    // Ignore stale batch responses after page/search/libraryVersion changes
    if (reqId !== requestSeqRef.current || cache.version !== capturedVersion) return;

    const normalizedEntries: Array<[string, string | null]> = missingIds.map((id) => {
      const raw = Object.prototype.hasOwnProperty.call(result, id) ? result[id] : null;
      return [id, raw && raw.length > 0 ? raw : null];
    });

    cache.setMany(normalizedEntries);
    callbacks.onMapUpdate(cache.snapshotFor(uniqueRequestedIds));
  } catch (err) {
    if (reqId === requestSeqRef.current && cache.version === capturedVersion) {
      if (callbacks.onError) {
        callbacks.onError(err);
      } else {
        console.error('[IPC Error] get_track_covers_batch_cmd failed:', err);
      }
    }
  } finally {
    if (reqId === requestSeqRef.current && cache.version === capturedVersion) {
      callbacks.onLoadingChange(false);
    }
  }
}

export interface UseLazyTrackCoversOptions {
  libraryVersion?: number;
  maxCacheEntries?: number;
}

export function useLazyTrackCovers(
  trackIds: Array<string | null | undefined>,
  optionsOrMaxEntries: number | UseLazyTrackCoversOptions = DEFAULT_COVER_CACHE_MAX_ENTRIES
) {
  const maxCacheEntries =
    typeof optionsOrMaxEntries === 'number'
      ? optionsOrMaxEntries
      : (optionsOrMaxEntries.maxCacheEntries ?? DEFAULT_COVER_CACHE_MAX_ENTRIES);
  const libraryVersion =
    typeof optionsOrMaxEntries === 'number' ? 0 : (optionsOrMaxEntries.libraryVersion ?? 0);

  const cacheRef = useRef<BoundedCoverCache>(new BoundedCoverCache(maxCacheEntries, libraryVersion));
  const requestSeqRef = useRef(0);
  const [coverMap, setCoverMap] = useState<Record<string, string | null>>({});
  const [isLoadingCovers, setIsLoadingCovers] = useState(false);

  const uniqueRequestedIds = useMemo(() => {
    const seen = new Set<string>();
    const list: string[] = [];
    for (const id of trackIds) {
      if (typeof id === 'string' && id.length > 0 && !seen.has(id)) {
        seen.add(id);
        list.push(id);
      }
    }
    return list;
  }, [trackIds]);

  const idsSignature = JSON.stringify(uniqueRequestedIds);

  useEffect(() => {
    fetchMissingCoversBatch(
      cacheRef.current,
      uniqueRequestedIds,
      requestSeqRef,
      (missingIds) =>
        invoke<CoverBatchMap>('get_track_covers_batch_cmd', {
          trackIds: missingIds,
        }),
      {
        onMapUpdate: setCoverMap,
        onLoadingChange: setIsLoadingCovers,
      },
      { libraryVersion }
    );
  }, [idsSignature, libraryVersion]);

  const getCover = useCallback(
    (trackId: string | null | undefined): string | null => {
      if (!trackId) return null;
      return coverMap[trackId] ?? null;
    },
    [coverMap]
  );

  return { coverMap, isLoadingCovers, getCover };
}
