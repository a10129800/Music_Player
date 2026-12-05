import type { RepeatMode, Track } from '../types/index.ts';

export interface QueueState {
  queue: Track[];
  queueIndex: number;
}

export const EMPTY_QUEUE_STATE: QueueState = {
  queue: [],
  queueIndex: -1,
};

export type ShuffleRandomFn = () => number;

const UNPLAYABLE_STATUSES = new Set<string>(['missing', 'unreadable', 'pending_relocation']);

/**
 * Returns whether a track is eligible for playback/selection in the queue.
 */
export function isTrackPlayable(track: Pick<Track, 'status'> | null | undefined): boolean {
  if (!track) return false;
  return !UNPLAYABLE_STATUSES.has(track.status);
}

function isValidQueueIndex(index: number, length: number): boolean {
  return Number.isInteger(index) && index >= 0 && index < length;
}

export function stripTrackCoverForQueue(track: Track): Track {
  if (track.cover_path === null) {
    return track;
  }
  return {
    ...track,
    cover_path: null,
  };
}

function normalizeQueueState(state: QueueState): QueueState {
  if (!Array.isArray(state.queue) || state.queue.length === 0) {
    return { queue: [], queueIndex: -1 };
  }
  const copiedQueue = state.queue.map(stripTrackCoverForQueue);
  const normalizedIndex = isValidQueueIndex(state.queueIndex, copiedQueue.length)
    ? state.queueIndex
    : -1;
  return {
    queue: copiedQueue,
    queueIndex: normalizedIndex,
  };
}

function findFirstPlayableIndex(queue: readonly Track[], start = 0, end = queue.length): number {
  const safeStart = Math.max(0, start);
  const safeEnd = Math.min(queue.length, end);
  for (let i = safeStart; i < safeEnd; i++) {
    if (isTrackPlayable(queue[i])) {
      return i;
    }
  }
  return -1;
}

function findLastPlayableIndex(queue: readonly Track[], startFrom: number, stopAt = 0): number {
  const safeStart = Math.min(queue.length - 1, startFrom);
  const safeStop = Math.max(0, stopAt);
  for (let i = safeStart; i >= safeStop; i--) {
    if (isTrackPlayable(queue[i])) {
      return i;
    }
  }
  return -1;
}

function clampRandomUnit(random: ShuffleRandomFn): number {
  const value = random();
  if (!Number.isFinite(value) || value <= 0) return 0;
  if (value >= 1) return 0.9999999999999999;
  return value;
}

/**
 * Resolves playing a track either by replacing the queue (`newQueue` provided)
 * or by locating/appending it within the existing queue.
 * Never destroys the existing queue if `newQueue` is empty or has no playable tracks,
 * and never selects an unplayable track.
 */
export function playTrackInQueue(
  state: QueueState,
  track: Track,
  newQueue?: readonly Track[]
): { state: QueueState; targetTrack: Track | null } {
  const base = normalizeQueueState(state);

  if (newQueue !== undefined) {
    if (newQueue.length === 0) {
      return { state: base, targetTrack: null };
    }

    const firstPlayableInNew = findFirstPlayableIndex(newQueue);
    if (firstPlayableInNew === -1) {
      return { state: base, targetTrack: null };
    }

    const copiedNewQueue = newQueue.map(stripTrackCoverForQueue);
    if (isTrackPlayable(track)) {
      const idx = copiedNewQueue.findIndex((t) => t.id === track.id);
      if (idx >= 0 && isTrackPlayable(copiedNewQueue[idx])) {
        return {
          state: { queue: copiedNewQueue, queueIndex: idx },
          targetTrack: copiedNewQueue[idx],
        };
      }
      // Track is playable but absent from provided queue: append atomically so index aligns
      const strippedTrack = stripTrackCoverForQueue(track);
      const appendedQueue = [...copiedNewQueue, strippedTrack];
      return {
        state: { queue: appendedQueue, queueIndex: appendedQueue.length - 1 },
        targetTrack: strippedTrack,
      };
    }

    return {
      state: { queue: copiedNewQueue, queueIndex: firstPlayableInNew },
      targetTrack: copiedNewQueue[firstPlayableInNew],
    };
  }

  if (!isTrackPlayable(track)) {
    return { state: base, targetTrack: null };
  }

  const existingIdx = base.queue.findIndex((t) => t.id === track.id && isTrackPlayable(t));
  if (existingIdx >= 0) {
    return {
      state: { queue: base.queue, queueIndex: existingIdx },
      targetTrack: base.queue[existingIdx],
    };
  }

  const strippedTrack = stripTrackCoverForQueue(track);
  const nextQueue = [...base.queue, strippedTrack];
  const nextIndex = nextQueue.length - 1;
  return {
    state: { queue: nextQueue, queueIndex: nextIndex },
    targetTrack: strippedTrack,
  };
}

/**
 * Selects an exact queue position by index (safe even when the queue contains duplicate track IDs).
 * Rejects out-of-bounds or unplayable positions without altering the existing queue state.
 */
export function playIndexInQueue(
  state: QueueState,
  index: number
): { state: QueueState; targetTrack: Track | null } {
  const base = normalizeQueueState(state);
  if (!isValidQueueIndex(index, base.queue.length)) {
    return { state: base, targetTrack: null };
  }

  const candidate = base.queue[index];
  if (!isTrackPlayable(candidate)) {
    return { state: base, targetTrack: null };
  }

  return {
    state: { queue: base.queue, queueIndex: index },
    targetTrack: candidate,
  };
}

/**
 * Appends playable tracks to the end of the queue without altering `queueIndex`
 * or interrupting/starting playback when the queue was previously empty (`queueIndex === -1`).
 */
export function appendTracksToQueue(
  state: QueueState,
  tracksToAdd: readonly Track[]
): { state: QueueState; addedCount: number } {
  const base = normalizeQueueState(state);
  if (tracksToAdd.length === 0) {
    return { state: base, addedCount: 0 };
  }

  const playableToAdd = tracksToAdd
    .filter((t) => isTrackPlayable(t))
    .map(stripTrackCoverForQueue);
  if (playableToAdd.length === 0) {
    return { state: base, addedCount: 0 };
  }

  return {
    state: {
      queue: [...base.queue, ...playableToAdd],
      queueIndex: base.queueIndex,
    },
    addedCount: playableToAdd.length,
  };
}

/**
 * Removes an item at `index` from the queue and atomically updates `queueIndex`:
 * - Out-of-bounds index is a no-op.
 * - Removing before `queueIndex` shifts `queueIndex` left by 1.
 * - Removing the active track selects the next playable track (wrapping only on `repeatMode === 'all'`),
 *   or stops playback (`queueIndex = -1`, `targetTrack = null`) if none exists.
 */
export function removeQueueItem(
  state: QueueState,
  index: number,
  options?: { repeatMode?: RepeatMode }
): { state: QueueState; activeTrackChanged: boolean; targetTrack: Track | null } {
  const base = normalizeQueueState(state);
  if (!isValidQueueIndex(index, base.queue.length)) {
    return {
      state: base,
      activeTrackChanged: false,
      targetTrack: isValidQueueIndex(base.queueIndex, base.queue.length)
        ? base.queue[base.queueIndex]
        : null,
    };
  }

  const nextQueue = base.queue.filter((_, i) => i !== index);
  if (nextQueue.length === 0) {
    return {
      state: { queue: [], queueIndex: -1 },
      activeTrackChanged: base.queueIndex === index,
      targetTrack: null,
    };
  }

  if (base.queueIndex === -1) {
    return {
      state: { queue: nextQueue, queueIndex: -1 },
      activeTrackChanged: false,
      targetTrack: null,
    };
  }

  if (index < base.queueIndex) {
    const shiftedIndex = base.queueIndex - 1;
    return {
      state: { queue: nextQueue, queueIndex: shiftedIndex },
      activeTrackChanged: false,
      targetTrack: nextQueue[shiftedIndex] ?? null,
    };
  }

  if (index > base.queueIndex) {
    return {
      state: { queue: nextQueue, queueIndex: base.queueIndex },
      activeTrackChanged: false,
      targetTrack: nextQueue[base.queueIndex] ?? null,
    };
  }

  // Removed currently playing track (index === base.queueIndex)
  let nextPlayableIdx = findFirstPlayableIndex(nextQueue, index, nextQueue.length);
  if (nextPlayableIdx === -1 && options?.repeatMode === 'all') {
    nextPlayableIdx = findFirstPlayableIndex(nextQueue, 0, index);
  }

  if (nextPlayableIdx === -1) {
    return {
      state: { queue: nextQueue, queueIndex: -1 },
      activeTrackChanged: true,
      targetTrack: null,
    };
  }

  return {
    state: { queue: nextQueue, queueIndex: nextPlayableIdx },
    activeTrackChanged: true,
    targetTrack: nextQueue[nextPlayableIdx],
  };
}

/**
 * Moves an item from `fromIndex` to `toIndex` while keeping `queueIndex`
 * pinned to the same playing track.
 */
export function reorderQueueItem(
  state: QueueState,
  fromIndex: number,
  toIndex: number
): QueueState {
  const base = normalizeQueueState(state);
  if (
    !isValidQueueIndex(fromIndex, base.queue.length) ||
    !isValidQueueIndex(toIndex, base.queue.length) ||
    fromIndex === toIndex
  ) {
    return base;
  }

  const nextQueue = [...base.queue];
  const [moved] = nextQueue.splice(fromIndex, 1);
  nextQueue.splice(toIndex, 0, moved);

  let nextQueueIndex = base.queueIndex;
  if (isValidQueueIndex(base.queueIndex, base.queue.length)) {
    if (base.queueIndex === fromIndex) {
      nextQueueIndex = toIndex;
    } else if (fromIndex < base.queueIndex && toIndex >= base.queueIndex) {
      nextQueueIndex = base.queueIndex - 1;
    } else if (fromIndex > base.queueIndex && toIndex <= base.queueIndex) {
      nextQueueIndex = base.queueIndex + 1;
    }
  }

  return {
    queue: nextQueue,
    queueIndex: nextQueueIndex,
  };
}

/**
 * Computes the next playable index in the queue respecting `repeatMode`, `isShuffle`,
 * and unplayable track skipping. Returns `-1` when playback should stop.
 */
export function resolveNextIndex(
  state: QueueState,
  options?: {
    repeatMode?: RepeatMode;
    isShuffle?: boolean;
    fromEnded?: boolean;
    random?: ShuffleRandomFn;
  }
): number {
  const base = normalizeQueueState(state);
  const len = base.queue.length;
  if (len === 0) return -1;

  const repeatMode: RepeatMode = options?.repeatMode ?? 'off';
  const isShuffle = Boolean(options?.isShuffle);
  const fromEnded = options?.fromEnded ?? true;
  const random = options?.random ?? Math.random;

  if (repeatMode === 'one' && fromEnded) {
    if (isValidQueueIndex(base.queueIndex, len) && isTrackPlayable(base.queue[base.queueIndex])) {
      return base.queueIndex;
    }
    return -1;
  }

  const playableIndices: number[] = [];
  for (let i = 0; i < len; i++) {
    if (isTrackPlayable(base.queue[i])) {
      playableIndices.push(i);
    }
  }
  if (playableIndices.length === 0) {
    return -1;
  }

  if (isShuffle) {
    const otherPlayable = isValidQueueIndex(base.queueIndex, len)
      ? playableIndices.filter((i) => i !== base.queueIndex)
      : playableIndices;

    if (otherPlayable.length > 0) {
      const pickPos = Math.floor(clampRandomUnit(random) * otherPlayable.length);
      return otherPlayable[pickPos];
    }

    // Only one playable track exists and it is currently active
    return repeatMode === 'all' ? playableIndices[0] : -1;
  }

  const searchStart = isValidQueueIndex(base.queueIndex, len) ? base.queueIndex + 1 : 0;
  const forwardMatch = findFirstPlayableIndex(base.queue, searchStart, len);
  if (forwardMatch !== -1) {
    return forwardMatch;
  }

  if (repeatMode === 'all') {
    const wrapLimit = isValidQueueIndex(base.queueIndex, len) ? base.queueIndex + 1 : len;
    return findFirstPlayableIndex(base.queue, 0, wrapLimit);
  }

  return -1;
}

/**
 * Computes the previous playable index in the queue respecting `repeatMode`
 * and unplayable track skipping. Returns `-1` when no playable track exists.
 */
export function resolvePrevIndex(
  state: QueueState,
  options?: {
    repeatMode?: RepeatMode;
  }
): number {
  const base = normalizeQueueState(state);
  const len = base.queue.length;
  if (len === 0) return -1;

  const repeatMode: RepeatMode = options?.repeatMode ?? 'off';

  if (!isValidQueueIndex(base.queueIndex, len)) {
    return repeatMode === 'all'
      ? findLastPlayableIndex(base.queue, len - 1, 0)
      : findFirstPlayableIndex(base.queue, 0, len);
  }

  const backwardMatch = findLastPlayableIndex(base.queue, base.queueIndex - 1, 0);
  if (backwardMatch !== -1) {
    return backwardMatch;
  }

  if (repeatMode === 'all') {
    return findLastPlayableIndex(base.queue, len - 1, base.queueIndex);
  }

  if (isTrackPlayable(base.queue[base.queueIndex])) {
    return base.queueIndex;
  }

  return findFirstPlayableIndex(base.queue, 0, len);
}

/**
 * Updates every occurrence of `updatedTrack.id` in the queue using the authoritative
 * Track payload (stripped of `cover_path` per P233-04) without changing queue order or `queueIndex`.
 */
export function syncTrackInQueue(
  state: QueueState,
  updatedTrack: Track
): { state: QueueState; changed: boolean } {
  if (!updatedTrack || !updatedTrack.id || state.queue.length === 0) {
    return { state, changed: false };
  }

  const lightweightTrack = stripTrackCoverForQueue(updatedTrack);
  let matched = false;
  const nextQueue = state.queue.map((item) => {
    if (item.id === lightweightTrack.id) {
      matched = true;
      return lightweightTrack;
    }
    return item;
  });

  if (!matched) {
    return { state, changed: false };
  }

  return {
    state: {
      queue: nextQueue,
      queueIndex: state.queueIndex,
    },
    changed: true,
  };
}

/**
 * Removes all occurrences of deleted track IDs from the queue.
 * - If the deleted track matches the active track (`currentTrackId` or `queue[queueIndex]`),
 *   stops playback (`queueIndex = -1`, `stopCurrentPlayback = true`) and never auto-plays next.
 * - Otherwise preserves current playback uninterrupted and shifts `queueIndex` cleanly.
 */
export function removeDeletedTracksFromQueue(
  state: QueueState,
  deletedTrackIds: readonly string[],
  currentTrackId?: string | null
): { state: QueueState; stopCurrentPlayback: boolean; changed: boolean } {
  const deletedSet = new Set(
    deletedTrackIds.filter((id): id is string => typeof id === 'string' && id.length > 0)
  );
  if (deletedSet.size === 0) {
    return { state, stopCurrentPlayback: false, changed: false };
  }

  const hasValidActiveIndex = isValidQueueIndex(state.queueIndex, state.queue.length);
  const activeQueueTrackId = hasValidActiveIndex ? state.queue[state.queueIndex].id : null;
  const stopCurrentPlayback = Boolean(
    (currentTrackId && deletedSet.has(currentTrackId)) ||
      (activeQueueTrackId && deletedSet.has(activeQueueTrackId))
  );

  const nextQueue: Track[] = [];
  let keptBeforeActive = 0;
  let removedAny = false;

  for (let i = 0; i < state.queue.length; i++) {
    const item = state.queue[i];
    if (deletedSet.has(item.id)) {
      removedAny = true;
      continue;
    }
    if (!stopCurrentPlayback && hasValidActiveIndex && i < state.queueIndex) {
      keptBeforeActive += 1;
    }
    nextQueue.push(stripTrackCoverForQueue(item));
  }

  const nextQueueIndex = stopCurrentPlayback
    ? -1
    : hasValidActiveIndex
      ? keptBeforeActive
      : -1;

  const changed = removedAny || nextQueueIndex !== state.queueIndex;
  if (!changed) {
    return { state, stopCurrentPlayback, changed: false };
  }

  return {
    state: {
      queue: nextQueue,
      queueIndex: nextQueueIndex,
    },
    stopCurrentPlayback,
    changed: true,
  };
}

/**
 * Reconciles `queue` and active track against fresh database records after a library
 * rescan or integrity check, updating surviving tracks and stopping/removing disappeared ones.
 */
export function reconcileQueueWithLibrary(
  state: QueueState,
  queriedTrackIds: ReadonlySet<string>,
  freshTracksById: ReadonlyMap<string, Track>,
  currentTrackId?: string | null
): {
  state: QueueState;
  nextCurrentTrack: Track | null;
  stopCurrentPlayback: boolean;
  queueChanged: boolean;
} {
  const currentWasQueried =
    typeof currentTrackId === 'string' && currentTrackId.length > 0 && queriedTrackIds.has(currentTrackId);
  const freshCurrent = currentWasQueried ? freshTracksById.get(currentTrackId) : undefined;
  const currentMissing = currentWasQueried && !freshCurrent;

  const hasValidActiveIndex = isValidQueueIndex(state.queueIndex, state.queue.length);
  const activeQueueId = hasValidActiveIndex ? state.queue[state.queueIndex].id : null;
  const activeQueueMissing = Boolean(
    activeQueueId && queriedTrackIds.has(activeQueueId) && !freshTracksById.has(activeQueueId)
  );
  const stopCurrentPlayback = currentMissing || activeQueueMissing;

  const nextCurrentTrack =
    !stopCurrentPlayback && freshCurrent ? stripTrackCoverForQueue(freshCurrent) : null;

  const nextQueue: Track[] = [];
  let keptBeforeActive = 0;
  let queueChanged = false;

  for (let i = 0; i < state.queue.length; i++) {
    const item = state.queue[i];
    if (queriedTrackIds.has(item.id)) {
      const freshItem = freshTracksById.get(item.id);
      if (!freshItem) {
        queueChanged = true;
        continue;
      }
      const stripped = stripTrackCoverForQueue(freshItem);
      if (stripped !== item) {
        queueChanged = true;
      }
      if (!stopCurrentPlayback && hasValidActiveIndex && i < state.queueIndex) {
        keptBeforeActive += 1;
      }
      nextQueue.push(stripped);
    } else {
      if (!stopCurrentPlayback && hasValidActiveIndex && i < state.queueIndex) {
        keptBeforeActive += 1;
      }
      nextQueue.push(item);
    }
  }

  const nextQueueIndex = stopCurrentPlayback
    ? -1
    : hasValidActiveIndex
      ? keptBeforeActive
      : -1;

  if (nextQueueIndex !== state.queueIndex) {
    queueChanged = true;
  }

  return {
    state: queueChanged ? { queue: nextQueue, queueIndex: nextQueueIndex } : state,
    nextCurrentTrack,
    stopCurrentPlayback,
    queueChanged,
  };
}


