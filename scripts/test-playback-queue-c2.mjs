import assert from 'node:assert/strict';
import {
  EMPTY_QUEUE_STATE,
  appendTracksToQueue,
  isTrackPlayable,
  playIndexInQueue,
  playTrackInQueue,
  removeQueueItem,
  reorderQueueItem,
  resolveNextIndex,
  resolvePrevIndex,
  stripTrackCoverForQueue,
} from '../src/utils/playbackQueue.ts';
import { loadAudioSourceWithRaceGuard } from '../src/utils/playbackController.ts';

function makeTrack(id, overrides = {}) {
  return Object.freeze({
    id,
    title: `Title ${id}`,
    artist: 'Artist',
    album: 'Album',
    duration_ms: 180000,
    file_path: `F:\\Music\\${id}.flac`,
    file_size: 1024000,
    sha256: `sha_${id}`,
    format: 'FLAC',
    sample_rate: 44100,
    bit_depth: 16,
    channels: 2,
    bitrate: 1411,
    material_type: '一般歌曲',
    source: '個人收藏',
    license_type: 'Personal Use',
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
    cover_path: null,
    lyrics: null,
    play_count: 0,
    last_played_at: null,
    created_at: '2026-01-01T00:00:00Z',
    updated_at: '2026-01-01T00:00:00Z',
    tags: Object.freeze([]),
    is_favorite: false,
    ...overrides,
  });
}

function assertValidInvariant(state, label) {
  assert.ok(Array.isArray(state.queue), `${label}: queue must be array`);
  if (state.queue.length === 0) {
    assert.equal(state.queueIndex, -1, `${label}: empty queue must have queueIndex === -1`);
  } else {
    assert.ok(
      state.queueIndex === -1 ||
        (Number.isInteger(state.queueIndex) &&
          state.queueIndex >= 0 &&
          state.queueIndex < state.queue.length),
      `${label}: queueIndex (${state.queueIndex}) out of bounds for length ${state.queue.length}`
    );
  }
}

console.log('=== Music Studio Manager: Phase 2.3.2-C2-2A Playback Queue State Machine Tests ===\n');

// Test 1: isTrackPlayable status rules
{
  console.log('Test 1: isTrackPlayable checks...');
  assert.equal(isTrackPlayable(makeTrack('t_ok', { status: 'normal' })), true);
  assert.equal(isTrackPlayable(makeTrack('t_miss', { status: 'missing' })), false);
  assert.equal(isTrackPlayable(makeTrack('t_unread', { status: 'unreadable' })), false);
  assert.equal(isTrackPlayable(makeTrack('t_reloc', { status: 'pending_relocation' })), false);
  assert.equal(isTrackPlayable(null), false);
  assert.equal(isTrackPlayable(undefined), false);
}

// Test 2: Empty queue and single-track queue invariants
{
  console.log('Test 2: Empty queue and single-track queue invariants...');
  assertValidInvariant(EMPTY_QUEUE_STATE, 'EMPTY_QUEUE_STATE');
  assert.equal(resolveNextIndex(EMPTY_QUEUE_STATE, { repeatMode: 'off' }), -1);
  assert.equal(resolveNextIndex(EMPTY_QUEUE_STATE, { repeatMode: 'all' }), -1);
  assert.equal(resolveNextIndex(EMPTY_QUEUE_STATE, { repeatMode: 'one' }), -1);
  assert.equal(resolveNextIndex(EMPTY_QUEUE_STATE, { isShuffle: true }), -1);
  assert.equal(resolvePrevIndex(EMPTY_QUEUE_STATE, { repeatMode: 'off' }), -1);
  assert.equal(resolvePrevIndex(EMPTY_QUEUE_STATE, { repeatMode: 'all' }), -1);

  const t1 = makeTrack('t1');
  const singleRes = playTrackInQueue(EMPTY_QUEUE_STATE, t1);
  assertValidInvariant(singleRes.state, 'single track play');
  assert.equal(singleRes.targetTrack?.id, 't1');
  assert.equal(singleRes.state.queue.length, 1);
  assert.equal(singleRes.state.queueIndex, 0);
  assert.equal(resolveNextIndex(singleRes.state, { repeatMode: 'off' }), -1);
  assert.equal(resolveNextIndex(singleRes.state, { repeatMode: 'all' }), 0);
  assert.equal(resolveNextIndex(singleRes.state, { repeatMode: 'one', fromEnded: true }), 0);
  assert.equal(resolvePrevIndex(singleRes.state, { repeatMode: 'off' }), 0);
  assert.equal(resolvePrevIndex(singleRes.state, { repeatMode: 'all' }), 0);
}

// Test 3: Play track with replacement queue, partial unplayable, empty & all-unplayable protection
{
  console.log('Test 3: playTrackInQueue replacement & empty/unplayable protection...');
  const a1 = makeTrack('a1');
  const a2 = makeTrack('a2');
  const m1 = makeTrack('m1', { status: 'missing' });
  const m2 = makeTrack('m2', { status: 'pending_relocation' });

  const albumTracks = Object.freeze([m1, a1, a2]);
  // Starting from m1 (unplayable) falls back to first playable (a1 at index 1)
  const res1 = playTrackInQueue(EMPTY_QUEUE_STATE, m1, albumTracks);
  assertValidInvariant(res1.state, 'album replace');
  assert.equal(res1.targetTrack?.id, 'a1');
  assert.equal(res1.state.queueIndex, 1);
  assert.deepEqual(
    res1.state.queue.map((t) => t.id),
    ['m1', 'a1', 'a2']
  );

  // Empty newQueue must NOT wipe existing queue
  const frozenState = Object.freeze({
    queue: Object.freeze([a1, a2]),
    queueIndex: 1,
  });
  const emptyReplace = playTrackInQueue(frozenState, a1, Object.freeze([]));
  assertValidInvariant(emptyReplace.state, 'empty newQueue preserves existing');
  assert.equal(emptyReplace.targetTrack, null);
  assert.equal(emptyReplace.state.queueIndex, 1);
  assert.deepEqual(
    emptyReplace.state.queue.map((t) => t.id),
    ['a1', 'a2']
  );

  // All-unplayable newQueue must NOT wipe existing queue
  const unplayableReplace = playTrackInQueue(frozenState, m1, Object.freeze([m1, m2]));
  assertValidInvariant(unplayableReplace.state, 'all unplayable preserves existing');
  assert.equal(unplayableReplace.targetTrack, null);
  assert.equal(unplayableReplace.state.queueIndex, 1);
  assert.deepEqual(
    unplayableReplace.state.queue.map((t) => t.id),
    ['a1', 'a2']
  );

  // Sequential single-track appends simulate rapid playTrack without stale queue.length
  let s = EMPTY_QUEUE_STATE;
  const rA = playTrackInQueue(s, makeTrack('x1'));
  s = rA.state;
  const rB = playTrackInQueue(s, makeTrack('x2'));
  s = rB.state;
  assert.equal(s.queue.length, 2);
  assert.equal(s.queueIndex, 1);
  assert.equal(s.queue[s.queueIndex].id, 'x2');
}

// Test 4: Play by exact index & duplicate track IDs
{
  console.log('Test 4: playIndexInQueue & duplicate track IDs...');
  const dupA1 = makeTrack('dup_a', { title: 'Dup First' });
  const midB = makeTrack('mid_b');
  const dupA2 = makeTrack('dup_a', { title: 'Dup Second' });
  const badC = makeTrack('bad_c', { status: 'missing' });

  const state = Object.freeze({
    queue: Object.freeze([dupA1, midB, dupA2, badC]),
    queueIndex: 0,
  });

  // Selecting index 2 must target index 2 (NOT index 0!)
  const pickSecondDup = playIndexInQueue(state, 2);
  assertValidInvariant(pickSecondDup.state, 'duplicate index 2');
  assert.equal(pickSecondDup.state.queueIndex, 2);
  assert.equal(pickSecondDup.targetTrack?.title, 'Dup Second');

  // Selecting unplayable index 3 must be rejected without mutating active index
  const pickBad = playIndexInQueue(pickSecondDup.state, 3);
  assertValidInvariant(pickBad.state, 'unplayable index rejected');
  assert.equal(pickBad.targetTrack, null);
  assert.equal(pickBad.state.queueIndex, 2);

  // Invalid indices (-1, 99, 1.5, NaN, Infinity, -Infinity) must be rejected safely
  for (const invalid of [-1, -5, 4, 99, 1.5, Number.NaN, Number.POSITIVE_INFINITY, Number.NEGATIVE_INFINITY]) {
    const out = playIndexInQueue(pickSecondDup.state, invalid);
    assertValidInvariant(out.state, `invalid index ${invalid}`);
    assert.equal(out.targetTrack, null);
    assert.equal(out.state.queueIndex, 2);
  }
}

// Test 5: appendTracksToQueue (empty queue no-autoplay, active queue preserved, unplayable ignored)
{
  console.log('Test 5: appendTracksToQueue...');
  const t1 = makeTrack('q1');
  const t2 = makeTrack('q2');
  const t3 = makeTrack('q3');
  const bad = makeTrack('bad', { status: 'unreadable' });

  // Empty queue: appending tracks MUST keep queueIndex === -1 (no auto-play)
  const emptyAppended = appendTracksToQueue(EMPTY_QUEUE_STATE, Object.freeze([t1, bad, t2]));
  assertValidInvariant(emptyAppended.state, 'append on empty queue');
  assert.equal(emptyAppended.addedCount, 2);
  assert.equal(emptyAppended.state.queueIndex, -1);
  assert.deepEqual(
    emptyAppended.state.queue.map((t) => t.id),
    ['q1', 'q2']
  );

  // Active playback: appending new album preserves active track & index
  const activeState = Object.freeze({
    queue: Object.freeze([t1]),
    queueIndex: 0,
  });
  const appendedActive = appendTracksToQueue(activeState, Object.freeze([bad, t2, t3]));
  assertValidInvariant(appendedActive.state, 'append during playback');
  assert.equal(appendedActive.addedCount, 2);
  assert.equal(appendedActive.state.queueIndex, 0);
  assert.deepEqual(
    appendedActive.state.queue.map((t) => t.id),
    ['q1', 'q2', 'q3']
  );

  // Appending empty list or all unplayable does not change state
  const emptyAdd = appendTracksToQueue(appendedActive.state, Object.freeze([]));
  assert.equal(emptyAdd.addedCount, 0);
  assert.equal(emptyAdd.state.queue.length, 3);
  assert.equal(emptyAdd.state.queueIndex, 0);

  const badAdd = appendTracksToQueue(appendedActive.state, Object.freeze([bad]));
  assert.equal(badAdd.addedCount, 0);
  assert.equal(badAdd.state.queue.length, 3);
  assert.equal(badAdd.state.queueIndex, 0);
}

// Test 6: removeQueueItem (before current, current with next, current at end, last item, invalid)
{
  console.log('Test 6: removeQueueItem...');
  const a = makeTrack('a');
  const b = makeTrack('b');
  const c = makeTrack('c');
  const m = makeTrack('m', { status: 'missing' });

  // Remove item before active track -> shifts queueIndex left
  const s1 = Object.freeze({ queue: Object.freeze([a, b, c]), queueIndex: 2 });
  const rBefore = removeQueueItem(s1, 0);
  assertValidInvariant(rBefore.state, 'remove before active');
  assert.equal(rBefore.activeTrackChanged, false);
  assert.equal(rBefore.state.queueIndex, 1);
  assert.equal(rBefore.state.queue[rBefore.state.queueIndex].id, 'c');

  // Remove active track when next playable exists (skipping m) -> selects c
  const s2 = Object.freeze({ queue: Object.freeze([a, b, m, c]), queueIndex: 1 });
  const rActive = removeQueueItem(s2, 1, { repeatMode: 'off' });
  assertValidInvariant(rActive.state, 'remove active picks next playable');
  assert.equal(rActive.activeTrackChanged, true);
  assert.equal(rActive.targetTrack?.id, 'c');
  assert.equal(rActive.state.queueIndex, 2); // [a, m, c] -> index 2

  // Remove active track at tail with repeatMode='off' -> stops (queueIndex = -1)
  const s3 = Object.freeze({ queue: Object.freeze([a, b]), queueIndex: 1 });
  const rTailOff = removeQueueItem(s3, 1, { repeatMode: 'off' });
  assertValidInvariant(rTailOff.state, 'remove active at tail repeat off');
  assert.equal(rTailOff.activeTrackChanged, true);
  assert.equal(rTailOff.targetTrack, null);
  assert.equal(rTailOff.state.queueIndex, -1);
  assert.deepEqual(
    rTailOff.state.queue.map((t) => t.id),
    ['a']
  );

  // Remove active track at tail with repeatMode='all' -> wraps to first playable (a)
  const rTailAll = removeQueueItem(s3, 1, { repeatMode: 'all' });
  assertValidInvariant(rTailAll.state, 'remove active at tail repeat all');
  assert.equal(rTailAll.activeTrackChanged, true);
  assert.equal(rTailAll.targetTrack?.id, 'a');
  assert.equal(rTailAll.state.queueIndex, 0);

  // Remove only remaining track -> empty queue with queueIndex = -1
  const sSingle = Object.freeze({ queue: Object.freeze([a]), queueIndex: 0 });
  const rOnly = removeQueueItem(sSingle, 0);
  assertValidInvariant(rOnly.state, 'remove last item');
  assert.equal(rOnly.activeTrackChanged, true);
  assert.equal(rOnly.targetTrack, null);
  assert.equal(rOnly.state.queue.length, 0);
  assert.equal(rOnly.state.queueIndex, -1);

  // Out-of-bounds / NaN / Infinity removal is a safe no-op
  for (const invalid of [-1, 99, 1.2, Number.NaN, Number.POSITIVE_INFINITY, Number.NEGATIVE_INFINITY]) {
    const rInvalid = removeQueueItem(s1, invalid);
    assertValidInvariant(rInvalid.state, `remove invalid ${invalid}`);
    assert.equal(rInvalid.activeTrackChanged, false);
    assert.equal(rInvalid.state.queue.length, 3);
    assert.equal(rInvalid.state.queueIndex, 2);
  }

  // Removing item when queueIndex === -1 (idle non-empty queue) preserves queueIndex === -1
  const idleQueue = Object.freeze({ queue: Object.freeze([a, b, c]), queueIndex: -1 });
  const rIdle = removeQueueItem(idleQueue, 1);
  assertValidInvariant(rIdle.state, 'remove from idle queue');
  assert.equal(rIdle.activeTrackChanged, false);
  assert.equal(rIdle.targetTrack, null);
  assert.equal(rIdle.state.queueIndex, -1);
  assert.deepEqual(
    rIdle.state.queue.map((t) => t.id),
    ['a', 'c']
  );
}

// Test 7: reorderQueueItem keeps active track pinned across all move directions
{
  console.log('Test 7: reorderQueueItem...');
  const tracks = Object.freeze([
    makeTrack('t0'),
    makeTrack('t1'),
    makeTrack('t2'),
    makeTrack('t3'),
  ]);
  const initial = Object.freeze({ queue: tracks, queueIndex: 1 }); // playing t1

  // Move item before active (0) to after active (3) -> [t1, t2, t3, t0], t1 moves to 0
  const sMoveBeforeToAfter = reorderQueueItem(initial, 0, 3);
  assertValidInvariant(sMoveBeforeToAfter, 'move before to after');
  assert.equal(sMoveBeforeToAfter.queueIndex, 0);
  assert.equal(sMoveBeforeToAfter.queue[sMoveBeforeToAfter.queueIndex].id, 't1');

  // Move item after active (3) to before active (0) -> [t3, t0, t1, t2], t1 moves to 2
  const sMoveAfterToBefore = reorderQueueItem(initial, 3, 0);
  assertValidInvariant(sMoveAfterToBefore, 'move after to before');
  assert.equal(sMoveAfterToBefore.queueIndex, 2);
  assert.equal(sMoveAfterToBefore.queue[sMoveAfterToBefore.queueIndex].id, 't1');

  // Move active track itself (1 -> 3) -> [t0, t2, t3, t1], queueIndex becomes 3
  const sMoveActive = reorderQueueItem(initial, 1, 3);
  assertValidInvariant(sMoveActive, 'move active itself');
  assert.equal(sMoveActive.queueIndex, 3);
  assert.equal(sMoveActive.queue[sMoveActive.queueIndex].id, 't1');

  // Invalid reorder indices (including float / NaN / Infinity) leave state intact
  for (const [f, t] of [
    [-1, 2],
    [1, 99],
    [1.5, 2],
    [Number.NaN, 1],
    [0, Number.POSITIVE_INFINITY],
    [Number.NEGATIVE_INFINITY, 1],
  ]) {
    const sInvalid = reorderQueueItem(initial, f, t);
    assertValidInvariant(sInvalid, `invalid reorder (${f}, ${t})`);
    assert.equal(sInvalid.queueIndex, 1);
    assert.equal(sInvalid.queue[sInvalid.queueIndex].id, 't1');
  }

  // Reordering duplicate-ID tracks tracks active position by index, never by track.id
  const dupFirst = makeTrack('dup_same', { title: 'Dup 0' });
  const middle = makeTrack('mid', { title: 'Mid 1' });
  const dupSecond = makeTrack('dup_same', { title: 'Dup 2' });
  const dupState = Object.freeze({
    queue: Object.freeze([dupFirst, middle, dupSecond]),
    queueIndex: 2, // playing second duplicate
  });
  const dupMoved = reorderQueueItem(dupState, 2, 0);
  assertValidInvariant(dupMoved, 'reorder duplicate ID active');
  assert.equal(dupMoved.queueIndex, 0);
  assert.equal(dupMoved.queue[dupMoved.queueIndex].title, 'Dup 2');
}

// Test 8: Repeat Off / All / One and Shuffle with unplayable track skipping
{
  console.log('Test 8: Repeat Off/All/One and deterministic Shuffle...');
  const p0 = makeTrack('p0');
  const bad1 = makeTrack('bad1', { status: 'missing' });
  const p2 = makeTrack('p2');
  const bad3 = makeTrack('bad3', { status: 'pending_relocation' });
  const q = Object.freeze([p0, bad1, p2, bad3]);

  // Repeat Off: skips bad1, reaches p2, then stops (-1) past bad3
  assert.equal(resolveNextIndex({ queue: q, queueIndex: 0 }, { repeatMode: 'off' }), 2);
  assert.equal(resolveNextIndex({ queue: q, queueIndex: 2 }, { repeatMode: 'off' }), -1);

  // Repeat All: wraps from p2 past bad3 back to p0 (0)
  assert.equal(resolveNextIndex({ queue: q, queueIndex: 2 }, { repeatMode: 'all' }), 0);

  // Repeat One: replays current on ended, advances on manual next
  assert.equal(
    resolveNextIndex({ queue: q, queueIndex: 2 }, { repeatMode: 'one', fromEnded: true }),
    2
  );
  assert.equal(
    resolveNextIndex({ queue: q, queueIndex: 0 }, { repeatMode: 'one', fromEnded: false }),
    2
  );

  // Previous track skips bad1 and handles Repeat Off vs All
  assert.equal(resolvePrevIndex({ queue: q, queueIndex: 2 }, { repeatMode: 'off' }), 0);
  assert.equal(resolvePrevIndex({ queue: q, queueIndex: 0 }, { repeatMode: 'off' }), 0);
  assert.equal(resolvePrevIndex({ queue: q, queueIndex: 0 }, { repeatMode: 'all' }), 2);

  // Shuffle: never picks unplayable bad1/bad3, deterministic via injected random
  const qShuffle = Object.freeze([
    makeTrack('s0'),
    makeTrack('s1', { status: 'missing' }),
    makeTrack('s2'),
    makeTrack('s3', { status: 'unreadable' }),
    makeTrack('s4'),
  ]);
  // Playable indices other than 0 are [2, 4]
  assert.equal(
    resolveNextIndex(
      { queue: qShuffle, queueIndex: 0 },
      { isShuffle: true, random: () => 0 }
    ),
    2
  );
  assert.equal(
    resolveNextIndex(
      { queue: qShuffle, queueIndex: 0 },
      { isShuffle: true, random: () => 0.99 }
    ),
    4
  );

  // Shuffle abnormal random values (-0.5, 1, 1.5, NaN, Infinity, -Infinity) stay safely in bounds
  for (const weirdRand of [-0.5, -1, 1, 1.5, Number.NaN, Number.POSITIVE_INFINITY, Number.NEGATIVE_INFINITY]) {
    const picked = resolveNextIndex(
      { queue: qShuffle, queueIndex: 0 },
      { isShuffle: true, random: () => weirdRand }
    );
    assert.ok(picked === 2 || picked === 4, `Expected playable 2 or 4 for rand=${weirdRand}, got ${picked}`);
  }

  // Shuffle with only 1 playable track remaining: Repeat Off stops (-1), Repeat All replays it
  const qOnePlayable = Object.freeze([bad1, p2, bad3]);
  assert.equal(
    resolveNextIndex(
      { queue: qOnePlayable, queueIndex: 1 },
      { repeatMode: 'off', isShuffle: true, random: () => 0 }
    ),
    -1
  );
  assert.equal(
    resolveNextIndex(
      { queue: qOnePlayable, queueIndex: 1 },
      { repeatMode: 'all', isShuffle: true, random: () => 0 }
    ),
    1
  );
  assert.equal(
    resolveNextIndex(
      { queue: qOnePlayable, queueIndex: 1 },
      { repeatMode: 'one', isShuffle: true, fromEnded: true, random: () => 0 }
    ),
    1
  );
  assert.equal(
    resolveNextIndex(
      { queue: qOnePlayable, queueIndex: 1 },
      { repeatMode: 'one', isShuffle: true, fromEnded: false, random: () => 0 }
    ),
    -1
  );

  // All tracks unplayable -> safe stop (-1) for both Repeat and Shuffle
  const allBad = Object.freeze([bad1, bad3]);
  assert.equal(resolveNextIndex({ queue: allBad, queueIndex: 0 }, { repeatMode: 'all' }), -1);
  assert.equal(resolveNextIndex({ queue: allBad, queueIndex: 0 }, { repeatMode: 'one' }), -1);
  assert.equal(
    resolveNextIndex({ queue: allBad, queueIndex: 0 }, { isShuffle: true, random: () => 0 }),
    -1
  );
  assert.equal(resolvePrevIndex({ queue: allBad, queueIndex: 0 }, { repeatMode: 'all' }), -1);
}

// Test 9: Async playback request race-guard (stale resume, stale base64 fallback, stale error, latest fail)
{
  console.log('Test 9: loadAudioSourceWithRaceGuard async race protection...');

  // 9a. Slow ensureAudioGraph superseded by newer track -> stale request never touches source
  let latestReqId = 0;
  let activeSrc = null;
  let isPlayingState = false;
  const playedSrcs = [];
  let resolveSlowResume;
  const slowResumePromise = new Promise((r) => {
    resolveSlowResume = r;
  });

  const tOld = makeTrack('old_slow');
  const tNew = makeTrack('new_fast');

  const req1 = ++latestReqId;
  const p1 = loadAudioSourceWithRaceGuard(
    req1,
    () => latestReqId,
    tOld,
    (fp) => `asset://${fp}`,
    {
      pauseAndReset: () => {
        activeSrc = null;
      },
      ensureAudioGraph: async () => {
        if (req1 === 1) await slowResumePromise;
      },
      setSourceAndPlay: async (src) => {
        activeSrc = src;
        playedSrcs.push(src);
        isPlayingState = true;
      },
      readFallbackBase64: async () => 'data:audio/flac;base64,OLD',
      clearSource: () => {
        activeSrc = null;
      },
      setPlayingState: (v) => {
        isPlayingState = v;
      },
    }
  );

  const req2 = ++latestReqId;
  const p2 = loadAudioSourceWithRaceGuard(
    req2,
    () => latestReqId,
    tNew,
    (fp) => `asset://${fp}`,
    {
      pauseAndReset: () => {
        activeSrc = null;
      },
      ensureAudioGraph: async () => {},
      setSourceAndPlay: async (src) => {
        activeSrc = src;
        playedSrcs.push(src);
        isPlayingState = true;
      },
      readFallbackBase64: async () => 'data:audio/flac;base64,NEW',
      clearSource: () => {
        activeSrc = null;
      },
      setPlayingState: (v) => {
        isPlayingState = v;
      },
    }
  );

  assert.equal(await p2, 'played');
  resolveSlowResume();
  assert.equal(await p1, 'stale');
  assert.equal(activeSrc, `asset://${tNew.file_path}`);
  assert.deepEqual(playedSrcs, [`asset://${tNew.file_path}`]);
  assert.equal(isPlayingState, true);

  // 9b. Slow base64 fallback on req3 fails AFTER req4 started -> must NOT stop req4 or overwrite source
  latestReqId = 0;
  activeSrc = null;
  isPlayingState = false;
  let rejectSlowBase64;
  const slowBase64Promise = new Promise((_, rej) => {
    rejectSlowBase64 = rej;
  });
  let resolveEnteredFallback;
  const enteredFallback = new Promise((r) => {
    resolveEnteredFallback = r;
  });
  let p3TouchedAfterSuperseded = false;

  const req3 = ++latestReqId;
  const p3 = loadAudioSourceWithRaceGuard(
    req3,
    () => latestReqId,
    tOld,
    (fp) => `asset://${fp}`,
    {
      pauseAndReset: () => {
        activeSrc = null;
      },
      ensureAudioGraph: async () => {},
      setSourceAndPlay: async (src) => {
        if (src.includes('old_slow')) {
          throw new Error('Asset URL blocked');
        }
        activeSrc = src;
        isPlayingState = true;
      },
      readFallbackBase64: async () => {
        resolveEnteredFallback();
        return slowBase64Promise;
      },
      clearSource: () => {
        if (latestReqId !== req3) p3TouchedAfterSuperseded = true;
        activeSrc = null;
      },
      setPlayingState: (v) => {
        if (latestReqId !== req3) p3TouchedAfterSuperseded = true;
        isPlayingState = v;
      },
    }
  );

  // Explicitly wait until req3 enters readFallbackBase64 and awaits slowBase64Promise
  await enteredFallback;

  const req4 = ++latestReqId;
  const p4 = loadAudioSourceWithRaceGuard(
    req4,
    () => latestReqId,
    tNew,
    (fp) => `asset://${fp}`,
    {
      pauseAndReset: () => {
        activeSrc = null;
      },
      ensureAudioGraph: async () => {},
      setSourceAndPlay: async (src) => {
        activeSrc = src;
        isPlayingState = true;
      },
      readFallbackBase64: async () => 'data:audio/flac;base64,NEW',
      clearSource: () => {
        activeSrc = null;
      },
      setPlayingState: (v) => {
        isPlayingState = v;
      },
    }
  );

  assert.equal(await p4, 'played');
  rejectSlowBase64(new Error('Disk read failed for old track'));
  assert.equal(await p3, 'stale');
  assert.equal(p3TouchedAfterSuperseded, false, 'Stale failure must not call clearSource/setPlayingState');
  assert.equal(activeSrc, `asset://${tNew.file_path}`, 'Stale failure must not clear active source');
  assert.equal(isPlayingState, true, 'Stale failure must not stop newer playing track');

  // 9c. Latest request failing (or unplayable) pauses old audio, clears source, and sets isPlaying=false
  const req5 = ++latestReqId;
  activeSrc = 'asset://previous_playing.flac';
  isPlayingState = true;
  let clearedCount = 0;
  const failOutcome = await loadAudioSourceWithRaceGuard(
    req5,
    () => latestReqId,
    tOld,
    (fp) => `asset://${fp}`,
    {
      pauseAndReset: () => {
        activeSrc = null;
      },
      ensureAudioGraph: async () => {},
      setSourceAndPlay: async () => {
        throw new Error('Asset fail');
      },
      readFallbackBase64: async () => {
        throw new Error('Base64 fail');
      },
      clearSource: () => {
        clearedCount += 1;
        activeSrc = null;
      },
      setPlayingState: (v) => {
        isPlayingState = v;
      },
    }
  );
  assert.equal(failOutcome, 'failed');
  assert.equal(clearedCount, 1);
  assert.equal(activeSrc, null);
  assert.equal(isPlayingState, false);
}

// Test 10: P233-04 Lightweight queue invariant (stripTrackCoverForQueue across all queue entry points)
{
  console.log('Test 10: P233-04 Lightweight queue stripping & non-mutation...');
  const hugeCover = `data:image/png;base64,${'A'.repeat(4096)}`;
  const frozenWithCover = makeTrack('cov_1', { cover_path: hugeCover });
  const frozenNullCover = makeTrack('cov_null', { cover_path: null });
  const frozenPlayable2 = makeTrack('cov_2', { cover_path: 'data:image/jpeg;base64,BBB' });
  const frozenAbsent = makeTrack('cov_absent', { cover_path: 'data:image/webp;base64,CCC' });
  const frozenMissing = makeTrack('cov_missing', { status: 'missing', cover_path: 'data:image/png;base64,DDD' });

  // 10a: Direct helper behavior & referential identity preservation
  const stripped1 = stripTrackCoverForQueue(frozenWithCover);
  assert.equal(stripped1.cover_path, null);
  assert.notEqual(stripped1, frozenWithCover);
  assert.equal(frozenWithCover.cover_path, hugeCover);
  assert.equal(stripTrackCoverForQueue(frozenNullCover), frozenNullCover);

  // 10b: playTrackInQueue(state, track) standalone append
  const resStandalone = playTrackInQueue(EMPTY_QUEUE_STATE, frozenWithCover);
  assert.equal(resStandalone.targetTrack?.cover_path, null);
  assert.equal(resStandalone.state.queueIndex, 0);
  assert.equal(resStandalone.state.queue.length, 1);
  assert.equal(resStandalone.state.queue[0].cover_path, null);
  assert.equal(frozenWithCover.cover_path, hugeCover);

  // 10c: playTrackInQueue(state, track, newQueue) when target is inside newQueue
  const resNewQueue = playTrackInQueue(
    resStandalone.state,
    frozenPlayable2,
    [frozenWithCover, frozenPlayable2, frozenMissing]
  );
  assert.equal(resNewQueue.targetTrack?.id, 'cov_2');
  assert.equal(resNewQueue.targetTrack?.cover_path, null);
  assert.equal(resNewQueue.state.queueIndex, 1);
  assert.ok(resNewQueue.state.queue.every((t) => t.cover_path === null));
  assert.equal(frozenPlayable2.cover_path, 'data:image/jpeg;base64,BBB');

  // 10d: playTrackInQueue(state, track, newQueue) when playable target is absent from newQueue
  const resAbsent = playTrackInQueue(
    EMPTY_QUEUE_STATE,
    frozenAbsent,
    [frozenWithCover, frozenPlayable2]
  );
  assert.equal(resAbsent.targetTrack?.id, 'cov_absent');
  assert.equal(resAbsent.targetTrack?.cover_path, null);
  assert.equal(resAbsent.state.queueIndex, 2);
  assert.ok(resAbsent.state.queue.every((t) => t.cover_path === null));

  // 10e: playTrackInQueue(state, unplayableTrack, newQueue) fallback to first playable in newQueue
  const resUnplayableFallback = playTrackInQueue(
    EMPTY_QUEUE_STATE,
    frozenMissing,
    [frozenMissing, frozenWithCover]
  );
  assert.equal(resUnplayableFallback.targetTrack?.id, 'cov_1');
  assert.equal(resUnplayableFallback.targetTrack?.cover_path, null);
  assert.equal(resUnplayableFallback.state.queueIndex, 1);
  assert.ok(resUnplayableFallback.state.queue.every((t) => t.cover_path === null));

  // 10f: appendTracksToQueue (empty & duplicate IDs & mixed existing state)
  const emptyAppend = appendTracksToQueue(resUnplayableFallback.state, []);
  assert.equal(emptyAppend.addedCount, 0);
  assert.equal(emptyAppend.state.queueIndex, 1);
  assert.ok(emptyAppend.state.queue.every((t) => t.cover_path === null));

  const dupAppend = appendTracksToQueue(resUnplayableFallback.state, [
    frozenPlayable2,
    frozenPlayable2,
    frozenMissing,
  ]);
  assert.equal(dupAppend.addedCount, 2);
  assert.equal(dupAppend.state.queue.length, 4);
  assert.equal(dupAppend.state.queueIndex, 1);
  assert.ok(dupAppend.state.queue.every((t) => t.cover_path === null));
}

console.log('\n=== All Phase 2.3.2-C2-2B Playback Queue & Race Tests Passed! ===');

