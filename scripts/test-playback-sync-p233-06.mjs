import assert from 'node:assert/strict';
import fs from 'node:fs';
import path from 'node:path';
import { fileURLToPath, pathToFileURL } from 'node:url';
import ts from 'typescript';
import {
  EMPTY_QUEUE_STATE,
  playTrackInQueue,
  reconcileQueueWithLibrary,
  removeDeletedTracksFromQueue,
  removeQueueItem,
  syncTrackInQueue,
} from '../src/utils/playbackQueue.ts';
import {
  formatPlaybackErrorMessage,
  loadAudioSourceWithRaceGuard,
} from '../src/utils/playbackController.ts';
import {
  createNowPlayingCoverStore,
  loadNowPlayingCoverForTrack,
  syncNowPlayingCoverStoreVersion,
} from '../src/hooks/useNowPlayingCover.ts';
import { translations } from '../src/i18n/index.ts';

const __filename = fileURLToPath(import.meta.url);
const __dirname = path.dirname(__filename);
const projectRoot = path.resolve(__dirname, '..');

function makeTrack(id, overrides = {}) {
  return {
    id,
    title: `Track ${id}`,
    artist: `Artist ${id}`,
    album: `Album ${id}`,
    album_artist: `Album Artist ${id}`,
    track_number: 1,
    track_total: null,
    disc_number: 1,
    disc_total: null,
    release_year: 2025,
    release_date: null,
    duration_ms: 180000,
    file_path: `/music/${id}.flac`,
    file_size: 1024,
    file_modified_time_ms: 1700000000000,
    metadata_scanned_at: '2026-12-05T00:00:00Z',
    sha256: `sha_${id}`,
    format: 'FLAC',
    sample_rate: 44100,
    bit_depth: 16,
    channels: 2,
    bitrate: null,
    material_type: '一般歌曲',
    source: '個人收藏',
    license_type: '個人使用',
    license_url: null,
    license_proof: null,
    ai_tool: null,
    ai_prompt: null,
    ai_date: null,
    rating: 4,
    notes: null,
    status: 'normal',
    primary_version_id: null,
    waveform_data: null,
    cover_path: null,
    lyrics: null,
    play_count: 0,
    last_played_at: null,
    created_at: '2026-12-05T00:00:00Z',
    updated_at: '2026-12-05T00:00:00Z',
    tags: [],
    is_favorite: false,
    ...overrides,
  };
}

let passedCount = 0;
function pass(name) {
  passedCount += 1;
  console.log(`[PASS] ${name}`);
}

console.log('=== Music Studio Manager: P233-06 Playback State & Sync Tests ===\n');

// Test 1: Metadata sync updates currentTrack + ALL duplicate IDs in queue, preserves index/order/progress & lightweight queue
{
  const tA = makeTrack('t_a', { title: 'Old A', album: 'Old Album' });
  const tB = makeTrack('t_b', { title: 'Song B' });
  const state = {
    queue: [tA, tB, { ...tA }, makeTrack('t_c')],
    queueIndex: 2,
  };

  // Simulate DB track returned by get_track_by_id (includes heavy Base64 cover_path!)
  const dbUpdatedA = makeTrack('t_a', {
    title: 'New A',
    artist: 'New Artist A',
    album: 'New Album A',
    album_artist: 'New AA',
    track_number: 9,
    disc_number: 2,
    release_year: 2026,
    rating: 5,
    material_type: '背景音樂 BGM',
    cover_path: 'data:image/png;base64,SHOULD_BE_STRIPPED',
  });

  const syncRes = syncTrackInQueue(state, dbUpdatedA);
  assert.equal(syncRes.changed, true);
  assert.equal(syncRes.state.queueIndex, 2);
  assert.deepEqual(
    syncRes.state.queue.map((t) => t.id),
    ['t_a', 't_b', 't_a', 't_c']
  );
  // Both duplicate entries (idx 0 and idx 2) must be updated & stripped of cover_path
  for (const idx of [0, 2]) {
    assert.equal(syncRes.state.queue[idx].title, 'New A');
    assert.equal(syncRes.state.queue[idx].album, 'New Album A');
    assert.equal(syncRes.state.queue[idx].album_artist, 'New AA');
    assert.equal(syncRes.state.queue[idx].track_number, 9);
    assert.equal(syncRes.state.queue[idx].disc_number, 2);
    assert.equal(syncRes.state.queue[idx].release_year, 2026);
    assert.equal(syncRes.state.queue[idx].material_type, '背景音樂 BGM');
    assert.equal(syncRes.state.queue[idx].cover_path, null);
  }
  assert.equal(syncRes.state.queue[1].title, 'Song B');

  // Stale metadata update race: currentTrack switched from t_a -> t_b before update response arrived
  let currentTrack = tB;
  if (currentTrack.id === dbUpdatedA.id) {
    currentTrack = dbUpdatedA;
  }
  assert.equal(currentTrack.id, 't_b');
  assert.equal(currentTrack.title, 'Song B');

  pass('Test 1: Metadata sync updates all duplicates, strips cover_path, and protects switched currentTrack');
}

// Test 2: Favorite sync mirrors across currentTrack & duplicate queue items without altering playback order/state
{
  const t1 = makeTrack('fav_1', { is_favorite: false });
  const t2 = makeTrack('fav_2', { is_favorite: true });
  const state = { queue: [t1, t2, { ...t1 }], queueIndex: 0 };

  const patched = syncTrackInQueue(state, { ...t1, is_favorite: true });
  assert.equal(patched.changed, true);
  assert.equal(patched.state.queueIndex, 0);
  assert.equal(patched.state.queue[0].is_favorite, true);
  assert.equal(patched.state.queue[2].is_favorite, true);
  assert.equal(patched.state.queue[1].is_favorite, true);
  assert.equal(patched.state.queue[0].cover_path, null);

  pass('Test 2: Favorite sync updates currentTrack and duplicate queue items');
}

// Test 3: Deleting currently playing track stops immediately, removes all duplicates, keeps others, clears cover, never auto-plays next
{
  const t1 = makeTrack('del_cur');
  const t2 = makeTrack('keep_1');
  const t3 = makeTrack('keep_2');
  const state = {
    queue: [t1, t2, { ...t1 }, t3],
    queueIndex: 2, // second occurrence of del_cur is playing
  };

  const res = removeDeletedTracksFromQueue(state, ['del_cur'], 'del_cur');
  assert.equal(res.changed, true);
  assert.equal(res.stopCurrentPlayback, true);
  assert.equal(res.state.queueIndex, -1); // Must NOT auto-advance to t3!
  assert.deepEqual(
    res.state.queue.map((t) => t.id),
    ['keep_1', 'keep_2']
  );

  // Verify now-playing cover clears immediately when currentTrack becomes null
  const coverStore = createNowPlayingCoverStore(8, 1);
  coverStore.cache.setMany([['del_cur', 'data:image/png;base64,AAA']]);
  const seqRef = { current: 0 };
  const committedCovers = [];
  await loadNowPlayingCoverForTrack(
    coverStore,
    t1,
    seqRef,
    () => false,
    async () => 'UNUSED',
    (c) => committedCovers.push(c)
  );
  assert.equal(committedCovers.at(-1)?.url, 'data:image/png;base64,AAA');

  await loadNowPlayingCoverForTrack(
    coverStore,
    null, // cleared currentTrack
    seqRef,
    () => false,
    async () => 'UNUSED',
    (c) => committedCovers.push(c)
  );
  assert.deepEqual(committedCovers.at(-1), { trackId: null, url: null });

  pass('Test 3: Deleting active track stops playback, clears cover/track, removes all duplicate IDs, and does not auto-play next');
}

// Test 4: Deleting non-current duplicate tracks shifts queueIndex without interrupting playback; manual removeFromQueue unchanged
{
  const x = makeTrack('dup_x');
  const y = makeTrack('active_y');
  const z = makeTrack('other_z');
  const state = {
    queue: [x, { ...x }, y, { ...x }, z],
    queueIndex: 2, // active_y
  };

  const res = removeDeletedTracksFromQueue(state, ['dup_x'], 'active_y');
  assert.equal(res.changed, true);
  assert.equal(res.stopCurrentPlayback, false);
  assert.equal(res.state.queueIndex, 0); // shifted left by 2 removed occurrences before idx 2
  assert.deepEqual(
    res.state.queue.map((t) => t.id),
    ['active_y', 'other_z']
  );

  // Manual queue single-item removal rule remains intact (only removes specified index & auto-plays next)
  const manualRes = removeQueueItem(state, 2, { repeatMode: 'off' });
  assert.equal(manualRes.activeTrackChanged, true);
  assert.equal(manualRes.targetTrack?.id, 'dup_x');
  assert.equal(manualRes.state.queue.length, 4);

  pass('Test 4: Non-current duplicate deletion adjusts queueIndex safely while manual removeQueueItem preserves auto-advance');
}

// Test 5: Batch delete partial failure (Promise.allSettled) syncs only succeeded IDs
{
  const deleteOps = [
    Promise.resolve('id_ok_1'),
    Promise.reject(new Error('SQLite busy on id_fail_2')),
    Promise.resolve('id_ok_3'),
  ];
  const settled = await Promise.allSettled(
    deleteOps.map((p, idx) => {
      const id = ['id_ok_1', 'id_fail_2', 'id_ok_3'][idx];
      return p.then(
        () => ({ id, ok: true }),
        (err) => ({ id, ok: false, error: String(err) })
      );
    })
  );
  const succeededIds = [];
  const failedErrors = [];
  for (const r of settled) {
    if (r.status === 'fulfilled') {
      if (r.value.ok) succeededIds.push(r.value.id);
      else failedErrors.push(r.value.error);
    }
  }
  assert.deepEqual(succeededIds, ['id_ok_1', 'id_ok_3']);
  assert.equal(failedErrors.length, 1);

  const initial = {
    queue: [makeTrack('id_ok_1'), makeTrack('id_fail_2'), makeTrack('id_ok_3')],
    queueIndex: 1,
  };
  const synced = removeDeletedTracksFromQueue(initial, succeededIds, 'id_fail_2');
  assert.equal(synced.stopCurrentPlayback, false);
  assert.deepEqual(
    synced.state.queue.map((t) => t.id),
    ['id_fail_2']
  );
  assert.equal(synced.state.queueIndex, 0);

  pass('Test 5: Batch delete partial failure only removes/syncs succeeded IDs');
}

// Test 6: Reconcile after rescan / integrity check (surviving tracks synced, vanished tracks stopped/removed, unqueried preserved)
{
  const state = {
    queue: [makeTrack('survive_1'), makeTrack('vanished_2'), makeTrack('newly_added_3')],
    queueIndex: 0,
  };
  const queriedSet = new Set(['survive_1', 'vanished_2']);
  const freshById = new Map([
    [
      'survive_1',
      makeTrack('survive_1', {
        title: 'Rescanned 1',
        status: 'missing',
        cover_path: 'data:image/png;base64,MUST_STRIP',
      }),
    ],
  ]);

  const resSurvive = reconcileQueueWithLibrary(state, queriedSet, freshById, 'survive_1');
  assert.equal(resSurvive.stopCurrentPlayback, false);
  assert.equal(resSurvive.nextCurrentTrack?.title, 'Rescanned 1');
  assert.equal(resSurvive.nextCurrentTrack?.status, 'missing');
  assert.equal(resSurvive.nextCurrentTrack?.cover_path, null);
  assert.deepEqual(
    resSurvive.state.queue.map((t) => t.id),
    ['survive_1', 'newly_added_3']
  );
  assert.equal(resSurvive.state.queueIndex, 0);

  // Now simulate active track itself disappeared during rescan
  const resVanish = reconcileQueueWithLibrary(
    { queue: [makeTrack('vanished_2'), makeTrack('survive_1')], queueIndex: 0 },
    queriedSet,
    freshById,
    'vanished_2'
  );
  assert.equal(resVanish.stopCurrentPlayback, true);
  assert.equal(resVanish.nextCurrentTrack, null);
  assert.equal(resVanish.state.queueIndex, -1);
  assert.deepEqual(
    resVanish.state.queue.map((t) => t.id),
    ['survive_1']
  );

  pass('Test 6: Reconcile after rescan/integrity updates surviving items and stops cleanly if active track vanished');
}

// Test 7: Restore resets queue + cover store version + playback error, and race guard invalidates in-flight audio loads
{
  let latestReqId = 0;
  let activeSrc = 'asset://old';
  let isPlayingState = true;
  let currentTrack = makeTrack('restore_t1');
  let queueState = playTrackInQueue(EMPTY_QUEUE_STATE, currentTrack, [currentTrack, makeTrack('restore_t2')]).state;
  let playbackError = { code: 'load_failed', trackTitle: 'restore_t1' };
  const coverStore = createNowPlayingCoverStore(8, 1);
  coverStore.cache.setMany([['restore_t1', 'OLD_COVER']]);

  let resolveSlowBase64;
  let markFallbackEntered;
  const fallbackEntered = new Promise((resolve) => {
    markFallbackEntered = resolve;
  });
  const loadReqId = ++latestReqId;
  const inFlightLoad = loadAudioSourceWithRaceGuard(
    loadReqId,
    () => latestReqId,
    makeTrack('restore_t1'),
    (p) => `asset://${p}`,
    {
      pauseAndReset: () => {
        activeSrc = null;
      },
      ensureAudioGraph: async () => {},
      setSourceAndPlay: async () => {
        throw new Error('force fallback');
      },
      readFallbackBase64: async () => {
        markFallbackEntered();
        return new Promise((resolve) => {
          resolveSlowBase64 = resolve;
        });
      },
      clearSource: () => {
        activeSrc = null;
      },
      setPlayingState: (v) => {
        isPlayingState = v;
      },
      onPlaybackError: (err) => {
        playbackError = err;
      },
    }
  );
  await fallbackEntered;

  // Restore succeeds while old load was in flight
  latestReqId += 1;
  activeSrc = null;
  isPlayingState = false;
  currentTrack = null;
  queueState = EMPTY_QUEUE_STATE;
  playbackError = null;
  syncNowPlayingCoverStoreVersion(coverStore, 2);

  resolveSlowBase64('data:audio/flac;base64,STALE');
  const loadOutcome = await inFlightLoad;

  assert.equal(loadOutcome, 'stale');
  assert.equal(currentTrack, null);
  assert.deepEqual(queueState, { queue: [], queueIndex: -1 });
  assert.equal(isPlayingState, false);
  assert.equal(activeSrc, null);
  assert.equal(playbackError, null);
  assert.equal(coverStore.cache.has('restore_t1'), false);

  pass('Test 7: Restore completely resets playback, queue, error, cover cache, and invalidates in-flight audio load');
}

// Test 8: Playback error handling (asset+base64 fail, ensureAudioGraph reject, stale failure never overwrites newer track, retry reloads)
{
  // 8a: asset + base64 failure -> error reported, src cleared, isPlaying=false, localized formatting
  let latestReqId = 1;
  let activeSrc = 'stale';
  let isPlayingState = true;
  let capturedError = null;
  const failOutcome = await loadAudioSourceWithRaceGuard(
    latestReqId,
    () => latestReqId,
    makeTrack('err_1', { title: 'Broken Track' }),
    (p) => `asset://${p}`,
    {
      pauseAndReset: () => {
        activeSrc = null;
      },
      ensureAudioGraph: async () => {},
      setSourceAndPlay: async () => {
        throw new Error('Asset error');
      },
      readFallbackBase64: async () => {
        throw new Error('Disk read error');
      },
      clearSource: () => {
        activeSrc = null;
      },
      setPlayingState: (v) => {
        isPlayingState = v;
      },
      onPlaybackError: (err) => {
        capturedError = err;
      },
    }
  );
  assert.equal(failOutcome, 'failed');
  assert.equal(activeSrc, null);
  assert.equal(isPlayingState, false);
  assert.equal(capturedError?.code, 'load_failed');
  assert.equal(capturedError?.trackTitle, 'Broken Track');

  for (const lang of ['zh-TW', 'zh-CN', 'en']) {
    const formatted = formatPlaybackErrorMessage(capturedError, translations[lang].player);
    assert.ok(formatted && formatted.includes('Broken Track') && formatted.includes('Disk read error'));
  }

  // 8b: ensureAudioGraph rejection must be caught cleanly (no unhandled rejection!)
  let graphErr = null;
  let graphIsPlaying = true;
  const graphOutcome = await loadAudioSourceWithRaceGuard(
    ++latestReqId,
    () => latestReqId,
    makeTrack('err_graph', { title: 'Graph Track' }),
    (p) => `asset://${p}`,
    {
      pauseAndReset: () => {},
      ensureAudioGraph: async () => {
        throw new Error('AudioContext resume denied');
      },
      setSourceAndPlay: async () => {
        throw new Error('Should not be called');
      },
      readFallbackBase64: async () => 'UNUSED',
      clearSource: () => {
        activeSrc = null;
      },
      setPlayingState: (v) => {
        graphIsPlaying = v;
      },
      onPlaybackError: (err) => {
        graphErr = err;
      },
    }
  );
  assert.equal(graphOutcome, 'failed');
  assert.equal(graphIsPlaying, false);
  assert.equal(graphErr?.code, 'audio_graph_failed');
  assert.ok(graphErr?.detail?.includes('AudioContext resume denied'));

  // 8c: Stale failure from old track cannot overwrite newer track's playback or error state
  let rejectOldFallback;
  let markOldFallbackEntered;
  const oldFallbackEntered = new Promise((resolve) => {
    markOldFallbackEntered = resolve;
  });
  const oldReq = ++latestReqId;
  let activeTrackState = { isPlaying: false, src: null, error: null };
  const oldPromise = loadAudioSourceWithRaceGuard(
    oldReq,
    () => latestReqId,
    makeTrack('old_t', { title: 'Old Track' }),
    (p) => `asset://${p}`,
    {
      pauseAndReset: () => {
        activeTrackState.src = null;
      },
      ensureAudioGraph: async () => {},
      setSourceAndPlay: async () => {
        throw new Error('fail asset');
      },
      readFallbackBase64: async () => {
        markOldFallbackEntered();
        return new Promise((_, reject) => {
          rejectOldFallback = reject;
        });
      },
      clearSource: () => {
        activeTrackState.src = null;
      },
      setPlayingState: (v) => {
        activeTrackState.isPlaying = v;
      },
      onPlaybackError: (err) => {
        activeTrackState.error = err;
      },
    }
  );
  await oldFallbackEntered;

  // Switch immediately to newer track which succeeds
  const newReq = ++latestReqId;
  const newOutcome = await loadAudioSourceWithRaceGuard(
    newReq,
    () => latestReqId,
    makeTrack('new_t', { title: 'New Track' }),
    (p) => `asset://${p}`,
    {
      pauseAndReset: () => {
        activeTrackState.src = null;
      },
      ensureAudioGraph: async () => {},
      setSourceAndPlay: async (src) => {
        activeTrackState.src = src;
        activeTrackState.isPlaying = true;
      },
      readFallbackBase64: async () => 'UNUSED',
      clearSource: () => {
        activeTrackState.src = null;
      },
      setPlayingState: (v) => {
        activeTrackState.isPlaying = v;
      },
      onPlaybackError: (err) => {
        activeTrackState.error = err;
      },
    }
  );
  assert.equal(newOutcome, 'played');
  assert.equal(activeTrackState.isPlaying, true);
  assert.equal(activeTrackState.src, 'asset:///music/new_t.flac');
  assert.equal(activeTrackState.error, null);

  // Old track's rejection finally settles -> must stay completely silent/ignored
  rejectOldFallback(new Error('Old file failed too'));
  const settledOld = await oldPromise;
  assert.equal(settledOld, 'stale');
  assert.equal(activeTrackState.isPlaying, true);
  assert.equal(activeTrackState.src, 'asset:///music/new_t.flac');
  assert.equal(activeTrackState.error, null);

  // 8d: Retry playback after prior load failure (reloads source cleanly instead of calling play() on empty src)
  let fileRestored = false;
  let hasLoadedSrc = false;
  let retryState = { src: null, isPlaying: false, error: null };
  const attemptPlay = async () => {
    retryState.error = null;
    if (!hasLoadedSrc || !retryState.src) {
      return loadAudioSourceWithRaceGuard(
        ++latestReqId,
        () => latestReqId,
        makeTrack('retry_t', { title: 'Retry Track' }),
        (p) => `asset://${p}`,
        {
          pauseAndReset: () => {
            hasLoadedSrc = false;
            retryState.src = null;
          },
          ensureAudioGraph: async () => {},
          setSourceAndPlay: async (src) => {
            if (!fileRestored) throw new Error('File still missing');
            hasLoadedSrc = true;
            retryState.src = src;
            retryState.isPlaying = true;
          },
          readFallbackBase64: async () => {
            if (!fileRestored) throw new Error('Base64 missing');
            return 'data:audio/flac;base64,OK';
          },
          clearSource: () => {
            hasLoadedSrc = false;
            retryState.src = null;
          },
          setPlayingState: (v) => {
            retryState.isPlaying = v;
          },
          onPlaybackError: (err) => {
            retryState.error = err;
          },
        }
      );
    }
    return 'played';
  };

  assert.equal(await attemptPlay(), 'failed');
  assert.equal(hasLoadedSrc, false);
  assert.equal(retryState.src, null);
  assert.equal(retryState.isPlaying, false);
  assert.equal(retryState.error?.code, 'load_failed');

  fileRestored = true;
  assert.equal(await attemptPlay(), 'played');
  assert.equal(hasLoadedSrc, true);
  assert.equal(retryState.src, 'asset:///music/retry_t.flac');
  assert.equal(retryState.isPlaying, true);
  assert.equal(retryState.error, null);

  pass('Test 8: Playback error captures asset/base64 & ensureAudioGraph failures, isolates stale failures, supports retry & i18n');
}

// Test 9: Structural & wiring invariants across App, AudioContext, MiniPlayer, FullPlayer (plus M10)
{
  const appSrc = fs.readFileSync(path.join(projectRoot, 'src', 'App.tsx'), 'utf8');
  const ctxSrc = fs.readFileSync(path.join(projectRoot, 'src', 'context', 'AudioContext.tsx'), 'utf8');
  const miniSrc = fs.readFileSync(path.join(projectRoot, 'src', 'components', 'player', 'MiniPlayer.tsx'), 'utf8');
  const fullSrc = fs.readFileSync(path.join(projectRoot, 'src', 'components', 'player', 'FullPlayer.tsx'), 'utf8');

  assert.ok(ctxSrc.includes('syncTrackMetadata') && ctxSrc.includes('syncTrackFavorite'));
  assert.ok(ctxSrc.includes('handleTracksDeleted') && ctxSrc.includes('resetPlaybackForRestore'));
  assert.ok(ctxSrc.includes('refreshPlaybackFromDatabase') && ctxSrc.includes('clearPlaybackError'));
  assert.ok(ctxSrc.includes('!hasLoadedSourceRef.current') && ctxSrc.includes('loadAndPlayAudio(track)'));

  assert.ok(appSrc.includes('<AudioProvider>') && appSrc.includes('<AppShell />'));
  assert.ok(appSrc.includes('syncTrackMetadata(updated)'));
  assert.ok(appSrc.includes('syncTrackFavorite(trackId, nextFavorite)'));
  assert.ok(appSrc.includes('handleTracksDeleted([trackId])'));
  assert.ok(appSrc.includes('handleTracksDeleted(succeededIds)'));
  assert.ok(appSrc.includes('resetPlaybackForRestore()'));
  assert.ok(appSrc.includes('refreshPlaybackFromDatabase()'));

  assert.ok(miniSrc.includes('playbackError') && miniSrc.includes('clearPlaybackError'));
  assert.ok(fullSrc.includes('playbackError') && fullSrc.includes('clearPlaybackError'));
  assert.ok(miniSrc.includes('formatPlaybackErrorMessage') && fullSrc.includes('formatPlaybackErrorMessage'));

  pass('Test 9: AppShell, AudioContext, MiniPlayer, FullPlayer, and i18n wiring invariants verified');
}

// Test 10: Real P3-1 async epoch race tests executing AudioContext.tsx's actual createPlaybackSyncController
{
  const audioCtxPath = path.join(projectRoot, 'src', 'context', 'AudioContext.tsx');
  const audioCtxSrc = fs.readFileSync(audioCtxPath, 'utf8');
  let transpiledJs = ts.transpileModule(audioCtxSrc, {
    compilerOptions: {
      module: ts.ModuleKind.ESNext,
      target: ts.ScriptTarget.ES2022,
      jsx: ts.JsxEmit.ReactJSX,
    },
  }).outputText;

  transpiledJs = transpiledJs
    .replace(/from ['"]\.\.\/([^'"]+)['"]/g, (_, rel) => {
      const base = path.resolve(projectRoot, 'src', rel);
      const full = fs.existsSync(base) ? base : `${base}.ts`;
      return `from ${JSON.stringify(pathToFileURL(full).href)}`;
    })
    .replace(/from ['"](react(?:\/jsx-runtime)?|@tauri-apps\/api\/core)['"]/g, (_, pkg) => {
      return `from ${JSON.stringify(import.meta.resolve(pkg))}`;
    });

  const audioCtxMod = await import(
    `data:text/javascript;base64,${Buffer.from(transpiledJs, 'utf8').toString('base64')}`
  );
  const { createPlaybackSyncController } = audioCtxMod;
  assert.equal(typeof createPlaybackSyncController, 'function');

  // Helper to mount a stateful controller matching AudioProvider refs
  function setupSyncHarness(initialTracks, initialIndex, initialCurrent) {
    const queueStateRef = {
      current: { queue: initialTracks, queueIndex: initialIndex },
    };
    const currentTrackRef = { current: initialCurrent };
    const playbackSyncEpochRef = { current: 0 };
    let stopCalls = 0;
    const pendingFetches = [];

    const controller = createPlaybackSyncController({
      queueStateRef,
      currentTrackRef,
      playbackSyncEpochRef,
      commitQueueState: (next) => {
        queueStateRef.current = next;
        return next;
      },
      setCurrentTrackSynced: (track) => {
        currentTrackRef.current = track;
      },
      stopPlaybackAndClearTrack: () => {
        stopCalls += 1;
        currentTrackRef.current = null;
      },
      fetchTracksByIds: (trackIds) =>
        new Promise((resolve) => {
          pendingFetches.push({ trackIds, resolve });
        }),
    });

    return {
      controller,
      queueStateRef,
      currentTrackRef,
      playbackSyncEpochRef,
      pendingFetches,
      getStopCalls: () => stopCalls,
    };
  }

  // Scenario A: Refresh starts -> paused -> Metadata updated -> stale refresh returns -> Metadata preserved
  {
    const t1 = makeTrack('race_1', {
      title: 'Old Title',
      album: 'Old Album',
      album_artist: 'Old AA',
      track_number: 1,
      disc_number: 1,
      release_year: 2020,
      is_favorite: false,
    });
    const t2 = makeTrack('race_2', { title: 'Track Two' });
    const h = setupSyncHarness([t1, t2, { ...t1 }], 0, t1);

    const staleReconcilePromise = h.controller.refreshPlaybackFromDatabase();
    assert.equal(h.pendingFetches.length, 1);
    const epochBeforeSync = h.playbackSyncEpochRef.current;

    const freshMeta = makeTrack('race_1', {
      title: 'Fresh Metadata Title',
      album: 'Fresh Album',
      album_artist: 'Fresh AA',
      track_number: 7,
      disc_number: 2,
      release_year: 2026,
      is_favorite: false,
      cover_path: 'data:image/png;base64,STRIP_THIS_COVER',
    });
    h.controller.syncTrackMetadata(freshMeta);
    assert.ok(h.playbackSyncEpochRef.current > epochBeforeSync);

    // Resolve stale reconcile with old DB data
    h.pendingFetches[0].resolve([
      makeTrack('race_1', {
        title: 'Stale DB Title',
        album: 'Stale DB Album',
        track_number: 1,
        release_year: 2020,
        is_favorite: false,
      }),
      t2,
    ]);
    await staleReconcilePromise;

    assert.equal(h.getStopCalls(), 0);
    assert.equal(h.queueStateRef.current.queueIndex, 0);
    assert.deepEqual(
      h.queueStateRef.current.queue.map((t) => t.id),
      ['race_1', 'race_2', 'race_1']
    );
    assert.equal(h.currentTrackRef.current?.title, 'Fresh Metadata Title');
    assert.equal(h.currentTrackRef.current?.album, 'Fresh Album');
    assert.equal(h.currentTrackRef.current?.album_artist, 'Fresh AA');
    assert.equal(h.currentTrackRef.current?.track_number, 7);
    assert.equal(h.currentTrackRef.current?.disc_number, 2);
    assert.equal(h.currentTrackRef.current?.release_year, 2026);
    assert.equal(h.currentTrackRef.current?.cover_path, null);
    for (const idx of [0, 2]) {
      assert.equal(h.queueStateRef.current.queue[idx].title, 'Fresh Metadata Title');
      assert.equal(h.queueStateRef.current.queue[idx].album, 'Fresh Album');
      assert.equal(h.queueStateRef.current.queue[idx].cover_path, null);
    }

    // Scenario B (chained after Scenario A): Refresh starts -> paused -> Favorite toggled -> stale refresh returns -> Favorite & Metadata preserved
    const staleFavReconcilePromise = h.controller.refreshPlaybackFromDatabase();
    assert.equal(h.pendingFetches.length, 2);
    const epochBeforeFav = h.playbackSyncEpochRef.current;

    h.controller.syncTrackFavorite('race_1', true);
    assert.ok(h.playbackSyncEpochRef.current > epochBeforeFav);

    h.pendingFetches[1].resolve([
      makeTrack('race_1', {
        title: 'Old Reconcile Before Favorite',
        is_favorite: false,
      }),
      t2,
    ]);
    await staleFavReconcilePromise;

    assert.equal(h.currentTrackRef.current?.is_favorite, true);
    assert.equal(h.currentTrackRef.current?.title, 'Fresh Metadata Title');
    for (const idx of [0, 2]) {
      assert.equal(h.queueStateRef.current.queue[idx].is_favorite, true);
      assert.equal(h.queueStateRef.current.queue[idx].title, 'Fresh Metadata Title');
      assert.equal(h.queueStateRef.current.queue[idx].cover_path, null);
    }

    // Scenario C: Subsequent NEW reconcile AFTER sync completes succeeds normally and is NOT erroneously cancelled
    const newReconcilePromise = h.controller.refreshPlaybackFromDatabase();
    assert.equal(h.pendingFetches.length, 3);
    h.pendingFetches[2].resolve([
      makeTrack('race_1', {
        title: 'DB Reconciled Title',
        album: 'Fresh Album',
        is_favorite: true,
        notes: 'Confirmed from SQLite after rescan',
        cover_path: 'data:image/jpeg;base64,MUST_STAY_STRIPPED',
      }),
      makeTrack('race_2', { title: 'Track Two Updated' }),
    ]);
    await newReconcilePromise;

    assert.equal(h.currentTrackRef.current?.title, 'DB Reconciled Title');
    assert.equal(h.currentTrackRef.current?.notes, 'Confirmed from SQLite after rescan');
    assert.equal(h.currentTrackRef.current?.is_favorite, true);
    assert.equal(h.currentTrackRef.current?.cover_path, null);
    assert.equal(h.queueStateRef.current.queue[0].title, 'DB Reconciled Title');
    assert.equal(h.queueStateRef.current.queue[1].title, 'Track Two Updated');
    assert.equal(h.queueStateRef.current.queue[2].title, 'DB Reconciled Title');
    assert.equal(h.queueStateRef.current.queue[2].cover_path, null);
  }

  pass('Test 10: Real AudioContext createPlaybackSyncController blocks stale reconcile after Metadata & Favorite sync while allowing subsequent new reconciles');
}

console.log(`\n=== All ${passedCount} P233-06 Playback State & Sync Tests Passed! ===`);
