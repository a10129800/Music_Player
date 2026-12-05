import type { AlbumSummary, NavView, PagedResult } from '../types/index.ts';

export const DEFAULT_ALBUMS_PAGE_SIZE = 50;

export function computeLastValidAlbumPageOffset(
  total: number,
  pageSize = DEFAULT_ALBUMS_PAGE_SIZE
): number {
  if (total <= 0) return 0;
  const safeSize = Math.max(1, pageSize);
  return Math.floor((total - 1) / safeSize) * safeSize;
}

/**
 * Checks whether a paged response landed past the last valid page after data shrinkage.
 * Returns the clamped offset to re-query, or `null` if no adjustment is needed.
 */
export function computeClampedAlbumOffsetIfEmpty<T>(
  res: Pick<PagedResult<T>, 'items' | 'total' | 'offset'>,
  currentOffset: number,
  pageSize = DEFAULT_ALBUMS_PAGE_SIZE
): number | null {
  if (res.items.length === 0 && res.total > 0 && res.offset >= res.total) {
    const correctedOffset = computeLastValidAlbumPageOffset(res.total, pageSize);
    if (correctedOffset !== currentOffset) {
      return correctedOffset;
    }
  }
  return null;
}

/**
 * Pure controller encapsulating album paged fetching, stale-request guarding,
 * and automatic B.2 out-of-bounds offset clamping. Used by both AlbumsView and behavior tests.
 */
export interface AlbumPagedQueryParams {
  keyword: string;
  sortBy: string;
  sortAsc: boolean;
  offset: number;
  limit: number;
}

export async function runAlbumPagedQuery(
  params: AlbumPagedQueryParams,
  requestSeqRef: { current: number },
  invokePaged: (args: {
    keyword: string | null;
    sortBy: string;
    sortAsc: boolean;
    offset: number;
    limit: number;
  }) => Promise<PagedResult<AlbumSummary>>,
  callbacks: {
    onLoadingChange: (loading: boolean) => void;
    onError: (msg: string | null) => void;
    onSuccess: (res: PagedResult<AlbumSummary>) => void;
    onOffsetAdjusted: (correctedOffset: number) => void;
  }
): Promise<void> {
  const reqId = ++requestSeqRef.current;
  callbacks.onLoadingChange(true);
  callbacks.onError(null);

  try {
    const res = await invokePaged({
      keyword: params.keyword || null,
      sortBy: params.sortBy,
      sortAsc: params.sortAsc,
      offset: params.offset,
      limit: params.limit,
    });

    if (reqId !== requestSeqRef.current) return;

    const correctedOffset = computeClampedAlbumOffsetIfEmpty(res, params.offset, params.limit);
    if (correctedOffset !== null) {
      callbacks.onOffsetAdjusted(correctedOffset);
      return;
    }

    callbacks.onSuccess(res);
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
 * Determines whether App-level Header global search / view switching should trigger
 * a full-library `get_tracks` load.
 * Never triggers while on `'albums'`, and automatically catches up when leaving `'albums'`
 * if the Header search query changed while on `'albums'`.
 */
export function shouldTriggerGlobalTrackLoad(
  currentView: NavView,
  searchQuery: string,
  lastSyncedGlobalQuery: string | null
): boolean {
  if (currentView === 'albums') {
    return false;
  }
  return lastSyncedGlobalQuery !== searchQuery;
}

/**
 * Computes the next `lastSyncedGlobalQuery` only when the latest `get_tracks` request succeeds.
 * Stale requests or failed requests must never mark a query as synced.
 */
export function resolveSyncedGlobalQueryOnSuccess(
  reqId: number,
  latestReqId: number,
  query: string,
  previousSyncedQuery: string | null
): string | null {
  if (reqId !== latestReqId) {
    return previousSyncedQuery;
  }
  return query;
}
