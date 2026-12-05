import assert from 'node:assert/strict';
import fs from 'node:fs';
import path from 'node:path';
import { fileURLToPath } from 'node:url';
import {
  fetchAlbumTracksForPlayback,
  formatAlbumDuration,
  formatTrackAudioSpec,
  formatTrackNumberDisplay,
  runAlbumDetailQuery,
  runLatestAlbumPlayAction,
  shouldHandleAlbumDetailEscape,
  sortAndGroupAlbumTracks,
} from '../src/utils/albumDetailState.ts';
import {
  EMPTY_QUEUE_STATE,
  appendTracksToQueue,
  playIndexInQueue,
  playTrackInQueue,
  removeQueueItem,
  resolveNextIndex,
} from '../src/utils/playbackQueue.ts';
import {
  createNowPlayingCoverStore,
  loadNowPlayingCoverForTrack,
  NOW_PLAYING_COVER_CACHE_MAX_ENTRIES,
  resolveNowPlayingCover,
} from '../src/hooks/useNowPlayingCover.ts';
import { translations } from '../src/i18n/index.ts';

console.log('=== Music Studio Manager: Phase 2.3.2-C2-3 Album Detail Step 1 Tests ===\n');

function makeAlbumTrack(id, overrides = {}) {
  return {
    id,
    title: `Title ${id}`,
    artist: 'Artist A',
    album: 'Album A',
    album_artist: 'Album Artist A',
    track_number: 1,
    track_total: 10,
    disc_number: 1,
    disc_total: 1,
    release_year: 2024,
    release_date: '2024-05-01',
    duration_ms: 185000,
    file_path: `C:/Music/${id}.flac`,
    format: 'FLAC',
    sample_rate: 48000,
    bit_depth: 24,
    channels: 2,
    bitrate: null,
    status: 'normal',
    rating: 0,
    has_cover: true,
    is_favorite: false,
    ...overrides,
  };
}

function makeFullTrack(id, coverPath = `data:image/jpeg;base64,COVER_${id}`) {
  return {
    id,
    title: `Title ${id}`,
    artist: 'Artist A',
    album: 'Album A',
    duration_ms: 185000,
    file_path: `C:/Music/${id}.flac`,
    file_size: 1234567,
    sha256: `sha_${id}`,
    format: 'FLAC',
    sample_rate: 48000,
    bit_depth: 24,
    channels: 2,
    bitrate: null,
    material_type: 'song',
    source: 'personal',
    license_type: 'all_rights_reserved',
    license_url: null,
    license_proof: null,
    ai_tool: null,
    ai_prompt: null,
    ai_date: null,
    rating: 0,
    notes: null,
    status: 'normal',
    primary_version_id: null,
    waveform_data: null,
    cover_path: coverPath,
    lyrics: null,
    play_count: 0,
    last_played_at: null,
    created_at: '2026-01-01T00:00:00Z',
    updated_at: '2026-01-01T00:00:00Z',
    tags: [],
    is_favorite: false,
  };
}

// Test 1: Formatting helpers
{
  console.log('Test 1: Duration, track number, and audio spec formatting...');
  assert.equal(formatAlbumDuration(0), '0:00');
  assert.equal(formatAlbumDuration(-500), '0:00');
  assert.equal(formatAlbumDuration(Number.NaN), '0:00');
  assert.equal(formatAlbumDuration(185000), '3:05');
  assert.equal(formatAlbumDuration(3665000), '1:01:05');

  assert.equal(formatTrackNumberDisplay(1), '1');
  assert.equal(formatTrackNumberDisplay(12), '12');
  assert.equal(formatTrackNumberDisplay(null), '-');
  assert.equal(formatTrackNumberDisplay(undefined), '-');
  assert.equal(formatTrackNumberDisplay(0), '-');
  assert.equal(formatTrackNumberDisplay(-3), '-');

  assert.equal(
    formatTrackAudioSpec(makeAlbumTrack('t1', { format: 'flac', bit_depth: 24, sample_rate: 96000 })),
    'FLAC · 24bit / 96kHz'
  );
  assert.equal(
    formatTrackAudioSpec(
      makeAlbumTrack('t2', { format: 'mp3', bit_depth: null, sample_rate: null, bitrate: 320 })
    ),
    'MP3 · 320kbps'
  );
}

// Test 2: Single-disc sorting & unknown track numbers
{
  console.log('Test 2: Single-disc sorting with unknown track numbers...');
  const tracks = [
    makeAlbumTrack('t_unk_b', { track_number: null, file_path: 'C:/Music/z.flac', disc_number: null }),
    makeAlbumTrack('t_02', { track_number: 2, disc_number: 1 }),
    makeAlbumTrack('t_unk_a', { track_number: null, file_path: 'C:/Music/a.flac', disc_number: 1 }),
    makeAlbumTrack('t_01', { track_number: 1, disc_number: 1 }),
  ];

  const grouped = sortAndGroupAlbumTracks(tracks, 1);
  assert.equal(grouped.isMultiDisc, false);
  assert.equal(grouped.sections.length, 1);
  assert.deepEqual(
    grouped.orderedTracks.map((t) => t.id),
    ['t_01', 't_02', 't_unk_a', 't_unk_b']
  );
}

// Test 3: Multi-disc grouping including unknown disc & duplicate ID guard
{
  console.log('Test 3: Multi-disc grouping, unknown disc preservation, and dedup...');
  const tracks = [
    makeAlbumTrack('d2_t2', { disc_number: 2, track_number: 2, duration_ms: 1000 }),
    makeAlbumTrack('d_unk_1', { disc_number: null, track_number: null, duration_ms: 2000 }),
    makeAlbumTrack('d1_t1', { disc_number: 1, track_number: 1, duration_ms: 3000 }),
    makeAlbumTrack('d2_t1', { disc_number: 2, track_number: 1, duration_ms: 4000 }),
    // Duplicate ID must not duplicate output row
    makeAlbumTrack('d1_t1', { disc_number: 1, track_number: 1, duration_ms: 3000 }),
    makeAlbumTrack('d1_unk', { disc_number: 1, track_number: null, duration_ms: 5000 }),
  ];

  const grouped = sortAndGroupAlbumTracks(tracks, 2);
  assert.equal(grouped.isMultiDisc, true);
  assert.equal(grouped.sections.length, 3);
  assert.equal(grouped.sections[0].discNumber, 1);
  assert.equal(grouped.sections[0].isUnknownDisc, false);
  assert.deepEqual(
    grouped.sections[0].tracks.map((t) => t.id),
    ['d1_t1', 'd1_unk']
  );
  assert.equal(grouped.sections[0].totalDurationMs, 8000);

  assert.equal(grouped.sections[1].discNumber, 2);
  assert.deepEqual(
    grouped.sections[1].tracks.map((t) => t.id),
    ['d2_t1', 'd2_t2']
  );

  assert.equal(grouped.sections[2].discNumber, null);
  assert.equal(grouped.sections[2].isUnknownDisc, true);
  assert.deepEqual(
    grouped.sections[2].tracks.map((t) => t.id),
    ['d_unk_1']
  );
  assert.equal(grouped.orderedTracks.length, 5);
}

// Test 4: Playable track filtering across missing / unreadable / pending_relocation
{
  console.log('Test 4: Unplayable status filtering...');
  const tracks = [
    makeAlbumTrack('ok_1', { track_number: 1, status: 'normal' }),
    makeAlbumTrack('bad_missing', { track_number: 2, status: 'missing' }),
    makeAlbumTrack('bad_corrupt', { track_number: 3, status: 'unreadable' }),
    makeAlbumTrack('bad_reloc', { track_number: 4, status: 'pending_relocation' }),
    makeAlbumTrack('ok_2', { track_number: 5, status: 'normal' }),
  ];

  const grouped = sortAndGroupAlbumTracks(tracks, 1);
  assert.equal(grouped.orderedTracks.length, 5);
  assert.deepEqual(
    grouped.playableTracks.map((t) => t.id),
    ['ok_1', 'ok_2']
  );
  assert.equal(grouped.unplayableCount, 3);

  let ipcCalled = false;
  const emptyPlayRes = await fetchAlbumTracksForPlayback(
    tracks.filter((t) => t.status !== 'normal'),
    null,
    async () => {
      ipcCalled = true;
      return [];
    }
  );
  assert.equal(ipcCalled, false);
  assert.equal(emptyPlayRes.targetTrack, null);
  assert.deepEqual(emptyPlayRes.queueTracks, []);
}

// Test 5: Unified lightweight album playback strategy (always includeCovers = false regardless of count)
{
  console.log('Test 5: Unified lightweight strategy for <=100 and >100 playable tracks...');

  // 5a: 100 playable tracks -> single batch with includeCovers = false and all queue covers stripped to null
  const hundredItems = Array.from({ length: 100 }, (_, i) =>
    makeAlbumTrack(`t_${i}`, { track_number: i + 1 })
  );
  const calls100 = [];
  const res100 = await fetchAlbumTracksForPlayback(hundredItems, 't_42', async (ids, includeCovers) => {
    calls100.push({ count: ids.length, includeCovers });
    return ids.map((id) => makeFullTrack(id, includeCovers ? `COVER_${id}` : 'STALE_INLINE'));
  });
  assert.deepEqual(calls100, [{ count: 100, includeCovers: false }]);
  assert.equal(res100.usedLightweightQueue, true);
  assert.equal(res100.queueTracks.length, 100);
  assert.equal(res100.targetTrack?.id, 't_42');
  assert.equal(res100.targetTrack?.cover_path, null);
  assert.ok(res100.queueTracks.every((t) => t.cover_path === null));

  // 5b: 101 playable tracks -> still single lightweight batch (includeCovers = false), no extra starter cover call
  const items101 = Array.from({ length: 101 }, (_, i) =>
    makeAlbumTrack(`big_${i}`, { track_number: i + 1 })
  );
  const calls101 = [];
  const res101 = await fetchAlbumTracksForPlayback(items101, 'big_77', async (ids, includeCovers) => {
    calls101.push({ count: ids.length, includeCovers, first: ids[0] });
    return ids.map((id) => makeFullTrack(id, includeCovers ? `COVER_${id}` : null));
  });
  assert.deepEqual(calls101, [{ count: 101, includeCovers: false, first: 'big_0' }]);
  assert.equal(res101.usedLightweightQueue, true);
  assert.equal(res101.queueTracks.length, 101);
  assert.equal(res101.targetTrack?.id, 'big_77');
  assert.equal(res101.targetTrack?.cover_path, null);
  assert.ok(res101.queueTracks.every((t) => t.cover_path === null));
}

// Test 6: runAlbumDetailQuery stale response & error isolation
{
  console.log('Test 6: Album detail stale response and error/retry isolation...');
  const seqRef = { current: 0 };
  let activeDetail = null;
  let activeError = null;
  let loading = false;

  let resolveSlowA;
  const slowA = new Promise((r) => {
    resolveSlowA = r;
  });

  const pA = runAlbumDetailQuery(
    'alb_A',
    seqRef,
    async () => slowA,
    {
      onLoadingChange: (v) => {
        loading = v;
      },
      onError: (e) => {
        activeError = e;
      },
      onSuccess: (d) => {
        activeDetail = d;
      },
    }
  );

  const pB = runAlbumDetailQuery(
    'alb_B',
    seqRef,
    async (id) => ({
      summary: { album_id: id, title: 'Album B' },
      tracks: [makeAlbumTrack('b1')],
    }),
    {
      onLoadingChange: (v) => {
        loading = v;
      },
      onError: (e) => {
        activeError = e;
      },
      onSuccess: (d) => {
        activeDetail = d;
      },
    }
  );

  await pB;
  assert.equal(activeDetail?.summary.album_id, 'alb_B');
  assert.equal(loading, false);

  // Now slow A finishes late -> must NOT overwrite B!
  resolveSlowA({
    summary: { album_id: 'alb_A', title: 'Album A' },
    tracks: [makeAlbumTrack('a1')],
  });
  await pA;
  assert.equal(activeDetail?.summary.album_id, 'alb_B');
  assert.equal(activeError, null);
}

// Test 7: runLatestAlbumPlayAction rapid click race protection
{
  console.log('Test 7: Rapid playback resolution clicks discard stale track selection...');
  const actionSeqRef = { current: 0 };
  const playedTargets = [];

  let resolveSlowPlay;
  const slowPlay = new Promise((r) => {
    resolveSlowPlay = r;
  });

  const pClick1 = runLatestAlbumPlayAction(
    actionSeqRef,
    async () => slowPlay,
    (res) => playedTargets.push(res)
  );

  const pClick2 = runLatestAlbumPlayAction(
    actionSeqRef,
    async () => 'track_2',
    (res) => playedTargets.push(res)
  );

  assert.equal(await pClick2, true);
  resolveSlowPlay('track_1');
  assert.equal(await pClick1, false);
  assert.deepEqual(playedTargets, ['track_2']);
}

// Test 8: i18n parity check for albumDetail across zh-TW, zh-CN, en
{
  console.log('Test 8: i18n albumDetail key parity across zh-TW, zh-CN, and en...');
  const baseKeys = Object.keys(translations['zh-TW'].albumDetail).sort();
  assert.ok(baseKeys.length >= 25);
  for (const locale of ['zh-TW', 'zh-CN', 'en']) {
    const dict = translations[locale].albumDetail;
    assert.ok(dict, `Missing albumDetail dictionary in ${locale}`);
    assert.deepEqual(Object.keys(dict).sort(), baseKeys, `Key mismatch in ${locale}`);
    assert.equal(typeof dict.discLabel(2), 'string');
    assert.equal(typeof dict.addedToQueue(5), 'string');
  }
}

// Test 9: Playing whole album & playing single track preserves full album queue sequence (incl. >100 tracks)
{
  console.log('Test 9: Play album and single-track click keep full ordered queue sequence...');
  const albumItems = [
    makeAlbumTrack('d1_1', { disc_number: 1, track_number: 1 }),
    makeAlbumTrack('d1_2_missing', { disc_number: 1, track_number: 2, status: 'missing' }),
    makeAlbumTrack('d2_1', { disc_number: 2, track_number: 1 }),
    makeAlbumTrack('d_unk', { disc_number: null, track_number: null }),
  ];
  const grouped = sortAndGroupAlbumTracks(albumItems, 2);
  const resPlaySingle = await fetchAlbumTracksForPlayback(
    grouped.playableTracks,
    'd2_1',
    async (ids, includeCovers) =>
      ids.map((id) => makeFullTrack(id, includeCovers ? `COVER_${id}` : null))
  );

  const qState = playTrackInQueue(
    EMPTY_QUEUE_STATE,
    resPlaySingle.targetTrack,
    resPlaySingle.queueTracks
  );
  assert.equal(qState.targetTrack?.id, 'd2_1');
  assert.deepEqual(
    qState.state.queue.map((t) => t.id),
    ['d1_1', 'd2_1', 'd_unk']
  );
  assert.equal(qState.state.queueIndex, 1);

  const nextIdx = resolveNextIndex(qState.state, { repeatMode: 'off', isShuffle: false, fromEnded: true });
  assert.equal(nextIdx, 2);
  assert.equal(qState.state.queue[nextIdx].id, 'd_unk');
}

// Test 10: Shared now-playing cover hook cache, in-flight dedup (MiniPlayer + FullPlayer), & large-album track switch
{
  console.log('Test 10: Shared now-playing cover LRU cache, Mini+Full dedup, and track advance...');
  assert.ok(NOW_PLAYING_COVER_CACHE_MAX_ENTRIES >= 64 && NOW_PLAYING_COVER_CACHE_MAX_ENTRIES <= 120);

  const store = createNowPlayingCoverStore(3);
  let ipcCount = 0;
  let resolveSlowFetch;
  const slowFetchPromise = new Promise((r) => {
    resolveSlowFetch = r;
  });

  // Track with stale/inline cover_path -> MUST ignore inline cover and lazy-load fresh artwork via IPC
  const staleInlineTrack = makeFullTrack('inline_t', 'data:image/png;base64,INLINE');
  const lazyResolved = await resolveNowPlayingCover(store, staleInlineTrack, async () => {
    ipcCount += 1;
    return 'DYNAMIC_LAZY_COVER';
  });
  assert.equal(lazyResolved, 'DYNAMIC_LAZY_COVER');
  assert.equal(ipcCount, 1);

  // Two players (MiniPlayer + FullPlayer) concurrently requesting track #2 (cover_path === null) -> only 1 additional IPC
  const lightTrack2 = makeFullTrack('big_2', null);
  const pMini = resolveNowPlayingCover(store, lightTrack2, async () => {
    ipcCount += 1;
    return slowFetchPromise;
  });
  const pFull = resolveNowPlayingCover(store, lightTrack2, async () => {
    ipcCount += 1;
    return 'DUPLICATE_CALL';
  });
  assert.equal(ipcCount, 2, 'MiniPlayer + FullPlayer must share in-flight request');

  resolveSlowFetch('data:image/jpeg;base64,BIG_2');
  const [cMini, cFull] = await Promise.all([pMini, pFull]);
  assert.equal(cMini, 'data:image/jpeg;base64,BIG_2');
  assert.equal(cFull, 'data:image/jpeg;base64,BIG_2');

  // Re-reading big_2 hits LRU cache -> still 2 IPC total
  const cCached = await resolveNowPlayingCover(store, lightTrack2, async () => {
    ipcCount += 1;
    return 'CACHE_MISS';
  });
  assert.equal(cCached, 'data:image/jpeg;base64,BIG_2');
  assert.equal(ipcCount, 2);

  // Verify original queue Track object was NOT mutated with Base64
  assert.equal(lightTrack2.cover_path, null);
}

// Test 11: Null cover caching and LRU bounded eviction
{
  console.log('Test 11: Confirmed null cover caching and LRU eviction bound...');
  const store = createNowPlayingCoverStore(2);
  let ipcCount = 0;

  const noCoverTrack = makeFullTrack('no_art', null);
  assert.equal(
    await resolveNowPlayingCover(store, noCoverTrack, async () => {
      ipcCount += 1;
      return '';
    }),
    null
  );
  assert.equal(ipcCount, 1);

  // Second request for no_art must hit null cache entry (0 extra IPC)
  assert.equal(
    await resolveNowPlayingCover(store, noCoverTrack, async () => {
      ipcCount += 1;
      return 'NEVER';
    }),
    null
  );
  assert.equal(ipcCount, 1);

  // Fill beyond capacity 2 -> oldest ('no_art') must be evicted
  await resolveNowPlayingCover(store, makeFullTrack('t_a', null), async () => 'A');
  await resolveNowPlayingCover(store, makeFullTrack('t_b', null), async () => 'B');
  assert.equal(store.cache.size, 2);
  assert.equal(store.cache.has('no_art'), false);
  assert.equal(store.cache.has('t_a'), true);
  assert.equal(store.cache.has('t_b'), true);
}

// Test 12: Rapid track switch stale cover guard, IPC failure degradation, and unmount safety
{
  console.log('Test 12: Stale cover guard on rapid skip, IPC error fallback, and unmount safety...');
  const store = createNowPlayingCoverStore(10);
  const seqRef = { current: 0 };
  let isUnmounted = false;
  const committed = [];

  let resolveSlowOld;
  const slowOld = new Promise((r) => {
    resolveSlowOld = r;
  });

  const tOld = makeFullTrack('old_t', null);
  const tNew = makeFullTrack('new_t', null);

  const pOld = loadNowPlayingCoverForTrack(
    store,
    tOld,
    seqRef,
    () => isUnmounted,
    async () => slowOld,
    (payload) => committed.push(payload)
  );

  const pNew = loadNowPlayingCoverForTrack(
    store,
    tNew,
    seqRef,
    () => isUnmounted,
    async () => 'COVER_NEW',
    (payload) => committed.push(payload)
  );

  await pNew;
  assert.deepEqual(committed, [{ trackId: 'new_t', url: 'COVER_NEW' }]);

  // Slow old cover resolves late -> must NOT overwrite new cover
  resolveSlowOld('COVER_OLD');
  await pOld;
  assert.deepEqual(committed, [{ trackId: 'new_t', url: 'COVER_NEW' }]);

  // IPC failure degrades cleanly to null without throwing
  const errCommitted = [];
  await loadNowPlayingCoverForTrack(
    store,
    makeFullTrack('err_t', null),
    seqRef,
    () => isUnmounted,
    async () => {
      throw new Error('Disk / DB error');
    },
    (payload) => errCommitted.push(payload)
  );
  assert.deepEqual(errCommitted, [{ trackId: 'err_t', url: null }]);

  // Unmounted component must never update state
  let resolveAfterUnmount;
  const afterUnmountPromise = new Promise((r) => {
    resolveAfterUnmount = r;
  });
  const unmountCommitted = [];
  const pUnmount = loadNowPlayingCoverForTrack(
    store,
    makeFullTrack('unmount_t', null),
    seqRef,
    () => isUnmounted,
    async () => afterUnmountPromise,
    (payload) => unmountCommitted.push(payload)
  );
  isUnmounted = true;
  resolveAfterUnmount('COVER_LATE');
  await pUnmount;
  assert.deepEqual(unmountCommitted, []);
}

// Test 13: Structural verification of AlbumsView nested AlbumDetailView & player integration
{
  console.log('Test 13: Verify AlbumsView preserves browser state & Mini/FullPlayer use shared cover hook...');
  const __dirname = path.dirname(fileURLToPath(import.meta.url));
  const root = path.resolve(__dirname, '..');

  const albumsViewSrc = fs.readFileSync(
    path.join(root, 'src', 'components', 'views', 'AlbumsView.tsx'),
    'utf-8'
  );
  assert.ok(albumsViewSrc.includes('AlbumDetailView'), 'AlbumsView must render nested AlbumDetailView');
  assert.ok(
    albumsViewSrc.includes("selectedAlbumId ? 'hidden'"),
    'AlbumsView must hide (keep mounted) list container to preserve search/sort/offset/cache on Back'
  );

  const miniSrc = fs.readFileSync(
    path.join(root, 'src', 'components', 'player', 'MiniPlayer.tsx'),
    'utf-8'
  );
  const fullSrc = fs.readFileSync(
    path.join(root, 'src', 'components', 'player', 'FullPlayer.tsx'),
    'utf-8'
  );
  assert.ok(miniSrc.includes('useNowPlayingCover'), 'MiniPlayer must use useNowPlayingCover');
  assert.ok(fullSrc.includes('useNowPlayingCover'), 'FullPlayer must use useNowPlayingCover');
}

// Test 14: Escape guard pure decision conditions
{
  console.log('Test 14: Escape guard handles overlays, inputs, contentEditable, and defaultPrevented...');
  const baseParams = {
    key: 'Escape',
    defaultPrevented: false,
    isExpanded: false,
    isGlobalOverlayOpen: false,
    targetTagName: 'DIV',
    isContentEditable: false,
  };

  assert.equal(shouldHandleAlbumDetailEscape(baseParams), true);
  assert.equal(shouldHandleAlbumDetailEscape({ ...baseParams, targetTagName: null }), true);
  assert.equal(shouldHandleAlbumDetailEscape({ ...baseParams, key: 'Enter' }), false);
  assert.equal(shouldHandleAlbumDetailEscape({ ...baseParams, defaultPrevented: true }), false);
  assert.equal(shouldHandleAlbumDetailEscape({ ...baseParams, isExpanded: true }), false);
  assert.equal(shouldHandleAlbumDetailEscape({ ...baseParams, isGlobalOverlayOpen: true }), false);
  assert.equal(shouldHandleAlbumDetailEscape({ ...baseParams, targetTagName: 'INPUT' }), false);
  assert.equal(shouldHandleAlbumDetailEscape({ ...baseParams, targetTagName: 'input' }), false);
  assert.equal(shouldHandleAlbumDetailEscape({ ...baseParams, targetTagName: 'TEXTAREA' }), false);
  assert.equal(shouldHandleAlbumDetailEscape({ ...baseParams, targetTagName: 'SELECT' }), false);
  assert.equal(shouldHandleAlbumDetailEscape({ ...baseParams, isContentEditable: true }), false);
}

// Test 15: End-to-end 105-track large album, cover fallback, shared player cache, and duplicate IDs in queue
{
  console.log('Test 15: 105-track large album queue, starter cover fallback, Mini+Full sync, and duplicate IDs...');
  const items107 = [
    ...Array.from({ length: 105 }, (_, i) => makeAlbumTrack(`lg_${i}`, { track_number: i + 1 })),
    makeAlbumTrack('lg_missing', { track_number: 106, status: 'missing' }),
    makeAlbumTrack('lg_unreadable', { track_number: 107, status: 'unreadable' }),
  ];
  const grouped105 = sortAndGroupAlbumTracks(items107, 1);
  assert.equal(grouped105.playableTracks.length, 105);

  // 15a: Normal 105-track load -> single bulk batch includeCovers=false and all covers stripped to null
  const ipcCalls = [];
  const res105 = await fetchAlbumTracksForPlayback(
    grouped105.playableTracks,
    null,
    async (ids, includeCovers) => {
      ipcCalls.push({ len: ids.length, includeCovers });
      return ids.map((id) => makeFullTrack(id, includeCovers ? `COVER_${id}` : null));
    }
  );
  assert.deepEqual(ipcCalls, [{ len: 105, includeCovers: false }]);
  assert.equal(res105.usedLightweightQueue, true);
  assert.equal(res105.queueTracks.length, 105);
  assert.equal(res105.targetTrack?.id, 'lg_0');
  assert.equal(res105.targetTrack?.cover_path, null);
  assert.ok(res105.queueTracks.every((t) => t.cover_path === null));

  // 15b: Playback queue loads lightweight tracks (includeCovers=false), and lazy cover IPC failure degrades safely to null without breaking queue
  const resQueueOk = await fetchAlbumTracksForPlayback(
    grouped105.playableTracks,
    'lg_5',
    async (ids, includeCovers) => {
      assert.equal(includeCovers, false);
      return ids.map((id) => makeFullTrack(id, null));
    }
  );
  assert.equal(resQueueOk.queueTracks.length, 105);
  assert.equal(resQueueOk.targetTrack?.id, 'lg_5');
  assert.equal(resQueueOk.targetTrack?.cover_path, null);

  const errCoverStore = createNowPlayingCoverStore(4);
  const errSeq = { current: 0 };
  const errOut = [];
  await loadNowPlayingCoverForTrack(
    errCoverStore,
    resQueueOk.targetTrack,
    errSeq,
    () => false,
    async () => {
      throw new Error('Lazy cover IPC failed');
    },
    (p) => errOut.push(p)
  );
  assert.deepEqual(errOut, [{ trackId: 'lg_5', url: null }]);

  // 15c: Advance to subsequent tracks -> MiniPlayer & FullPlayer share single cover IPC + LRU cache
  let qState = playTrackInQueue(EMPTY_QUEUE_STATE, res105.targetTrack, res105.queueTracks).state;
  const nextIdx1 = resolveNextIndex(qState, { repeatMode: 'off', isShuffle: false, fromEnded: true });
  assert.equal(nextIdx1, 1);
  qState = { ...qState, queueIndex: nextIdx1 };

  const sharedStore = createNowPlayingCoverStore(4);
  let coverIpcCount = 0;
  const miniSeq = { current: 0 };
  const fullSeq = { current: 0 };
  const miniOut = [];
  const fullOut = [];

  let releaseCover1;
  const gateCover1 = new Promise((r) => {
    releaseCover1 = r;
  });

  const pMini1 = loadNowPlayingCoverForTrack(
    sharedStore,
    qState.queue[1],
    miniSeq,
    () => false,
    async (id) => {
      coverIpcCount += 1;
      await gateCover1;
      return `DYNAMIC_COVER_${id}`;
    },
    (p) => miniOut.push(p)
  );
  const pFull1 = loadNowPlayingCoverForTrack(
    sharedStore,
    qState.queue[1],
    fullSeq,
    () => false,
    async () => {
      coverIpcCount += 1;
      return 'SHOULD_DEDUP';
    },
    (p) => fullOut.push(p)
  );
  assert.equal(coverIpcCount, 1);
  releaseCover1();
  await Promise.all([pMini1, pFull1]);
  assert.deepEqual(miniOut, [{ trackId: 'lg_1', url: 'DYNAMIC_COVER_lg_1' }]);
  assert.deepEqual(fullOut, [{ trackId: 'lg_1', url: 'DYNAMIC_COVER_lg_1' }]);

  // Revisiting lg_1 hits shared LRU cache without additional IPC
  await loadNowPlayingCoverForTrack(
    sharedStore,
    qState.queue[1],
    miniSeq,
    () => false,
    async () => {
      coverIpcCount += 1;
      return 'NO_RETRY';
    },
    (p) => miniOut.push(p)
  );
  assert.equal(coverIpcCount, 1);

  // 15d: Enqueue same 105-track album again (duplicate IDs) -> play 2nd occurrence by index & remove cleanly
  const appended = appendTracksToQueue(qState, res105.queueTracks);
  assert.equal(appended.addedCount, 105);
  assert.equal(appended.state.queue.length, 210);

  const secondCopySlot = 105 + 4; // second copy of lg_4
  const playedDup = playIndexInQueue(appended.state, secondCopySlot);
  assert.equal(playedDup.state.queueIndex, secondCopySlot);
  assert.equal(playedDup.targetTrack?.id, 'lg_4');

  // Remove the 1st copy (index 4) -> 2nd copy stays in queue and active index shifts from 109 to 108
  const removedFirst = removeQueueItem(playedDup.state, 4, { repeatMode: 'off' });
  assert.equal(removedFirst.activeTrackChanged, false);
  assert.equal(removedFirst.state.queue.length, 209);
  assert.equal(removedFirst.state.queueIndex, secondCopySlot - 1);
  assert.equal(removedFirst.state.queue[removedFirst.state.queueIndex].id, 'lg_4');
}

console.log('\n=== All Phase 2.3.2-C2-4 Stage 2 Album Detail & Integration Tests Passed! ===');
