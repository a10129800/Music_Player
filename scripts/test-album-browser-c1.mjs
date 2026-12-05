import assert from 'node:assert/strict';
import {
  BoundedCoverCache,
  DEFAULT_COVER_CACHE_MAX_ENTRIES,
  fetchMissingCoversBatch,
} from '../src/hooks/useLazyTrackCovers.ts';
import {
  computeLastValidAlbumPageOffset,
  resolveSyncedGlobalQueryOnSuccess,
  runAlbumPagedQuery,
  shouldTriggerGlobalTrackLoad,
} from '../src/utils/albumBrowserState.ts';

console.log('=== Music Studio Manager: Phase 2.3.2-C1 Behavior Test Suite ===\n');

async function testB1_LruEvictionAndCapacity() {
  console.log('Test B.1.1: BoundedCoverCache LRU refresh on snapshotFor...');
  const cache = new BoundedCoverCache(3);
  cache.setMany([
    ['A', 'cover-A'],
    ['B', 'cover-B'],
    ['C', 'cover-C'],
  ]);

  // Reading A via snapshotFor MUST refresh A's recency (making B the oldest/LRU)
  const snap = cache.snapshotFor(['A']);
  assert.equal(snap.A, 'cover-A');

  // Inserting D triggers eviction of LRU entry -> B must be evicted, A kept
  cache.setMany([['D', 'cover-D']]);
  assert.equal(cache.size, 3);
  assert.equal(cache.has('A'), true, 'A was accessed most recently via snapshotFor and must stay');
  assert.equal(cache.has('B'), false, 'B was least recently used and must be evicted');
  assert.equal(cache.has('C'), true);
  assert.equal(cache.has('D'), true);

  console.log('Test B.1.2: BoundedCoverCache default cap (240 entries)...');
  assert.equal(DEFAULT_COVER_CACHE_MAX_ENTRIES, 240);
  const fullCache = new BoundedCoverCache();
  const entries = [];
  for (let i = 0; i < 300; i++) {
    entries.push([`id_${i}`, `data:image/png;base64,${i}`]);
  }
  fullCache.setMany(entries);
  assert.equal(fullCache.size, 240);
  assert.equal(fullCache.has('id_0'), false);
  assert.equal(fullCache.has('id_59'), false);
  assert.equal(fullCache.has('id_60'), true);
  assert.equal(fullCache.has('id_299'), true);

  // Refresh id_60 via snapshotFor and insert id_300 -> id_61 should be evicted instead of id_60
  fullCache.snapshotFor(['id_60']);
  fullCache.setMany([['id_300', 'data:image/png;base64,300']]);
  assert.equal(fullCache.size, 240);
  assert.equal(fullCache.has('id_60'), true);
  assert.equal(fullCache.has('id_61'), false);

  console.log('Test B.1.3: Missing backend keys / null / empty string cached as null without repeat IPC...');
  const reqCache = new BoundedCoverCache();
  const seqRef = { current: 0 };
  let batchCalls = 0;
  let lastMap = {};

  const invokeMock = async (ids) => {
    batchCalls++;
    assert.deepEqual(ids, ['t_ok', 't_empty', 't_missing']);
    // Omit t_missing to simulate deleted/unknown track ID from SQL WHERE IN
    return { t_ok: 'data:img_ok', t_empty: '' };
  };

  await fetchMissingCoversBatch(reqCache, ['t_ok', 't_empty', 't_missing'], seqRef, invokeMock, {
    onMapUpdate: (m) => {
      lastMap = m;
    },
    onLoadingChange: () => {},
  });
  assert.equal(batchCalls, 1);
  assert.deepEqual(lastMap, { t_ok: 'data:img_ok', t_empty: null, t_missing: null });

  // Second call for same IDs (e.g. React re-render) MUST make 0 additional IPC calls
  await fetchMissingCoversBatch(reqCache, ['t_ok', 't_empty', 't_missing'], seqRef, invokeMock, {
    onMapUpdate: (m) => {
      lastMap = m;
    },
    onLoadingChange: () => {},
  });
  assert.equal(batchCalls, 1, 'Cached hits and null misses must not trigger duplicate IPC');

  console.log('Test B.1.4: Stale cover batch response discarded on rapid page change...');
  let resolveSlow;
  const slowPromise = new Promise((r) => {
    resolveSlow = r;
  });
  const staleCache = new BoundedCoverCache();
  const staleSeq = { current: 0 };
  let currentCovers = {};

  const p1 = fetchMissingCoversBatch(staleCache, ['p1_id'], staleSeq, () => slowPromise, {
    onMapUpdate: (m) => {
      currentCovers = m;
    },
    onLoadingChange: () => {},
  });
  const p2 = fetchMissingCoversBatch(
    staleCache,
    ['p2_id'],
    staleSeq,
    async () => ({ p2_id: 'cover-p2' }),
    {
      onMapUpdate: (m) => {
        currentCovers = m;
      },
      onLoadingChange: () => {},
    }
  );
  await p2;
  resolveSlow({ p1_id: 'cover-p1' });
  await p1;
  assert.deepEqual(currentCovers, { p2_id: 'cover-p2' }, 'Stale page 1 batch must not overwrite page 2');
}

async function testB2_OutOfBoundsOffsetClampingAndRace() {
  console.log('Test B.2.1: computeLastValidAlbumPageOffset calculations...');
  assert.equal(computeLastValidAlbumPageOffset(0, 50), 0);
  assert.equal(computeLastValidAlbumPageOffset(40, 50), 0);
  assert.equal(computeLastValidAlbumPageOffset(50, 50), 0);
  assert.equal(computeLastValidAlbumPageOffset(51, 50), 50);
  assert.equal(computeLastValidAlbumPageOffset(80, 50), 50);
  assert.equal(computeLastValidAlbumPageOffset(120, 50), 100);

  console.log('Test B.2.2: Auto-clamp offset back to last valid page when total shrinks...');
  const seqRef = { current: 0 };
  let currentOffset = 100; // Page 3
  let renderedResult = null;
  let adjustedCount = 0;

  // Backend returns empty items with offset=40, total=40 after deletion
  await runAlbumPagedQuery(
    { keyword: '', sortBy: 'title', sortAsc: true, offset: currentOffset, limit: 50 },
    seqRef,
    async () => ({
      items: [],
      total: 40,
      offset: 40,
      limit: 50,
      has_more: false,
    }),
    {
      onLoadingChange: () => {},
      onError: () => {},
      onSuccess: (r) => {
        renderedResult = r;
      },
      onOffsetAdjusted: (next) => {
        adjustedCount++;
        currentOffset = next;
      },
    }
  );
  assert.equal(adjustedCount, 1);
  assert.equal(currentOffset, 0, 'Single valid page remaining must clamp to offset 0');
  assert.equal(renderedResult, null, 'Empty stale page should not flash before re-fetch');

  // Re-query at corrected offset=0 succeeds
  await runAlbumPagedQuery(
    { keyword: '', sortBy: 'title', sortAsc: true, offset: currentOffset, limit: 50 },
    seqRef,
    async ({ offset }) => ({
      items: [{ album_id: 'a1', title: 'Album 1' }],
      total: 40,
      offset,
      limit: 50,
      has_more: false,
    }),
    {
      onLoadingChange: () => {},
      onError: () => {},
      onSuccess: (r) => {
        renderedResult = r;
      },
      onOffsetAdjusted: () => {
        adjustedCount++;
      },
    }
  );
  assert.equal(adjustedCount, 1, 'Valid offset must not loop');
  assert.equal(renderedResult.items.length, 1);

  console.log('Test B.2.3: Multi-page shrink (150 -> 80 total) clamps to offset 50 (Page 2)...');
  let multiOffset = 150;
  await runAlbumPagedQuery(
    { keyword: '', sortBy: 'title', sortAsc: true, offset: multiOffset, limit: 50 },
    seqRef,
    async () => ({ items: [], total: 80, offset: 80, limit: 50, has_more: false }),
    {
      onLoadingChange: () => {},
      onError: () => {},
      onSuccess: () => {
        assert.fail('Should adjust offset first');
      },
      onOffsetAdjusted: (next) => {
        multiOffset = next;
      },
    }
  );
  assert.equal(multiOffset, 50);

  console.log('Test B.2.4: total=0 renders normal Empty state without triggering adjustment...');
  let emptyHandled = false;
  await runAlbumPagedQuery(
    { keyword: 'missing', sortBy: 'title', sortAsc: true, offset: 0, limit: 50 },
    seqRef,
    async () => ({ items: [], total: 0, offset: 0, limit: 50, has_more: false }),
    {
      onLoadingChange: () => {},
      onError: () => {},
      onSuccess: (r) => {
        emptyHandled = r.total === 0;
      },
      onOffsetAdjusted: () => {
        assert.fail('total=0 must not adjust offset');
      },
    }
  );
  assert.equal(emptyHandled, true);

  console.log('Test B.2.5: Stale album page query ignored and cannot adjust offset...');
  let resolveSlowQuery;
  const slowQuery = new Promise((r) => {
    resolveSlowQuery = r;
  });
  let slowAdjusted = false;
  let latestItems = null;
  const q1 = runAlbumPagedQuery(
    { keyword: 'old', sortBy: 'title', sortAsc: true, offset: 100, limit: 50 },
    seqRef,
    () => slowQuery,
    {
      onLoadingChange: () => {},
      onError: () => {},
      onSuccess: (r) => {
        latestItems = r.items;
      },
      onOffsetAdjusted: () => {
        slowAdjusted = true;
      },
    }
  );
  const q2 = runAlbumPagedQuery(
    { keyword: 'new', sortBy: 'title', sortAsc: true, offset: 0, limit: 50 },
    seqRef,
    async () => ({
      items: [{ album_id: 'new_1', title: 'New Album' }],
      total: 1,
      offset: 0,
      limit: 50,
      has_more: false,
    }),
    {
      onLoadingChange: () => {},
      onError: () => {},
      onSuccess: (r) => {
        latestItems = r.items;
      },
      onOffsetAdjusted: () => {},
    }
  );
  await q2;
  resolveSlowQuery({ items: [], total: 10, offset: 10, limit: 50, has_more: false });
  await q1;
  assert.equal(slowAdjusted, false, 'Stale query must not call onOffsetAdjusted');
  assert.equal(latestItems[0].album_id, 'new_1');
}

async function testB3_HeaderGlobalSearchIsolation() {
  console.log('Test B.3.1: Header global search isolation across All Music <-> Albums...');
  let currentView = 'all';
  let headerSearchQuery = '';
  let lastSyncedGlobalQuery = null;
  let searchRequestId = 0;
  const getTracksCalls = [];
  const getAlbumsPagedCalls = [];

  const simulateLoadData = async (query, shouldFail = false) => {
    const reqId = ++searchRequestId;
    getTracksCalls.push(query);
    if (shouldFail) {
      // Failed request must NOT mark lastSyncedGlobalQuery as synced
      return false;
    }
    lastSyncedGlobalQuery = resolveSyncedGlobalQueryOnSuccess(
      reqId,
      searchRequestId,
      query,
      lastSyncedGlobalQuery
    );
    return true;
  };

  const simulateAppEffect = async (shouldFail = false) => {
    if (shouldTriggerGlobalTrackLoad(currentView, headerSearchQuery, lastSyncedGlobalQuery)) {
      await simulateLoadData(headerSearchQuery, shouldFail);
    }
  };

  // Initial mount on 'all' -> empty search string syncs cleanly
  await simulateAppEffect(false);
  assert.deepEqual(getTracksCalls, ['']);
  assert.equal(lastSyncedGlobalQuery, '');

  // 1. Header search on All Music succeeds -> synced updated
  headerSearchQuery = 'piano';
  await simulateAppEffect(false);
  assert.deepEqual(getTracksCalls, ['', 'piano']);
  assert.equal(lastSyncedGlobalQuery, 'piano');

  // 2. Switch to Albums & type in Header -> MUST NOT call get_tracks
  currentView = 'albums';
  await simulateAppEffect(false);
  headerSearchQuery = 'jazz';
  await simulateAppEffect(false);
  assert.equal(getTracksCalls.length, 2, 'Header search while on albums must NOT call get_tracks');
  assert.equal(lastSyncedGlobalQuery, 'piano');

  // 3. In-page Albums search -> calls ONLY get_albums_paged_cmd, never modifies headerSearchQuery or get_tracks
  const seqRef = { current: 0 };
  await runAlbumPagedQuery(
    { keyword: 'beatles', sortBy: 'title', sortAsc: true, offset: 0, limit: 50 },
    seqRef,
    async (args) => {
      getAlbumsPagedCalls.push(args.keyword);
      return { items: [], total: 0, offset: 0, limit: 50, has_more: false };
    },
    {
      onLoadingChange: () => {},
      onError: () => {},
      onSuccess: () => {},
      onOffsetAdjusted: () => {},
    }
  );
  assert.deepEqual(getAlbumsPagedCalls, ['beatles']);
  assert.equal(getTracksCalls.length, 2);
  assert.equal(headerSearchQuery, 'jazz');

  // 4. Switch back from Albums to All Music when get_tracks FAILS -> stays unsynced ('piano')!
  console.log('Test B.3.2: Failed get_tracks leaves query unsynced and retries on Albums -> All Music...');
  currentView = 'all';
  await simulateAppEffect(true); // fails!
  assert.deepEqual(getTracksCalls, ['', 'piano', 'jazz']);
  assert.equal(lastSyncedGlobalQuery, 'piano', 'Failed request must not update lastSyncedGlobalQuery');

  // Switch to Albums then back to All Music -> retries 'jazz' automatically because previous failed!
  currentView = 'albums';
  await simulateAppEffect(false);
  currentView = 'all';
  await simulateAppEffect(false); // now succeeds!
  assert.deepEqual(getTracksCalls, ['', 'piano', 'jazz', 'jazz']);
  assert.equal(lastSyncedGlobalQuery, 'jazz');

  // Empty search string clearing syncs cleanly too
  headerSearchQuery = '';
  await simulateAppEffect(true); // fail empty clear
  assert.equal(lastSyncedGlobalQuery, 'jazz');
  currentView = 'albums';
  await simulateAppEffect(false);
  currentView = 'all';
  await simulateAppEffect(false); // retry empty clear succeeds
  assert.equal(lastSyncedGlobalQuery, '');

  // 5. Stale request failure/success cannot overwrite newer request's synced state
  console.log('Test B.3.3: Stale get_tracks error/completion cannot overwrite newer synced state...');
  const staleReqId = 10;
  const latestReqId = 11;
  let synced = resolveSyncedGlobalQueryOnSuccess(latestReqId, latestReqId, 'latest_ok', '');
  assert.equal(synced, 'latest_ok');
  synced = resolveSyncedGlobalQueryOnSuccess(staleReqId, latestReqId, 'stale_old', synced);
  assert.equal(synced, 'latest_ok', 'Stale request must not overwrite newer synced query');
}

await testB1_LruEvictionAndCapacity();
await testB2_OutOfBoundsOffsetClampingAndRace();
await testB3_HeaderGlobalSearchIsolation();

console.log('\n=== All Phase 2.3.2-C1 B.1 / B.2 / B.3 Behavior Tests Passed! ===');
