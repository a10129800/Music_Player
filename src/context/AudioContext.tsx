import React, { createContext, useContext, useEffect, useRef, useState } from 'react';
import { invoke } from '@tauri-apps/api/core';
import { convertFileSrc } from '@tauri-apps/api/core';
import { EQBand, RepeatMode, Track } from '../types';
import {
  EMPTY_QUEUE_STATE,
  QueueState,
  appendTracksToQueue,
  playIndexInQueue,
  playTrackInQueue,
  reconcileQueueWithLibrary,
  removeDeletedTracksFromQueue,
  removeQueueItem,
  reorderQueueItem,
  resolveNextIndex,
  resolvePrevIndex,
  stripTrackCoverForQueue,
  syncTrackInQueue,
} from '../utils/playbackQueue';
import {
  PlaybackErrorInfo,
  loadAudioSourceWithRaceGuard,
} from '../utils/playbackController';

const DEFAULT_EQ_FREQS = [32, 64, 125, 250, 500, 1000, 2000, 4000, 8000, 16000];

export type EqPresetName = 'flat' | 'bass' | 'vocal' | 'treble';

export const EQ_PRESET_GAINS: Record<EqPresetName, readonly number[]> = {
  flat: [0, 0, 0, 0, 0, 0, 0, 0, 0, 0],
  bass: [6, 5, 4, 2, 0, 0, 0, 0, 1, 1],
  vocal: [-2, -1, 0, 3, 5, 4, 3, 1, 0, 0],
  treble: [-1, -1, 0, 0, 1, 2, 4, 5, 6, 7],
};

/**
 * Computes the effective gain (in dB) applied to a filter band given EQ enable and Bit-Perfect state.
 */
export function resolveEffectiveEqBandGain(params: {
  gain: number;
  eqEnabled: boolean;
  bitPerfectMode: boolean;
}): number {
  if (params.bitPerfectMode || !params.eqEnabled) {
    return 0;
  }
  return Number.isFinite(params.gain) ? params.gain : 0;
}

/**
 * Resolves the next EQ bands and `eqEnabled` state when applying a preset.
 * Non-flat presets (`bass`, `vocal`, `treble`) automatically enable EQ; `flat` zeroes all bands
 * while keeping the current enable/bypass mode consistent.
 */
export function resolveEqPresetUpdate(
  preset: EqPresetName,
  currentBands: readonly EQBand[],
  currentEqEnabled: boolean
): { bands: EQBand[]; eqEnabled: boolean } {
  const presetGains = EQ_PRESET_GAINS[preset] ?? EQ_PRESET_GAINS.flat;
  const bands = currentBands.map((band, i) => ({
    ...band,
    gain: presetGains[i] ?? 0,
  }));
  return {
    bands,
    eqEnabled: preset === 'flat' ? currentEqEnabled : true,
  };
}

/**
 * Applies target EQ gains across filter nodes, using smooth `setTargetAtTime` transitions when available.
 */
export function applyEqFiltersGain(
  filters: ReadonlyArray<{
    gain: {
      value: number;
      cancelScheduledValues?: (cancelTime: number) => unknown;
      setTargetAtTime?: (target: number, startTime: number, timeConstant: number) => unknown;
    };
  }>,
  eqBands: readonly EQBand[],
  eqEnabled: boolean,
  bitPerfectMode: boolean,
  currentTimeSec?: number
): number[] {
  const applied: number[] = [];
  filters.forEach((filter, i) => {
    const targetGain = resolveEffectiveEqBandGain({
      gain: eqBands[i]?.gain ?? 0,
      eqEnabled,
      bitPerfectMode,
    });
    applied.push(targetGain);
    if (typeof filter.gain.setTargetAtTime === 'function' && typeof currentTimeSec === 'number') {
      filter.gain.cancelScheduledValues?.(currentTimeSec);
      filter.gain.setTargetAtTime(targetGain, currentTimeSec, 0.015);
    } else {
      filter.gain.value = targetGain;
    }
  });
  return applied;
}

export interface WebAudioGraphRefs {
  audioCtxRef: { current: AudioContext | null };
  sourceNodeRef: { current: MediaElementAudioSourceNode | null };
  filtersRef: { current: BiquadFilterNode[] };
  gainNodeRef: { current: GainNode | null };
}

function safeDisconnectNode(node: { disconnect?: () => void } | null | undefined): void {
  if (!node || typeof node.disconnect !== 'function') return;
  try {
    node.disconnect();
  } catch {
    // Ignore disconnect errors on already-detached or closed nodes
  }
}

/**
 * Initializes or recovers the Web Audio graph safely under Web Audio API constraints:
 * - An `HTMLAudioElement` can only ever be bound to one `MediaElementAudioSourceNode`.
 * - Once `createMediaElementSource` succeeds, both `ctx` and `source` are permanently retained
 *   (never closed/discarded on partial node errors) and connected directly to `ctx.destination`
 *   as a safe passthrough fallback if FilterNode/GainNode setup fails.
 * - Subsequent retries reuse the retained `ctx` & `source`, disconnect any passthrough/partial edges
 *   to avoid duplicate parallel connections, and rebuild the full EQ + Gain chain.
 */
export function buildWebAudioGraphAtomically(
  audio: HTMLAudioElement,
  refs: WebAudioGraphRefs,
  createContext: () => AudioContext,
  options: {
    eqBands: readonly EQBand[];
    eqEnabled: boolean;
    bitPerfectMode: boolean;
    volume: number;
    isMuted: boolean;
    volumeNormalization: boolean;
  }
): boolean {
  if (
    refs.audioCtxRef.current &&
    refs.sourceNodeRef.current &&
    refs.filtersRef.current.length === DEFAULT_EQ_FREQS.length &&
    refs.gainNodeRef.current
  ) {
    return true;
  }

  let ctx = refs.audioCtxRef.current;
  let source = refs.sourceNodeRef.current;
  const createdNewCtx = !ctx;

  // Step 1: Ensure AudioContext & MediaElementAudioSourceNode exist (at most once per HTMLAudioElement)
  if (!ctx || !source) {
    let localCtx: AudioContext | null = ctx;
    try {
      if (!localCtx) {
        localCtx = createContext();
      }
      source = localCtx.createMediaElementSource(audio);
      // Commit permanently before building DSP nodes so source/ctx are never lost or closed on downstream failure
      ctx = localCtx;
      refs.audioCtxRef.current = ctx;
      refs.sourceNodeRef.current = source;
    } catch (e) {
      console.warn('Web Audio API routing fallback to HTML5 Audio:', e);
      // Safe to close only if MediaElementAudioSource creation itself did not succeed
      if (createdNewCtx && localCtx && !refs.sourceNodeRef.current) {
        localCtx.close?.().catch(() => {});
        refs.audioCtxRef.current = null;
      }
      refs.filtersRef.current = [];
      refs.gainNodeRef.current = null;
      return false;
    }
  }

  // Step 2: Build or rebuild Filters + Gain on the retained AudioContext & SourceNode
  let filters: BiquadFilterNode[] = [];
  let gain: GainNode | null = null;
  try {
    // Clear any prior fallback passthrough or partial filter/gain wiring before reconnecting
    safeDisconnectNode(source);
    for (const prevFilter of refs.filtersRef.current) {
      safeDisconnectNode(prevFilter);
    }
    safeDisconnectNode(refs.gainNodeRef.current);
    refs.filtersRef.current = [];
    refs.gainNodeRef.current = null;

    filters = DEFAULT_EQ_FREQS.map((freq, i) => {
      const filter = ctx!.createBiquadFilter();
      if (i === 0) {
        filter.type = 'lowshelf';
      } else if (i === DEFAULT_EQ_FREQS.length - 1) {
        filter.type = 'highshelf';
      } else {
        filter.type = 'peaking';
        filter.Q.value = 1.4;
      }
      filter.frequency.value = freq;
      filter.gain.value = resolveEffectiveEqBandGain({
        gain: options.eqBands[i]?.gain ?? 0,
        eqEnabled: options.eqEnabled,
        bitPerfectMode: options.bitPerfectMode,
      });
      return filter;
    });

    gain = ctx.createGain();
    const targetVol = options.isMuted ? 0 : options.volume;
    const finalGain =
      options.volumeNormalization && !options.bitPerfectMode
        ? Math.min(1.0, targetVol * 1.15)
        : targetVol;
    gain.gain.value = finalGain;

    let lastNode: AudioNode = source;
    for (const f of filters) {
      lastNode.connect(f);
      lastNode = f;
    }
    lastNode.connect(gain);
    gain.connect(ctx.destination);

    refs.filtersRef.current = filters;
    refs.gainNodeRef.current = gain;
    return true;
  } catch (e) {
    console.warn('Web Audio DSP setup failed; routing direct passthrough to destination:', e);
    safeDisconnectNode(source);
    for (const f of filters) {
      safeDisconnectNode(f);
    }
    safeDisconnectNode(gain);
    refs.filtersRef.current = [];
    refs.gainNodeRef.current = null;

    // Keep audio audible via single direct connection while retaining ctx & source for retry
    try {
      source.connect(ctx.destination);
    } catch (passthroughErr) {
      console.warn('Web Audio direct passthrough fallback failed:', passthroughErr);
    }
    return false;
  }
}

export interface PlaybackSyncControllerDeps {
  queueStateRef: { current: QueueState };
  currentTrackRef: { current: Track | null };
  playbackSyncEpochRef: { current: number };
  commitQueueState: (nextState: QueueState) => QueueState;
  setCurrentTrackSynced: (track: Track | null) => void;
  stopPlaybackAndClearTrack: () => void;
  fetchTracksByIds: (trackIds: string[]) => Promise<Track[]>;
}

/**
 * Coordinates track metadata/favorite syncing, library deletions, restore resets,
 * and database reconciliation with monotonic `playbackSyncEpochRef` invalidation
 * so stale reconciliation responses never overwrite newer metadata or favorite updates.
 */
export function createPlaybackSyncController(deps: PlaybackSyncControllerDeps) {
  const applyTrackSync = (nextTrack: Track) => {
    deps.playbackSyncEpochRef.current += 1;
    const lightweight = stripTrackCoverForQueue(nextTrack);
    const queueSync = syncTrackInQueue(deps.queueStateRef.current, lightweight);
    if (queueSync.changed) {
      deps.commitQueueState(queueSync.state);
    }
    if (deps.currentTrackRef.current?.id === lightweight.id) {
      deps.setCurrentTrackSynced(lightweight);
    }
  };

  const syncTrackMetadata = (updatedTrack: Track) => {
    if (!updatedTrack?.id) return;
    applyTrackSync(updatedTrack);
  };

  const syncTrackFavorite = (trackId: string, isFavorite: boolean) => {
    if (!trackId) return;
    const queueMatch = deps.queueStateRef.current.queue.find((t) => t.id === trackId);
    const baseTrack =
      deps.currentTrackRef.current?.id === trackId ? deps.currentTrackRef.current : queueMatch;
    if (!baseTrack) return;
    applyTrackSync({
      ...baseTrack,
      is_favorite: isFavorite,
    });
  };

  const handleTracksDeleted = (deletedTrackIds: readonly string[]) => {
    if (deletedTrackIds.length === 0) return;
    deps.playbackSyncEpochRef.current += 1;
    const res = removeDeletedTracksFromQueue(
      deps.queueStateRef.current,
      deletedTrackIds,
      deps.currentTrackRef.current?.id ?? null
    );
    if (res.changed) {
      deps.commitQueueState(res.state);
    }
    if (res.stopCurrentPlayback) {
      deps.stopPlaybackAndClearTrack();
    }
  };

  const resetPlaybackForRestore = () => {
    deps.playbackSyncEpochRef.current += 1;
    deps.stopPlaybackAndClearTrack();
    deps.commitQueueState(EMPTY_QUEUE_STATE);
  };

  const refreshPlaybackFromDatabase = async () => {
    const idSet = new Set<string>();
    if (deps.currentTrackRef.current?.id) {
      idSet.add(deps.currentTrackRef.current.id);
    }
    for (const item of deps.queueStateRef.current.queue) {
      if (item.id) idSet.add(item.id);
    }
    if (idSet.size === 0) return;

    const capturedEpoch = deps.playbackSyncEpochRef.current;
    const activeIds = Array.from(idSet);
    const queriedSet = new Set(activeIds);

    try {
      const freshTracks = await deps.fetchTracksByIds(activeIds);
      if (capturedEpoch !== deps.playbackSyncEpochRef.current) {
        return;
      }

      const freshById = new Map<string, Track>(freshTracks.map((t) => [t.id, t]));
      const reconciled = reconcileQueueWithLibrary(
        deps.queueStateRef.current,
        queriedSet,
        freshById,
        deps.currentTrackRef.current?.id ?? null
      );
      if (reconciled.queueChanged) {
        deps.commitQueueState(reconciled.state);
      }
      if (reconciled.stopCurrentPlayback) {
        deps.stopPlaybackAndClearTrack();
      } else if (
        reconciled.nextCurrentTrack &&
        deps.currentTrackRef.current?.id === reconciled.nextCurrentTrack.id
      ) {
        deps.setCurrentTrackSynced(reconciled.nextCurrentTrack);
      }
    } catch (err) {
      console.error('Failed to reconcile playback state from database:', err);
    }
  };

  return {
    applyTrackSync,
    syncTrackMetadata,
    syncTrackFavorite,
    handleTracksDeleted,
    resetPlaybackForRestore,
    refreshPlaybackFromDatabase,
  };
}

interface AudioContextType {
  currentTrack: Track | null;
  isPlaying: boolean;
  currentTime: number;
  duration: number;
  volume: number;
  isMuted: boolean;
  repeatMode: RepeatMode;
  isShuffle: boolean;
  queue: Track[];
  queueIndex: number;
  abLoop: { a: number | null; b: number | null; active: boolean };
  eqBands: EQBand[];
  eqEnabled: boolean;
  bitPerfectMode: boolean;
  volumeNormalization: boolean;
  isExpanded: boolean;
  isFullScreen: boolean;
  playbackError: PlaybackErrorInfo | null;
  playTrack: (track: Track, newQueue?: Track[]) => void;
  playQueueIndex: (index: number) => void;
  togglePlay: () => void;
  pause: () => void;
  resume: () => void;
  seek: (seconds: number) => void;
  nextTrack: () => void;
  prevTrack: () => void;
  setVolume: (vol: number) => void;
  toggleMute: () => void;
  setRepeatMode: (mode: RepeatMode) => void;
  toggleShuffle: () => void;
  setAbPointA: () => void;
  setAbPointB: () => void;
  clearAbLoop: () => void;
  setEqGain: (index: number, gain: number) => void;
  applyEqPreset: (preset: EqPresetName) => void;
  toggleEq: () => void;
  toggleBitPerfect: () => void;
  toggleVolumeNormalization: () => void;
  setIsExpanded: (expanded: boolean) => void;
  setIsFullScreen: (fullscreen: boolean) => void;
  addToQueue: (track: Track) => void;
  addTracksToQueue: (tracks: Track[]) => number;
  removeFromQueue: (index: number) => void;
  reorderQueue: (fromIndex: number, toIndex: number) => void;
  syncTrackMetadata: (updatedTrack: Track) => void;
  syncTrackFavorite: (trackId: string, isFavorite: boolean) => void;
  handleTracksDeleted: (deletedTrackIds: readonly string[]) => void;
  resetPlaybackForRestore: () => void;
  refreshPlaybackFromDatabase: () => Promise<void>;
  clearPlaybackError: () => void;
}

const AudioContext = createContext<AudioContextType | null>(null);

export const AudioProvider: React.FC<{ children: React.ReactNode }> = ({ children }) => {
  const [currentTrack, setCurrentTrack] = useState<Track | null>(null);
  const [isPlaying, setIsPlaying] = useState(false);
  const [currentTime, setCurrentTime] = useState(0);
  const [duration, setDuration] = useState(0);
  const [volume, setVolumeState] = useState(0.85);
  const [isMuted, setIsMuted] = useState(false);
  const [repeatMode, setRepeatModeState] = useState<RepeatMode>('off');
  const [isShuffle, setIsShuffle] = useState(false);
  const [queueState, setQueueState] = useState<QueueState>(EMPTY_QUEUE_STATE);
  const [abLoop, setAbLoop] = useState<{ a: number | null; b: number | null; active: boolean }>({
    a: null,
    b: null,
    active: false,
  });
  const [eqBands, setEqBands] = useState<EQBand[]>(
    DEFAULT_EQ_FREQS.map((freq) => ({ freq, gain: 0 }))
  );
  const [eqEnabled, setEqEnabled] = useState(false);
  const [bitPerfectMode, setBitPerfectMode] = useState(false);
  const [volumeNormalization, setVolumeNormalization] = useState(false);
  const [isExpanded, setIsExpanded] = useState(false);
  const [isFullScreen, setIsFullScreen] = useState(false);
  const [playbackError, setPlaybackError] = useState<PlaybackErrorInfo | null>(null);

  const audioRef = useRef<HTMLAudioElement | null>(null);
  const audioCtxRef = useRef<AudioContext | null>(null);
  const sourceNodeRef = useRef<MediaElementAudioSourceNode | null>(null);
  const filtersRef = useRef<BiquadFilterNode[]>([]);
  const gainNodeRef = useRef<GainNode | null>(null);
  const lastRecordTimeRef = useRef<number>(0);
  const playbackReqIdRef = useRef<number>(0);
  const playbackSyncEpochRef = useRef<number>(0);
  const hasLoadedSourceRef = useRef<boolean>(false);

  // Synchronously mirrored refs so audio event listeners & async callbacks never see stale closures
  const queueStateRef = useRef<QueueState>(EMPTY_QUEUE_STATE);
  const currentTrackRef = useRef<Track | null>(null);
  const repeatModeRef = useRef<RepeatMode>('off');
  const isShuffleRef = useRef<boolean>(false);
  const abLoopRef = useRef<{ a: number | null; b: number | null; active: boolean }>({
    a: null,
    b: null,
    active: false,
  });
  const volumeRef = useRef<number>(0.85);
  const isMutedRef = useRef<boolean>(false);
  const eqBandsRef = useRef<EQBand[]>(eqBands);
  const eqEnabledRef = useRef<boolean>(false);
  const bitPerfectModeRef = useRef<boolean>(false);
  const volumeNormalizationRef = useRef<boolean>(false);

  const commitQueueState = (nextState: QueueState): QueueState => {
    queueStateRef.current = nextState;
    setQueueState(nextState);
    return nextState;
  };

  const setCurrentTrackSynced = (track: Track | null) => {
    currentTrackRef.current = track;
    setCurrentTrack(track);
  };

  const setAbLoopSynced = (next: { a: number | null; b: number | null; active: boolean }) => {
    abLoopRef.current = next;
    setAbLoop(next);
  };

  const setRepeatMode = (mode: RepeatMode) => {
    repeatModeRef.current = mode;
    setRepeatModeState(mode);
  };

  // Setup Web Audio graph on first user interaction (bound permanently to the single Audio element)
  const ensureAudioGraph = async () => {
    const audio = audioRef.current;
    if (!audio) return;

    if (
      !audioCtxRef.current ||
      !sourceNodeRef.current ||
      filtersRef.current.length !== DEFAULT_EQ_FREQS.length ||
      !gainNodeRef.current
    ) {
      buildWebAudioGraphAtomically(
        audio,
        {
          audioCtxRef,
          sourceNodeRef,
          filtersRef,
          gainNodeRef,
        },
        () => {
          const AudioCtx =
            window.AudioContext ||
            (window as unknown as { webkitAudioContext: typeof AudioContext }).webkitAudioContext;
          return new AudioCtx();
        },
        {
          eqBands: eqBandsRef.current,
          eqEnabled: eqEnabledRef.current,
          bitPerfectMode: bitPerfectModeRef.current,
          volume: volumeRef.current,
          isMuted: isMutedRef.current,
          volumeNormalization: volumeNormalizationRef.current,
        }
      );
    }

    if (audioCtxRef.current?.state === 'suspended') {
      await audioCtxRef.current.resume();
    }
  };

  const clearPlaybackError = () => {
    setPlaybackError(null);
  };

  const loadAndPlayAudio = async (track: Track) => {
    const reqId = ++playbackReqIdRef.current;
    const audio = audioRef.current;
    if (!audio) return;

    await loadAudioSourceWithRaceGuard(
      reqId,
      () => playbackReqIdRef.current,
      track,
      convertFileSrc,
      {
        pauseAndReset: () => {
          hasLoadedSourceRef.current = false;
          const el = audioRef.current;
          if (!el) return;
          el.pause();
          el.removeAttribute('src');
          el.load();
          setCurrentTime(0);
          setDuration(0);
        },
        ensureAudioGraph,
        setSourceAndPlay: async (src: string) => {
          const el = audioRef.current;
          if (!el) {
            throw new Error('Audio element unmounted');
          }
          el.src = src;
          el.defaultPlaybackRate = 1.0;
          el.playbackRate = 1.0;
          await el.play();
          if (reqId === playbackReqIdRef.current) {
            hasLoadedSourceRef.current = true;
          }
        },
        readFallbackBase64: (filePath: string) =>
          invoke<string>('read_audio_file_base64', { filePath }),
        clearSource: () => {
          hasLoadedSourceRef.current = false;
          const el = audioRef.current;
          if (!el) return;
          el.pause();
          el.removeAttribute('src');
          el.load();
          setCurrentTime(0);
          setDuration(0);
        },
        setPlayingState: setIsPlaying,
        onPlaybackError: (err) => setPlaybackError(err),
      }
    ).catch((unexpectedErr) => {
      if (reqId !== playbackReqIdRef.current) return;
      console.error('Unexpected playback load failure:', unexpectedErr);
      hasLoadedSourceRef.current = false;
      setIsPlaying(false);
      setPlaybackError({
        code: 'load_failed',
        trackTitle: track.title,
        detail: unexpectedErr instanceof Error ? unexpectedErr.message : String(unexpectedErr),
      });
    });
  };

  const startPlayingTrack = (track: Track, options?: { recordStart?: boolean }) => {
    setPlaybackError(null);
    setCurrentTrackSynced(track);
    setAbLoopSynced({ a: null, b: null, active: false });
    void loadAndPlayAudio(track);

    if (options?.recordStart) {
      const now = Date.now();
      if (now - lastRecordTimeRef.current > 3000) {
        lastRecordTimeRef.current = now;
        invoke('record_playback', {
          trackId: track.id,
          durationPlayedMs: 0,
          completed: false,
        }).catch(console.error);
      }
    }
  };

  const stopPlaybackAndClearTrack = () => {
    playbackReqIdRef.current += 1;
    hasLoadedSourceRef.current = false;
    const el = audioRef.current;
    if (el) {
      el.pause();
      el.removeAttribute('src');
      el.load();
    }
    setCurrentTime(0);
    setDuration(0);
    setIsPlaying(false);
    setPlaybackError(null);
    setCurrentTrackSynced(null);
    setAbLoopSynced({ a: null, b: null, active: false });
  };

  const advanceNext = (fromEnded: boolean) => {
    const curState = queueStateRef.current;
    const nextIdx = resolveNextIndex(curState, {
      repeatMode: repeatModeRef.current,
      isShuffle: isShuffleRef.current,
      fromEnded,
    });
    if (nextIdx < 0) {
      if (fromEnded) {
        setIsPlaying(false);
      }
      return;
    }
    const nextT = curState.queue[nextIdx];
    if (!nextT) return;

    commitQueueState({
      queue: curState.queue,
      queueIndex: nextIdx,
    });
    startPlayingTrack(nextT, { recordStart: false });
  };

  // Initialize a single persistent Audio element once on mount
  useEffect(() => {
    const audio = new Audio();
    audio.crossOrigin = 'anonymous';
    audio.volume = isMutedRef.current ? 0 : volumeRef.current;
    audio.defaultPlaybackRate = 1.0;
    audio.playbackRate = 1.0;
    audioRef.current = audio;

    const onTimeUpdate = () => {
      const cur = audio.currentTime;
      setCurrentTime(cur);

      const loop = abLoopRef.current;
      if (loop.active && loop.b !== null && loop.a !== null && cur >= loop.b) {
        audio.currentTime = loop.a;
        setCurrentTime(loop.a);
      }
    };

    const onLoadedMetadata = () => {
      setDuration(Number.isFinite(audio.duration) ? audio.duration : 0);
    };

    const onEnded = () => {
      const finishedTrack = currentTrackRef.current;
      if (finishedTrack) {
        invoke('record_playback', {
          trackId: finishedTrack.id,
          durationPlayedMs: Math.round((audio.currentTime || 0) * 1000),
          completed: true,
        }).catch(console.error);
      }

      if (repeatModeRef.current === 'one') {
        const replayIdx = resolveNextIndex(queueStateRef.current, {
          repeatMode: 'one',
          isShuffle: isShuffleRef.current,
          fromEnded: true,
        });
        if (replayIdx >= 0) {
          const replayReqId = playbackReqIdRef.current;
          audio.currentTime = 0;
          setCurrentTime(0);
          audio.play().catch((err) => {
            if (replayReqId !== playbackReqIdRef.current) return;
            console.error('Failed to replay track on loop:', err);
            setIsPlaying(false);
            setPlaybackError({
              code: 'resume_failed',
              trackTitle: currentTrackRef.current?.title,
              detail: err instanceof Error ? err.message : String(err),
            });
          });
          return;
        }
      }

      advanceNext(true);
    };

    const onPlay = () => setIsPlaying(true);
    const onPause = () => setIsPlaying(false);

    audio.addEventListener('timeupdate', onTimeUpdate);
    audio.addEventListener('loadedmetadata', onLoadedMetadata);
    audio.addEventListener('ended', onEnded);
    audio.addEventListener('play', onPlay);
    audio.addEventListener('pause', onPause);

    return () => {
      playbackReqIdRef.current += 1;
      audio.pause();
      audio.removeEventListener('timeupdate', onTimeUpdate);
      audio.removeEventListener('loadedmetadata', onLoadedMetadata);
      audio.removeEventListener('ended', onEnded);
      audio.removeEventListener('play', onPlay);
      audio.removeEventListener('pause', onPause);
      if (audioRef.current === audio) {
        audioRef.current = null;
      }
      if (audioCtxRef.current) {
        audioCtxRef.current.close().catch(() => {});
        audioCtxRef.current = null;
        sourceNodeRef.current = null;
        filtersRef.current = [];
        gainNodeRef.current = null;
      }
    };
  }, []);

  // Sync EQ gains
  useEffect(() => {
    eqBandsRef.current = eqBands;
    eqEnabledRef.current = eqEnabled;
    bitPerfectModeRef.current = bitPerfectMode;
    if (!filtersRef.current.length) return;

    const ctx = audioCtxRef.current;
    if (ctx && ctx.state === 'suspended' && audioRef.current && !audioRef.current.paused) {
      ctx.resume().catch(() => {});
    }

    applyEqFiltersGain(
      filtersRef.current,
      eqBands,
      eqEnabled,
      bitPerfectMode,
      ctx?.currentTime
    );
  }, [eqBands, eqEnabled, bitPerfectMode]);

  // Sync Volume
  useEffect(() => {
    volumeRef.current = volume;
    isMutedRef.current = isMuted;
    volumeNormalizationRef.current = volumeNormalization;
    bitPerfectModeRef.current = bitPerfectMode;
    if (!audioRef.current) return;
    const targetVol = isMuted ? 0 : volume;
    audioRef.current.volume = targetVol;
    if (gainNodeRef.current) {
      let finalGain = targetVol;
      if (volumeNormalization && !bitPerfectMode) {
        finalGain = Math.min(1.0, targetVol * 1.15);
      }
      gainNodeRef.current.gain.value = finalGain;
    }
  }, [volume, isMuted, volumeNormalization, bitPerfectMode]);

  const playTrack = (track: Track, newQueue?: Track[]) => {
    const res = playTrackInQueue(queueStateRef.current, track, newQueue);
    if (!res.targetTrack) {
      setPlaybackError({
        code: 'track_unplayable',
        trackTitle: track.title,
      });
      return;
    }
    commitQueueState(res.state);
    startPlayingTrack(res.targetTrack, { recordStart: true });
  };

  const playQueueIndex = (index: number) => {
    const res = playIndexInQueue(queueStateRef.current, index);
    if (!res.targetTrack) {
      const candidate = queueStateRef.current.queue[index];
      setPlaybackError({
        code: 'track_unplayable',
        trackTitle: candidate?.title,
      });
      return;
    }
    commitQueueState(res.state);
    startPlayingTrack(res.targetTrack, { recordStart: true });
  };

  const resumeLoadedAudio = async () => {
    const el = audioRef.current;
    const track = currentTrackRef.current;
    if (!el || !track) return;

    setPlaybackError(null);
    if (!hasLoadedSourceRef.current || !el.getAttribute('src')) {
      await loadAndPlayAudio(track);
      return;
    }

    const reqId = playbackReqIdRef.current;
    try {
      if (audioCtxRef.current?.state === 'suspended') {
        await audioCtxRef.current.resume();
      }
      if (reqId !== playbackReqIdRef.current) return;
      await el.play();
    } catch (err) {
      if (reqId !== playbackReqIdRef.current) return;
      console.error('Failed to resume audio playback:', err);
      setIsPlaying(false);
      setPlaybackError({
        code: 'resume_failed',
        trackTitle: track.title,
        detail: err instanceof Error ? err.message : String(err),
      });
    }
  };

  const togglePlay = () => {
    if (!audioRef.current || !currentTrackRef.current) return;
    if (isPlaying) {
      audioRef.current.pause();
    } else {
      void resumeLoadedAudio();
    }
  };

  const pause = () => audioRef.current?.pause();
  const resume = () => {
    if (!audioRef.current || !currentTrackRef.current) return;
    void resumeLoadedAudio();
  };

  const seek = (seconds: number) => {
    if (!audioRef.current) return;
    audioRef.current.currentTime = Math.max(0, Math.min(seconds, duration));
    setCurrentTime(audioRef.current.currentTime);
  };

  const nextTrack = () => {
    advanceNext(false);
  };

  const prevTrack = () => {
    if (!audioRef.current) return;
    if (audioRef.current.currentTime > 3) {
      audioRef.current.currentTime = 0;
      setCurrentTime(0);
      return;
    }
    const curState = queueStateRef.current;
    const prevIdx = resolvePrevIndex(curState, {
      repeatMode: repeatModeRef.current,
    });
    if (prevIdx < 0) return;
    const prevT = curState.queue[prevIdx];
    if (!prevT) return;

    commitQueueState({
      queue: curState.queue,
      queueIndex: prevIdx,
    });
    startPlayingTrack(prevT, { recordStart: false });
  };

  const setVolume = (vol: number) => {
    const clamped = Math.max(0, Math.min(1, vol));
    volumeRef.current = clamped;
    setVolumeState(clamped);
    if (isMutedRef.current && clamped > 0) {
      isMutedRef.current = false;
      setIsMuted(false);
    }
  };

  const toggleMute = () =>
    setIsMuted((m) => {
      const next = !m;
      isMutedRef.current = next;
      return next;
    });

  const toggleShuffle = () =>
    setIsShuffle((s) => {
      const next = !s;
      isShuffleRef.current = next;
      return next;
    });

  // A-B loop functions
  const setAbPointA = () => {
    const cur = audioRef.current?.currentTime ?? currentTime;
    const prev = abLoopRef.current;
    setAbLoopSynced({
      ...prev,
      a: cur,
      active: prev.b !== null && cur < prev.b,
    });
  };

  const setAbPointB = () => {
    const cur = audioRef.current?.currentTime ?? currentTime;
    const prev = abLoopRef.current;
    if (prev.a === null || cur <= prev.a) return;
    setAbLoopSynced({
      ...prev,
      b: cur,
      active: true,
    });
  };

  const clearAbLoop = () => {
    setAbLoopSynced({ a: null, b: null, active: false });
  };

  // EQ functions
  const setEqGain = (index: number, gain: number) => {
    setEqBands((prev) => {
      const next = [...prev];
      if (next[index]) {
        next[index] = { ...next[index], gain };
      }
      eqBandsRef.current = next;
      return next;
    });
  };

  const applyEqPreset = (preset: EqPresetName) => {
    if (bitPerfectModeRef.current) {
      return;
    }
    const resolved = resolveEqPresetUpdate(
      preset,
      eqBandsRef.current,
      eqEnabledRef.current
    );
    eqBandsRef.current = resolved.bands;
    eqEnabledRef.current = resolved.eqEnabled;
    setEqBands(resolved.bands);
    setEqEnabled(resolved.eqEnabled);
  };

  const toggleEq = () =>
    setEqEnabled((v) => {
      const next = !v;
      eqEnabledRef.current = next;
      return next;
    });

  const toggleBitPerfect = () =>
    setBitPerfectMode((v) => {
      const next = !v;
      bitPerfectModeRef.current = next;
      return next;
    });

  const toggleVolumeNormalization = () =>
    setVolumeNormalization((v) => {
      const next = !v;
      volumeNormalizationRef.current = next;
      return next;
    });

  // Queue functions
  const addTracksToQueue = (tracks: Track[]): number => {
    const res = appendTracksToQueue(queueStateRef.current, tracks);
    if (res.addedCount === 0) {
      return 0;
    }
    commitQueueState(res.state);
    return res.addedCount;
  };

  const addToQueue = (track: Track) => {
    addTracksToQueue([track]);
  };

  const removeFromQueue = (index: number) => {
    const prev = queueStateRef.current;
    if (!Number.isInteger(index) || index < 0 || index >= prev.queue.length) {
      return;
    }
    const res = removeQueueItem(prev, index, {
      repeatMode: repeatModeRef.current,
    });
    commitQueueState(res.state);
    if (res.activeTrackChanged) {
      if (res.targetTrack) {
        startPlayingTrack(res.targetTrack, { recordStart: false });
      } else {
        stopPlaybackAndClearTrack();
      }
    }
  };

  const reorderQueue = (fromIndex: number, toIndex: number) => {
    const prev = queueStateRef.current;
    if (
      !Number.isInteger(fromIndex) ||
      !Number.isInteger(toIndex) ||
      fromIndex < 0 ||
      fromIndex >= prev.queue.length ||
      toIndex < 0 ||
      toIndex >= prev.queue.length ||
      fromIndex === toIndex
    ) {
      return;
    }
    const next = reorderQueueItem(prev, fromIndex, toIndex);
    commitQueueState(next);
  };

  const {
    syncTrackMetadata,
    syncTrackFavorite,
    handleTracksDeleted,
    resetPlaybackForRestore,
    refreshPlaybackFromDatabase,
  } = createPlaybackSyncController({
    queueStateRef,
    currentTrackRef,
    playbackSyncEpochRef,
    commitQueueState,
    setCurrentTrackSynced,
    stopPlaybackAndClearTrack,
    fetchTracksByIds: (trackIds) =>
      invoke<Track[]>('get_tracks_by_ids_cmd', { trackIds, includeCovers: false }),
  });

  return (
    <AudioContext.Provider
      value={{
        currentTrack,
        isPlaying,
        currentTime,
        duration,
        volume,
        isMuted,
        repeatMode,
        isShuffle,
        queue: queueState.queue,
        queueIndex: queueState.queueIndex,
        abLoop,
        eqBands,
        eqEnabled,
        bitPerfectMode,
        volumeNormalization,
        isExpanded,
        isFullScreen,
        playbackError,
        playTrack,
        playQueueIndex,
        togglePlay,
        pause,
        resume,
        seek,
        nextTrack,
        prevTrack,
        setVolume,
        toggleMute,
        setRepeatMode,
        toggleShuffle,
        setAbPointA,
        setAbPointB,
        clearAbLoop,
        setEqGain,
        applyEqPreset,
        toggleEq,
        toggleBitPerfect,
        toggleVolumeNormalization,
        setIsExpanded,
        setIsFullScreen,
        addToQueue,
        addTracksToQueue,
        removeFromQueue,
        reorderQueue,
        syncTrackMetadata,
        syncTrackFavorite,
        handleTracksDeleted,
        resetPlaybackForRestore,
        refreshPlaybackFromDatabase,
        clearPlaybackError,
      }}
    >
      {children}
    </AudioContext.Provider>
  );
};

export const useAudio = () => {
  const context = useContext(AudioContext);
  if (!context) {
    throw new Error('useAudio must be used within an AudioProvider');
  }
  return context;
};
