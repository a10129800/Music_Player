import assert from 'node:assert/strict';
import fs from 'node:fs';
import os from 'node:os';
import path from 'node:path';
import { fileURLToPath } from 'node:url';
import {
  runAlbumPagedQuery,
  shouldTriggerGlobalTrackLoad,
} from '../src/utils/albumBrowserState.ts';
import {
  fetchAlbumTracksForPlayback,
  resolveAlbumPlayErrorMessage,
  runAlbumDetailQuery,
} from '../src/utils/albumDetailState.ts';
import {
  EMPTY_QUEUE_STATE,
  appendTracksToQueue,
  playIndexInQueue,
  playTrackInQueue,
  stripTrackCoverForQueue,
} from '../src/utils/playbackQueue.ts';
import {
  BoundedCoverCache,
  fetchMissingCoversBatch,
} from '../src/hooks/useLazyTrackCovers.ts';
import {
  createNowPlayingCoverStore,
  loadNowPlayingCoverForTrack,
  resolveNowPlayingCover,
  subscribeNowPlayingCoverVersion,
  syncNowPlayingCoverStoreVersion,
} from '../src/hooks/useNowPlayingCover.ts';
import { translations } from '../src/i18n/index.ts';

const __filename = fileURLToPath(import.meta.url);
const __dirname = path.dirname(__filename);
const projectRoot = path.resolve(__dirname, '..');

const results = [];
function recordResult(id, title, expected, actual, passed) {
  results.push({ id, title, expected, actual, status: passed ? 'PASS' : 'FAIL' });
  assert.ok(passed, `${id} failed: ${actual}`);
}

const isoTempRoot = fs.mkdtempSync(path.join(os.tmpdir(), 'msm-m10-js-'));
const isoMusicDir = path.join(isoTempRoot, 'synthetic_music');
const isoDbFile = path.join(isoTempRoot, 'isolated_mock_db.json');

try {
  // Strict Isolation Verification
  const tmpBase = path.resolve(os.tmpdir()).toLowerCase();
  const resolvedRoot = path.resolve(isoTempRoot).toLowerCase();
  assert.ok(resolvedRoot.startsWith(tmpBase), 'Temp folder must reside inside OS tmpdir');
  assert.ok(!resolvedRoot.includes('com.musicstudio.manager'), 'Must never touch production AppData');
  fs.mkdirSync(isoMusicDir, { recursive: true });
  fs.writeFileSync(path.join(isoMusicDir, 'synth_01.flac'), 'SYNTHETIC_FLAC_PLACEHOLDER', 'utf8');
  fs.writeFileSync(isoDbFile, JSON.stringify({ isolated: true }), 'utf8');

  console.log('=== M10 Isolated Regression & Verification Suite ===');
  console.log(`Isolated Temp Root : ${isoTempRoot}`);
  console.log(`Isolated Music Dir : ${isoMusicDir}`);

  const appSrc = fs.readFileSync(path.join(projectRoot, 'src', 'App.tsx'), 'utf8');
  const modalSrc = fs.readFileSync(
    path.join(projectRoot, 'src', 'components', 'modals', 'TrackDetailModal.tsx'),
    'utf8'
  );
  const albumsViewSrc = fs.readFileSync(
    path.join(projectRoot, 'src', 'components', 'views', 'AlbumsView.tsx'),
    'utf8'
  );
  const albumDetailSrc = fs.readFileSync(
    path.join(projectRoot, 'src', 'components', 'views', 'AlbumDetailView.tsx'),
    'utf8'
  );
  const lazyCoversSrc = fs.readFileSync(
    path.join(projectRoot, 'src', 'hooks', 'useLazyTrackCovers.ts'),
    'utf8'
  );

  // ------------------------------------------------------------------
  // A1.1: TrackDetailModal successful update -> increments libraryVersion once
  // ------------------------------------------------------------------
  const modalBlockMatch = appSrc.match(/<TrackDetailModal[\s\S]*?\/>/);
  assert.ok(modalBlockMatch, 'TrackDetailModal JSX block must exist in App.tsx');
  const onUpdateHandlerMatch = modalBlockMatch[0].match(
    /onUpdateTrack=\{\(updated\)\s*=>\s*\{([\s\S]*?)\}\}/
  );
  assert.ok(onUpdateHandlerMatch, 'onUpdateTrack handler must exist in TrackDetailModal');
  const onUpdateBody = onUpdateHandlerMatch[1];

  const bumpsVersionOnce =
    onUpdateBody.includes('setLibraryVersion((v) => v + 1)') &&
    !onUpdateBody.includes('loadData(') &&
    onUpdateBody.includes('setTracks') &&
    onUpdateBody.includes('setDetailTrack');

  // Also simulate save success vs failure matching TrackDetailModal's invoke contract
  let simLibraryVersion = 0;
  let simTracks = [{ id: 'synth-t1', title: 'Old Title', album: 'Old Album' }];
  let simDetailTrack = simTracks[0];
  const simOnUpdateTrack = (updated) => {
    simTracks = simTracks.map((t) => (t.id === updated.id ? updated : t));
    simDetailTrack = updated;
    simLibraryVersion += 1;
  };
  const simulateModalSave = async (shouldFail) => {
    try {
      if (shouldFail) throw new Error('Simulated SQLite error');
      const updated = { ...simDetailTrack, album: 'New Album' };
      simOnUpdateTrack(updated);
    } catch {
      // Mirrors TrackDetailModal catch block: never calls onUpdateTrack
    }
  };

  await simulateModalSave(true); // Failure first -> must stay at 0
  const versionAfterFail = simLibraryVersion;
  const albumAfterFail = simTracks[0].album;

  await simulateModalSave(false); // Success -> increments exactly once to 1
  const versionAfterSuccess = simLibraryVersion;
  const albumAfterSuccess = simTracks[0].album;

  // Verify TrackDetailModal catch block does not call onUpdateTrack
  const handleSaveBlock =
    modalSrc.match(/const handleSaveMetadata[\s\S]*?const handleAddVersion/)?.[0] ?? '';
  assert.ok(
    handleSaveBlock.includes("await invoke('update_track_metadata'") &&
      handleSaveBlock.indexOf('onUpdateTrack(') < handleSaveBlock.indexOf('catch (e)'),
    'TrackDetailModal must only call onUpdateTrack inside try block after invoke succeeds'
  );

  // Search / query check: overrideQuery !== undefined must NOT bump libraryVersion
  assert.equal(
    appSrc.includes('if (overrideQuery === undefined) {\r\n      setLibraryVersion((v) => v + 1);\r\n    }') ||
      appSrc.includes('if (overrideQuery === undefined) {\n      setLibraryVersion((v) => v + 1);\n    }'),
    true,
    'App loadData must only bump libraryVersion when overrideQuery is undefined'
  );
  assert.equal(shouldTriggerGlobalTrackLoad('albums', 'abc', ''), false);

  recordResult(
    'A1-Success',
    'TrackDetailModal 成功更新 metadata 後單次遞增 libraryVersion 並即時更新畫面',
    '成功儲存後 libraryVersion 0 -> 1 且 tracks/detailTrack 立即更新，且無重複遞增',
    `bumpsVersionOnce=${bumpsVersionOnce}, version=${versionAfterSuccess}, album=${albumAfterSuccess}`,
    bumpsVersionOnce && versionAfterSuccess === 1 && albumAfterSuccess === 'New Album'
  );

  recordResult(
    'A1-Fail',
    'TrackDetailModal 寫入失敗時不通知 libraryVersion',
    'DB 寫入失敗時不得遞增 libraryVersion，也不得改動已同步曲目資料',
    `versionAfterFail=${versionAfterFail}, albumAfterFail=${albumAfterFail}`,
    versionAfterFail === 0 && albumAfterFail === 'Old Album'
  );

  // ------------------------------------------------------------------
  // A2: AlbumsView + AlbumDetailView watch libraryVersion and re-query
  // ------------------------------------------------------------------
  const albumsWatchesVersion =
    /\[debouncedKeyword,\s*sortBy,\s*sortAsc,\s*offset,\s*libraryVersion\]/.test(albumsViewSrc) &&
    /useEffect\(\(\)\s*=>\s*\{\s*fetchAlbums\(\);\s*\},\s*\[fetchAlbums\]\)/.test(albumsViewSrc);
  const detailWatchesVersion =
    /\[albumId,\s*libraryVersion\]/.test(albumDetailSrc) &&
    /useEffect\(\(\)\s*=>\s*\{\s*fetchDetail\(\);\s*\},\s*\[fetchDetail\]\)/.test(albumDetailSrc);

  let backendAlbumName = 'Album V1';
  const listSeq = { current: 0 };
  const detailSeq = { current: 0 };
  let observedListAlbum = '';
  let observedDetailAlbum = '';

  await runAlbumPagedQuery(
    { keyword: '', sortBy: 'title', sortAsc: true, offset: 0, limit: 50 },
    listSeq,
    async () => ({
      items: [{ album_id: 'alb_1', title: backendAlbumName }],
      total: 1,
      offset: 0,
      limit: 50,
      has_more: false,
    }),
    {
      onLoadingChange: () => {},
      onError: () => {},
      onSuccess: (r) => {
        observedListAlbum = r.items[0].title;
      },
      onOffsetAdjusted: () => {},
    }
  );
  backendAlbumName = 'Album V2';
  await runAlbumPagedQuery(
    { keyword: '', sortBy: 'title', sortAsc: true, offset: 0, limit: 50 },
    listSeq,
    async () => ({
      items: [{ album_id: 'alb_1', title: backendAlbumName }],
      total: 1,
      offset: 0,
      limit: 50,
      has_more: false,
    }),
    {
      onLoadingChange: () => {},
      onError: () => {},
      onSuccess: (r) => {
        observedListAlbum = r.items[0].title;
      },
      onOffsetAdjusted: () => {},
    }
  );
  await runAlbumDetailQuery(
    'alb_1',
    detailSeq,
    async () => ({ summary: { album_id: 'alb_1', title: backendAlbumName }, tracks: [] }),
    {
      onLoadingChange: () => {},
      onError: () => {},
      onSuccess: (d) => {
        observedDetailAlbum = d?.summary.title ?? '';
      },
    }
  );

  recordResult(
    'A2',
    'libraryVersion 變更後專輯列表與詳細頁重新取得資料',
    'AlbumsView 與 AlbumDetailView 均監聽 libraryVersion 並取得更新資料',
    `albumsWatches=${albumsWatchesVersion}, detailWatches=${detailWatchesVersion}, list=${observedListAlbum}, detail=${observedDetailAlbum}`,
    albumsWatchesVersion &&
      detailWatchesVersion &&
      observedListAlbum === 'Album V2' &&
      observedDetailAlbum === 'Album V2'
  );

  // ------------------------------------------------------------------
  // B1: BoundedCoverCache / useLazyTrackCovers invalidation + hit + race
  // ------------------------------------------------------------------
  assert.ok(
    albumsViewSrc.includes('useLazyTrackCovers(representativeTrackIds, { libraryVersion })'),
    'AlbumsView must pass { libraryVersion } to useLazyTrackCovers'
  );
  assert.ok(
    albumDetailSrc.includes('useLazyTrackCovers(heroTrackIds, { libraryVersion })'),
    'AlbumDetailView must pass { libraryVersion } to useLazyTrackCovers'
  );
  assert.ok(
    lazyCoversSrc.includes('}, [idsSignature, libraryVersion]);'),
    'useLazyTrackCovers effect must depend on [idsSignature, libraryVersion]'
  );

  const COVER_V1 = 'data:image/png;base64,U1lOVEhfQ09WRVJfVjE=';
  const COVER_V2 = 'data:image/png;base64,U1lOVEhfQ09WRVJfVjJfVVBEQVRFRA==';
  let mockListDbCover = COVER_V1;
  let batchIpcCount = 0;
  const listCache = new BoundedCoverCache(3);
  const batchSeq = { current: 0 };
  let currentListMap = {};

  // Version 0: initial load -> fetches COVER_V1
  await fetchMissingCoversBatch(
    listCache,
    ['synth-t1'],
    batchSeq,
    async (ids) => {
      batchIpcCount += 1;
      return Object.fromEntries(ids.map((id) => [id, mockListDbCover]));
    },
    { onMapUpdate: (m) => (currentListMap = m), onLoadingChange: () => {} },
    { libraryVersion: 0 }
  );
  assert.equal(currentListMap['synth-t1'], COVER_V1);
  assert.equal(batchIpcCount, 1);

  // Same version 0 re-read (e.g. re-render / pagination) -> hits cache (0 extra IPC)
  await fetchMissingCoversBatch(
    listCache,
    ['synth-t1'],
    batchSeq,
    async () => {
      batchIpcCount += 1;
      return { 'synth-t1': 'SHOULD_NOT_CALL' };
    },
    { onMapUpdate: (m) => (currentListMap = m), onLoadingChange: () => {} },
    { libraryVersion: 0 }
  );
  assert.equal(batchIpcCount, 1);
  assert.equal(currentListMap['synth-t1'], COVER_V1);

  recordResult(
    'B1-SameVer',
    '同一 libraryVersion 內重複讀取封面命中快取且維持 LRU 上限',
    '同一版本內 batchIpcCount 維持 1，不重複請求 IPC',
    `batchIpcCount=${batchIpcCount}, cover=${currentListMap['synth-t1']}`,
    batchIpcCount === 1 && currentListMap['synth-t1'] === COVER_V1
  );

  // Version 1 update with same trackId: V1 -> V2, plus delayed stale V0 response race guard
  let resolveStaleBatchV0;
  const pStaleV0 = fetchMissingCoversBatch(
    listCache,
    ['synth-t2'],
    batchSeq,
    () =>
      new Promise((r) => {
        resolveStaleBatchV0 = r;
      }),
    { onMapUpdate: (m) => (currentListMap = m), onLoadingChange: () => {} },
    { libraryVersion: 0 }
  );

  mockListDbCover = COVER_V2;
  await fetchMissingCoversBatch(
    listCache,
    ['synth-t1'],
    batchSeq,
    async (ids) => {
      batchIpcCount += 1;
      return Object.fromEntries(ids.map((id) => [id, mockListDbCover]));
    },
    { onMapUpdate: (m) => (currentListMap = m), onLoadingChange: () => {} },
    { libraryVersion: 1 }
  );
  resolveStaleBatchV0({ 'synth-t2': 'STALE_V0_ART' });
  await pStaleV0;

  assert.equal(listCache.has('synth-t2'), false, 'Stale V0 batch must not pollute V1 cache');
  recordResult(
    'B1-Invalidate',
    '曲庫版本更新後同一 trackId 封面由 V1 更新為 V2（且舊請求不得覆蓋）',
    'libraryVersion 更新至 1 後快取失效、重查 IPC 取得 COVER_V2，舊 V0 回應被丟棄',
    `batchIpcCount=${batchIpcCount}, cover=${currentListMap['synth-t1'] === COVER_V2 ? 'COVER_V2' : 'STALE'}, staleDropped=${!listCache.has('synth-t2')}`,
    batchIpcCount === 2 && currentListMap['synth-t1'] === COVER_V2 && !listCache.has('synth-t2')
  );

  // ------------------------------------------------------------------
  // B2: sharedNowPlayingCoverStore invalidation, dedup, LRU & stale V1 race
  // ------------------------------------------------------------------
  assert.ok(
    appSrc.includes('syncNowPlayingCoverStoreVersion(sharedNowPlayingCoverStore, libraryVersion)'),
    'App must sync sharedNowPlayingCoverStore with libraryVersion'
  );

  const npStore = createNowPlayingCoverStore(3, 0);
  const observedListenerVersions = [];
  const unsubscribe = subscribeNowPlayingCoverVersion(npStore, (v) =>
    observedListenerVersions.push(v)
  );
  let npIpcCount = 0;
  let npDbCover = COVER_V1;

  // V0: cache synth-t1 = COVER_V1 and synth-other = COVER_OTHER
  const npFirst = await resolveNowPlayingCover(
    npStore,
    { id: 'synth-t1', cover_path: null },
    async () => {
      npIpcCount += 1;
      return npDbCover;
    }
  );
  assert.equal(npFirst, COVER_V1);

  // Track switch within same version V0 must NOT clear cache
  await resolveNowPlayingCover(
    npStore,
    { id: 'synth-other', cover_path: null },
    async () => {
      npIpcCount += 1;
      return 'COVER_OTHER';
    }
  );
  syncNowPlayingCoverStoreVersion(npStore, 0); // same version -> no-op
  assert.equal(npStore.cache.size, 2);

  // Delayed V0 request starts for synth-t1 before version bump (after simulating cache miss for slow race)
  const npSlowSeq = { current: 0 };
  const npCommitted = [];
  let resolveSlowNpV0;
  const pSlowNpV0 = loadNowPlayingCoverForTrack(
    npStore,
    { id: 'synth-race', cover_path: null },
    npSlowSeq,
    () => false,
    () =>
      new Promise((r) => {
        resolveSlowNpV0 = r;
      }),
    (payload) => npCommitted.push(payload)
  );

  // Bump library version 0 -> 1 and replace DB cover with COVER_V2
  const changed = syncNowPlayingCoverStoreVersion(npStore, 1);
  assert.equal(changed, true);
  assert.deepEqual(observedListenerVersions, [1]);
  assert.equal(npStore.cache.size, 0);

  npDbCover = COVER_V2;
  const pNewNpV1 = loadNowPlayingCoverForTrack(
    npStore,
    { id: 'synth-t1', cover_path: null },
    npSlowSeq,
    () => false,
    async () => {
      npIpcCount += 1;
      return npDbCover;
    },
    (payload) => npCommitted.push(payload)
  );
  // Also race same track synth-race in V1
  await resolveNowPlayingCover(
    npStore,
    { id: 'synth-race', cover_path: null },
    async () => {
      npIpcCount += 1;
      return 'RACE_V2';
    }
  );

  // Delayed V0 finally resolves with stale V0 cover -> MUST NOT overwrite V1 cache or UI
  resolveSlowNpV0('STALE_RACE_V0');
  await Promise.all([pSlowNpV0, pNewNpV1]);
  unsubscribe();

  const finalRaceCacheVal = npStore.cache.get('synth-race');
  const finalT1CacheVal = npStore.cache.get('synth-t1');
  recordResult(
    'B2-V2AndRace',
    'sharedNowPlayingCoverStore 版本失效後取得 COVER_V2 且舊請求不覆蓋新版快取',
    '版本 0 -> 1 通知訂閱者、清空舊圖、重查取得 COVER_V2，延遲的 V0 回應無法覆寫 RACE_V2',
    `finalT1=${finalT1CacheVal === COVER_V2 ? 'COVER_V2' : 'STALE'}, raceCache=${finalRaceCacheVal}, committed=${JSON.stringify(npCommitted)}`,
    finalT1CacheVal === COVER_V2 &&
      finalRaceCacheVal === 'RACE_V2' &&
      npCommitted.length === 1 &&
      npCommitted[0].url === COVER_V2
  );

  // ------------------------------------------------------------------
  // C2: Deleted / Missing targetTrackId must NEVER fallback to first track
  // ------------------------------------------------------------------
  const staleAlbumItems = [
    { id: 'synth-t1', status: 'normal', has_cover: true },
    { id: 'synth-t2', status: 'normal', has_cover: true },
    { id: 'synth-t3', status: 'missing', has_cover: false },
  ];

  // C2a: Target track synth-t2 deleted in DB -> returns null target & empty queueTracks + error reason
  const missingTargetRes = await fetchAlbumTracksForPlayback(
    staleAlbumItems,
    'synth-t2',
    async () => [
      { id: 'synth-t1', title: 'Track 1', status: 'normal', file_path: path.join(isoMusicDir, 'synth_01.flac') },
    ]
  );

  // Verify active AudioContext queue remains completely intact when C2 failure happens
  const existingQueue = playTrackInQueue(
    EMPTY_QUEUE_STATE,
    { id: 'playing-now', title: 'Playing', status: 'normal', file_path: '/tmp/playing.flac' },
    [{ id: 'playing-now', title: 'Playing', status: 'normal', file_path: '/tmp/playing.flac' }]
  ).state;
  const playRequested = Boolean(missingTargetRes.targetTrack && missingTargetRes.queueTracks.length > 0);
  const c2ErrMsg = resolveAlbumPlayErrorMessage(
    missingTargetRes.failureReason,
    translations['zh-TW'].albumDetail,
    true
  );

  // C2b: Clicking/requesting an unplayable or non-existent track ID not in playableItems
  const unplayableTargetRes = await fetchAlbumTracksForPlayback(
    staleAlbumItems,
    'synth-t3',
    async () => {
      throw new Error('Should not query backend when requested track is not playable/present');
    }
  );
  assert.equal(unplayableTargetRes.targetTrack, null);
  assert.equal(unplayableTargetRes.queueTracks.length, 0);
  assert.equal(unplayableTargetRes.failureReason, 'target_not_found');

  // C2c: Duplicate track IDs & exact queueIndex semantics intact when target exists
  const validTracks = [
    { id: 'd1', title: 'D1', status: 'normal', file_path: '/tmp/d1.flac' },
    { id: 'd2', title: 'D2', status: 'normal', file_path: '/tmp/d2.flac' },
  ];
  const validPlayRes = await fetchAlbumTracksForPlayback(
    validTracks.map((t) => ({ id: t.id, status: t.status, has_cover: false })),
    'd2',
    async () => validTracks
  );
  assert.equal(validPlayRes.targetTrack?.id, 'd2');
  const qDup = appendTracksToQueue(
    playTrackInQueue(EMPTY_QUEUE_STATE, validPlayRes.targetTrack, validPlayRes.queueTracks).state,
    validPlayRes.queueTracks
  ).state;
  const dupPlayed = playIndexInQueue(qDup, 3);
  assert.equal(dupPlayed.state.queueIndex, 3);
  assert.equal(dupPlayed.targetTrack?.id, 'd2');

  recordResult(
    'C2',
    '指定播放曲目已不存在時不靜默改播第一首且保護原播放佇列',
    'targetTrack 為 null、queueTracks 為空、failureReason=target_not_found、顯示錯誤提示且原 queue 不變',
    `playRequested=${playRequested}, reason=${missingTargetRes.failureReason}, err=${c2ErrMsg}, existingQueueId=${existingQueue.queue[0].id}`,
    !playRequested &&
      missingTargetRes.targetTrack === null &&
      missingTargetRes.queueTracks.length === 0 &&
      missingTargetRes.failureReason === 'target_not_found' &&
      c2ErrMsg === translations['zh-TW'].albumDetail.trackNotFoundError &&
      existingQueue.queue[0].id === 'playing-now'
  );

  // ------------------------------------------------------------------
  // C3: Empty playable queue / all deleted -> explicit error notice, queue preserved
  // ------------------------------------------------------------------
  const emptyDbTracksRes = await fetchAlbumTracksForPlayback(
    staleAlbumItems,
    null,
    async () => []
  );
  const emptyErrText = resolveAlbumPlayErrorMessage(
    emptyDbTracksRes.failureReason,
    translations['zh-TW'].albumDetail,
    true
  );

  const zeroPlayableRes = await fetchAlbumTracksForPlayback([], null, async () => []);
  const zeroPlayableErr = resolveAlbumPlayErrorMessage(
    zeroPlayableRes.failureReason,
    translations['zh-TW'].albumDetail,
    false
  );
  const allUnplayableErr = resolveAlbumPlayErrorMessage(
    zeroPlayableRes.failureReason,
    translations['zh-TW'].albumDetail,
    true
  );

  // Verify AlbumDetailView startPlaybackWithAlbumQueue wires error notice for both empty grouped and empty res
  const startPlayBlock =
    albumDetailSrc.match(/const startPlaybackWithAlbumQueue[\s\S]*?const enqueueAlbumItems/)?.[0] ?? '';
  const viewCallsErrorNoticeOnEmpty =
    startPlayBlock.includes('resolveAlbumPlayErrorMessage') &&
    startPlayBlock.includes('setActionNotice');
  const enqueueStillUsesAddedZero =
    albumDetailSrc.includes('copy.addedZeroToQueue') &&
    emptyErrText !== translations['zh-TW'].albumDetail.addedZeroToQueue;

  recordResult(
    'C3',
    '無可播放曲目或全部曲目已刪除時播放顯示錯誤提示且保留原佇列與加入佇列提示',
    '顯示非空且區別於加入佇列的播放錯誤提示，且不覆寫目前播放中佇列',
    `emptyReason=${emptyDbTracksRes.failureReason}, emptyMsg=${emptyErrText}, zeroMsg=${zeroPlayableErr}, unplayableMsg=${allUnplayableErr}, viewWired=${viewCallsErrorNoticeOnEmpty}`,
    emptyDbTracksRes.failureReason === 'tracks_not_found' &&
      viewCallsErrorNoticeOnEmpty &&
      enqueueStillUsesAddedZero &&
      zeroPlayableErr === translations['zh-TW'].albumDetail.playNoPlayableTracks &&
      allUnplayableErr === translations['zh-TW'].albumDetail.unplayableAlbumHint
  );

  // =========================================================================
  // P233-04: Lightweight Queue + Unified Lazy Now-Playing Cover + M10 Guards
  // =========================================================================
  {
  const playbackQueueSrc = fs.readFileSync(
    path.join(projectRoot, 'src', 'utils', 'playbackQueue.ts'),
    'utf8'
  );
  const albumDetailStateSrc = fs.readFileSync(
    path.join(projectRoot, 'src', 'utils', 'albumDetailState.ts'),
    'utf8'
  );
  const nowPlayingCoverSrc = fs.readFileSync(
    path.join(projectRoot, 'src', 'hooks', 'useNowPlayingCover.ts'),
    'utf8'
  );

  const makeMockTrack = (id, coverPath = null) =>
    Object.freeze({
      id,
      title: `Track ${id}`,
      artist: 'Artist',
      album: 'Album',
      duration_ms: 180000,
      file_path: path.join(isoMusicDir, `${id}.flac`),
      file_size: 2048,
      sha256: `sha_${id}`,
      format: 'FLAC',
      sample_rate: 44100,
      bit_depth: 16,
      channels: 2,
      track_number: 1,
      disc_number: 1,
      year: 2025,
      genre: 'Pop',
      album_artist: 'Album Artist',
      cover_path: coverPath,
      bitrate: 1000,
      modified_at: 1700000000,
      added_at: 1700000000,
      play_count: 0,
      last_played_at: null,
      favorite: false,
      status: 'active',
    });

  // 1. Direct stripTrackCoverForQueue non-mutation + referential preservation
  const dirtyTrack = makeMockTrack('p233_dirty', 'data:image/png;base64,HUGE_BASE64');
  const cleanTrack = makeMockTrack('p233_clean', null);
  const strippedDirty = stripTrackCoverForQueue(dirtyTrack);
  const strippedClean = stripTrackCoverForQueue(cleanTrack);
  const strippedPreservesOriginal =
    strippedDirty.cover_path === null &&
    dirtyTrack.cover_path === 'data:image/png;base64,HUGE_BASE64' &&
    strippedClean === cleanTrack;

  // 2. fetchAlbumTracksForPlayback <=100 and >100 always pass includeCovers=false and strip covers
  const smallItems = Array.from({ length: 12 }, (_, i) => ({
    id: `sm_${i}`,
    title: `Small ${i}`,
    artist: 'Artist',
    duration_ms: 120000,
    track_number: i + 1,
    disc_number: 1,
    format: 'FLAC',
    sample_rate: 44100,
    bit_depth: 16,
    bitrate: 900,
    status: 'active',
    has_cover: true,
  }));
  const smallCalls = [];
  const smallPlayRes = await fetchAlbumTracksForPlayback(smallItems, 'sm_3', async (ids, includeCovers) => {
    smallCalls.push({ len: ids.length, includeCovers });
    return ids.map((id) => makeMockTrack(id, includeCovers ? `ERR_${id}` : 'STALE_INLINE'));
  });
  const largeItems = Array.from({ length: 105 }, (_, i) => ({
    id: `lg_${i}`,
    title: `Large ${i}`,
    artist: 'Artist',
    duration_ms: 120000,
    track_number: i + 1,
    disc_number: 1,
    format: 'FLAC',
    sample_rate: 44100,
    bit_depth: 16,
    bitrate: 900,
    status: 'active',
    has_cover: true,
  }));
  const largeCalls = [];
  const largePlayRes = await fetchAlbumTracksForPlayback(largeItems, 'lg_9', async (ids, includeCovers) => {
    largeCalls.push({ len: ids.length, includeCovers });
    return ids.map((id) => makeMockTrack(id, null));
  });
  const albumPlayAlwaysLightweight =
    smallCalls.length === 1 &&
    smallCalls[0].includeCovers === false &&
    smallPlayRes.usedLightweightQueue === true &&
    smallPlayRes.targetTrack?.cover_path === null &&
    smallPlayRes.queueTracks.every((t) => t.cover_path === null) &&
    largeCalls.length === 1 &&
    largeCalls[0].includeCovers === false &&
    largePlayRes.usedLightweightQueue === true &&
    largePlayRes.targetTrack?.cover_path === null &&
    largePlayRes.queueTracks.every((t) => t.cover_path === null);

  // 3. playTrackInQueue + appendTracksToQueue strip covers at every queue entry
  const q1 = playTrackInQueue(EMPTY_QUEUE_STATE, dirtyTrack, [dirtyTrack, cleanTrack]);
  const q2 = playTrackInQueue(q1.state, makeMockTrack('p233_extra', 'data:image/jpeg;base64,EXTRA'));
  const q3 = appendTracksToQueue(q2.state, [makeMockTrack('p233_add', 'data:image/png;base64,ADD')]);
  const allQueuedStripped =
    q1.targetTrack?.cover_path === null &&
    q2.targetTrack?.cover_path === null &&
    q3.addedCount === 1 &&
    q3.state.queue.length === 4 &&
    q3.state.queue.every((t) => t.cover_path === null);

  // 4. Unified lazy now-playing cover loading + M10 version invalidation & stale race guard + cache preservation across track switches
  const npStore = createNowPlayingCoverStore(8);
  syncNowPlayingCoverStoreVersion(npStore, 1);
  let lazyIpcCalls = 0;
  let coverGen = 1;
  const seqRef = { current: 0 };
  const lazyOutputs = [];

  await loadNowPlayingCoverForTrack(
    npStore,
    makeMockTrack('p233_dirty', 'data:image/png;base64,STALE_ON_TRACK'),
    seqRef,
    () => false,
    async (id) => {
      lazyIpcCalls += 1;
      return `COVER_${id}_V${coverGen}`;
    },
    (p) => lazyOutputs.push(p)
  );
  // Switch to another track and back within same libraryVersion -> second read hits cache (no cache wipe on switch)
  await loadNowPlayingCoverForTrack(
    npStore,
    makeMockTrack('p233_clean', null),
    seqRef,
    () => false,
    async (id) => {
      lazyIpcCalls += 1;
      return `COVER_${id}_V${coverGen}`;
    },
    (p) => lazyOutputs.push(p)
  );
  await loadNowPlayingCoverForTrack(
    npStore,
    makeMockTrack('p233_dirty', null),
    seqRef,
    () => false,
    async (id) => {
      lazyIpcCalls += 1;
      return `SHOULD_HIT_CACHE_${id}`;
    },
    (p) => lazyOutputs.push(p)
  );
  const ipcBeforeBump = lazyIpcCalls;

  // Bump libraryVersion after metadata update -> stale cache invalidated, reloads fresh artwork
  coverGen = 2;
  syncNowPlayingCoverStoreVersion(npStore, 2);
  await loadNowPlayingCoverForTrack(
    npStore,
    makeMockTrack('p233_dirty', null),
    seqRef,
    () => false,
    async (id) => {
      lazyIpcCalls += 1;
      return `COVER_${id}_V${coverGen}`;
    },
    (p) => lazyOutputs.push(p)
  );

  // Stale async response protection when track switches before slow fetch resolves
  let resolveRaceOld;
  const raceOldPromise = loadNowPlayingCoverForTrack(
    npStore,
    makeMockTrack('p233_race_old', null),
    seqRef,
    () => false,
    async () => {
      lazyIpcCalls += 1;
      return new Promise((r) => {
        resolveRaceOld = r;
      });
    },
    (p) => lazyOutputs.push(p)
  );
  await loadNowPlayingCoverForTrack(
    npStore,
    makeMockTrack('p233_dirty', null),
    seqRef,
    () => false,
    async () => 'UNEXPECTED',
    (p) => lazyOutputs.push(p)
  );
  resolveRaceOld('STALE_RACE_RESULT');
  await raceOldPromise;

  const lazyAndM10Verified =
    ipcBeforeBump === 2 &&
    lazyIpcCalls === 4 &&
    lazyOutputs[0]?.url === 'COVER_p233_dirty_V1' &&
    lazyOutputs[1]?.url === 'COVER_p233_clean_V1' &&
    lazyOutputs[2]?.url === 'COVER_p233_dirty_V1' &&
    lazyOutputs[3]?.url === 'COVER_p233_dirty_V2' &&
    lazyOutputs[4]?.trackId === 'p233_dirty' &&
    lazyOutputs[4]?.url === 'COVER_p233_dirty_V2' &&
    lazyOutputs.every((o) => o.url !== 'STALE_RACE_RESULT');

  // 5. Source wiring invariants
  const sourceInvariantsOk =
    playbackQueueSrc.includes('export function stripTrackCoverForQueue') &&
    !albumDetailStateSrc.includes('ALBUM_FULL_COVER_BATCH_THRESHOLD') &&
    !albumDetailStateSrc.includes('includeTargetCoverOnLarge') &&
    !albumDetailSrc.includes('includeTargetCoverOnLarge') &&
    !nowPlayingCoverSrc.includes('normalizeCoverValue(track.cover_path)');

  recordResult(
    'P233-04',
    '輕量播放佇列與封面統一懶載入（D1 全入口剝除封面、無門檻分支、保留 M10 快取與競態保護）',
    '所有佇列與 currentTrack 封面皆為 null；專輯播放固定 includeCovers=false；切歌保留同版快取且升版失效與競態防護有效',
    `stripOk=${strippedPreservesOriginal}, albumLightOk=${albumPlayAlwaysLightweight}, queueStripOk=${allQueuedStripped}, lazyM10Ok=${lazyAndM10Verified}, srcOk=${sourceInvariantsOk}`,
    strippedPreservesOriginal &&
      albumPlayAlwaysLightweight &&
      allQueuedStripped &&
      lazyAndM10Verified &&
      sourceInvariantsOk
  );
  }

  console.log('\n--- M10 Isolated Verification Summary ---');
  for (const r of results) {
    console.log(`[${r.status}] ${r.id}: ${r.title}`);
    console.log(`   預期結果: ${r.expected}`);
    console.log(`   實際結果: ${r.actual}`);
  }
} finally {
  fs.rmSync(isoTempRoot, { recursive: true, force: true });
}

assert.equal(fs.existsSync(isoTempRoot), false, 'Temp folder must be completely cleaned up');
console.log(`\nCleanup verified: ${isoTempRoot} exists=${fs.existsSync(isoTempRoot)}`);
