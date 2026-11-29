import React, { createContext, useContext, useEffect, useRef, useState } from 'react';
import { invoke } from '@tauri-apps/api/core';
import { convertFileSrc } from '@tauri-apps/api/core';
import { EQBand, RepeatMode, Track } from '../types';

const DEFAULT_EQ_FREQS = [32, 64, 125, 250, 500, 1000, 2000, 4000, 8000, 16000];

interface AudioContextType {
  currentTrack: Track | null;
  isPlaying: boolean;
  currentTime: number;
  duration: number;
  volume: number;
  isMuted: boolean;
  playbackRate: number;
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
  playTrack: (track: Track, newQueue?: Track[]) => void;
  togglePlay: () => void;
  pause: () => void;
  resume: () => void;
  seek: (seconds: number) => void;
  nextTrack: () => void;
  prevTrack: () => void;
  setVolume: (vol: number) => void;
  toggleMute: () => void;
  setPlaybackRate: (rate: number) => void;
  setRepeatMode: (mode: RepeatMode) => void;
  toggleShuffle: () => void;
  setAbPointA: () => void;
  setAbPointB: () => void;
  clearAbLoop: () => void;
  setEqGain: (index: number, gain: number) => void;
  toggleEq: () => void;
  toggleBitPerfect: () => void;
  toggleVolumeNormalization: () => void;
  setIsExpanded: (expanded: boolean) => void;
  setIsFullScreen: (fullscreen: boolean) => void;
  addToQueue: (track: Track) => void;
  removeFromQueue: (index: number) => void;
  reorderQueue: (fromIndex: number, toIndex: number) => void;
}

const AudioContext = createContext<AudioContextType | null>(null);

export const AudioProvider: React.FC<{ children: React.ReactNode }> = ({ children }) => {
  const [currentTrack, setCurrentTrack] = useState<Track | null>(null);
  const [isPlaying, setIsPlaying] = useState(false);
  const [currentTime, setCurrentTime] = useState(0);
  const [duration, setDuration] = useState(0);
  const [volume, setVolumeState] = useState(0.85);
  const [isMuted, setIsMuted] = useState(false);
  const [playbackRate, setPlaybackRateState] = useState(1.0);
  const [repeatMode, setRepeatMode] = useState<RepeatMode>('off');
  const [isShuffle, setIsShuffle] = useState(false);
  const [queue, setQueue] = useState<Track[]>([]);
  const [queueIndex, setQueueIndex] = useState(-1);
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

  const audioRef = useRef<HTMLAudioElement | null>(null);
  const audioCtxRef = useRef<AudioContext | null>(null);
  const sourceNodeRef = useRef<MediaElementAudioSourceNode | null>(null);
  const filtersRef = useRef<BiquadFilterNode[]>([]);
  const gainNodeRef = useRef<GainNode | null>(null);
  const lastRecordTimeRef = useRef<number>(0);

  // Initialize Audio element and Web Audio API graph
  useEffect(() => {
    const audio = new Audio();
    audio.crossOrigin = 'anonymous';
    audioRef.current = audio;

    const onTimeUpdate = () => {
      const cur = audio.currentTime;
      setCurrentTime(cur);

      // A-B loop check
      if (abLoop.active && abLoop.b !== null && abLoop.a !== null) {
        if (cur >= abLoop.b) {
          audio.currentTime = abLoop.a;
        }
      }
    };

    const onLoadedMetadata = () => {
      setDuration(audio.duration || 0);
    };

    const onEnded = () => {
      if (currentTrack) {
        invoke('record_playback', {
          trackId: currentTrack.id,
          durationPlayedMs: Math.round(audio.currentTime * 1000),
          completed: true,
        }).catch(console.error);
      }

      if (repeatMode === 'one') {
        audio.currentTime = 0;
        audio.play().catch(console.error);
      } else {
        nextTrack();
      }
    };

    audio.addEventListener('timeupdate', onTimeUpdate);
    audio.addEventListener('loadedmetadata', onLoadedMetadata);
    audio.addEventListener('ended', onEnded);
    audio.addEventListener('play', () => setIsPlaying(true));
    audio.addEventListener('pause', () => setIsPlaying(false));

    return () => {
      audio.pause();
      audio.removeEventListener('timeupdate', onTimeUpdate);
      audio.removeEventListener('loadedmetadata', onLoadedMetadata);
      audio.removeEventListener('ended', onEnded);
    };
  }, [abLoop, repeatMode, currentTrack]);

  // Setup Web Audio graph on first user interaction
  const ensureAudioGraph = () => {
    if (!audioRef.current || audioCtxRef.current) return;

    try {
      const AudioCtx = window.AudioContext || (window as unknown as { webkitAudioContext: typeof AudioContext }).webkitAudioContext;
      const ctx = new AudioCtx();
      audioCtxRef.current = ctx;

      const source = ctx.createMediaElementSource(audioRef.current);
      sourceNodeRef.current = source;

      // 10-band EQ
      const filters = DEFAULT_EQ_FREQS.map((freq, i) => {
        const filter = ctx.createBiquadFilter();
        if (i === 0) {
          filter.type = 'lowshelf';
        } else if (i === DEFAULT_EQ_FREQS.length - 1) {
          filter.type = 'highshelf';
        } else {
          filter.type = 'peaking';
          filter.Q.value = 1.4;
        }
        filter.frequency.value = freq;
        filter.gain.value = 0;
        return filter;
      });
      filtersRef.current = filters;

      const gain = ctx.createGain();
      gain.gain.value = volume;
      gainNodeRef.current = gain;

      // Connect nodes: source -> filter0 -> filter1 ... -> filter9 -> gain -> destination
      let lastNode: AudioNode = source;
      for (const f of filters) {
        lastNode.connect(f);
        lastNode = f;
      }
      lastNode.connect(gain);
      gain.connect(ctx.destination);
    } catch (e) {
      console.warn('Web Audio API routing fallback to HTML5 Audio:', e);
    }
  };

  // Sync EQ gains
  useEffect(() => {
    if (!filtersRef.current.length) return;
    filtersRef.current.forEach((filter, i) => {
      if (bitPerfectMode || !eqEnabled) {
        filter.gain.value = 0;
      } else {
        filter.gain.value = eqBands[i]?.gain || 0;
      }
    });
  }, [eqBands, eqEnabled, bitPerfectMode]);

  // Sync Volume
  useEffect(() => {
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

  // Sync Playback Rate
  useEffect(() => {
    if (audioRef.current) {
      audioRef.current.playbackRate = playbackRate;
    }
  }, [playbackRate]);

  const loadAndPlayAudio = async (track: Track) => {
    if (!audioRef.current) return;
    if (track.status === 'missing') {
      console.warn(`曲目「${track.title}」音訊檔案已遺失，無法播放。`);
      setIsPlaying(false);
      return;
    }
    ensureAudioGraph();
    if (audioCtxRef.current?.state === 'suspended') {
      await audioCtxRef.current.resume();
    }

    try {
      // 1. Try Tauri convertFileSrc asset URL
      const assetUrl = convertFileSrc(track.file_path);
      audioRef.current.src = assetUrl;
      await audioRef.current.play();
    } catch {
      // 2. Fallback to base64 data URL
      try {
        const dataUrl: string = await invoke('read_audio_file_base64', { filePath: track.file_path });
        if (audioRef.current) {
          audioRef.current.src = dataUrl;
          await audioRef.current.play();
        }
      } catch (err) {
        console.error('Failed to load audio track:', err);
        setIsPlaying(false);
      }
    }
  };

  const playTrack = (track: Track, newQueue?: Track[]) => {
    setCurrentTrack(track);
    if (newQueue) {
      setQueue(newQueue);
      const idx = newQueue.findIndex((t) => t.id === track.id);
      setQueueIndex(idx >= 0 ? idx : 0);
    } else {
      const idx = queue.findIndex((t) => t.id === track.id);
      if (idx >= 0) {
        setQueueIndex(idx);
      } else {
        setQueue((prev) => [...prev, track]);
        setQueueIndex(queue.length);
      }
    }

    // Reset A-B loop
    setAbLoop({ a: null, b: null, active: false });
    loadAndPlayAudio(track);

    // Periodic record playback in SQLite
    const now = Date.now();
    if (now - lastRecordTimeRef.current > 3000) {
      lastRecordTimeRef.current = now;
      invoke('record_playback', {
        trackId: track.id,
        durationPlayedMs: 0,
        completed: false,
      }).catch(console.error);
    }
  };

  const togglePlay = () => {
    if (!audioRef.current) return;
    if (isPlaying) {
      audioRef.current.pause();
    } else {
      if (audioCtxRef.current?.state === 'suspended') {
        audioCtxRef.current.resume();
      }
      audioRef.current.play().catch(console.error);
    }
  };

  const pause = () => audioRef.current?.pause();
  const resume = () => audioRef.current?.play().catch(console.error);

  const seek = (seconds: number) => {
    if (!audioRef.current) return;
    audioRef.current.currentTime = Math.max(0, Math.min(seconds, duration));
    setCurrentTime(audioRef.current.currentTime);
  };

  const nextTrack = () => {
    if (queue.length === 0) return;
    let nextIdx = queueIndex + 1;
    if (isShuffle) {
      nextIdx = Math.floor(Math.random() * queue.length);
    } else if (nextIdx >= queue.length) {
      if (repeatMode === 'all') {
        nextIdx = 0;
      } else {
        return; // reached end
      }
    }
    const nextT = queue[nextIdx];
    if (nextT) {
      setQueueIndex(nextIdx);
      setCurrentTrack(nextT);
      loadAndPlayAudio(nextT);
    }
  };

  const prevTrack = () => {
    if (!audioRef.current) return;
    if (audioRef.current.currentTime > 3) {
      audioRef.current.currentTime = 0;
      return;
    }
    if (queue.length === 0) return;
    let prevIdx = queueIndex - 1;
    if (prevIdx < 0) {
      prevIdx = repeatMode === 'all' ? queue.length - 1 : 0;
    }
    const prevT = queue[prevIdx];
    if (prevT) {
      setQueueIndex(prevIdx);
      setCurrentTrack(prevT);
      loadAndPlayAudio(prevT);
    }
  };

  const setVolume = (vol: number) => {
    setVolumeState(Math.max(0, Math.min(1, vol)));
    if (isMuted && vol > 0) setIsMuted(false);
  };

  const toggleMute = () => setIsMuted((m) => !m);
  const setPlaybackRate = (rate: number) => setPlaybackRateState(rate);
  const toggleShuffle = () => setIsShuffle((s) => !s);

  // A-B loop functions
  const setAbPointA = () => {
    setAbLoop((prev) => ({
      ...prev,
      a: currentTime,
      active: prev.b !== null && currentTime < prev.b,
    }));
  };

  const setAbPointB = () => {
    if (abLoop.a === null || currentTime <= abLoop.a) return;
    setAbLoop((prev) => ({
      ...prev,
      b: currentTime,
      active: true,
    }));
  };

  const clearAbLoop = () => {
    setAbLoop({ a: null, b: null, active: false });
  };

  // EQ functions
  const setEqGain = (index: number, gain: number) => {
    setEqBands((prev) => {
      const next = [...prev];
      if (next[index]) {
        next[index] = { ...next[index], gain };
      }
      return next;
    });
  };

  const toggleEq = () => setEqEnabled((v) => !v);
  const toggleBitPerfect = () => setBitPerfectMode((v) => !v);
  const toggleVolumeNormalization = () => setVolumeNormalization((v) => !v);

  // Queue functions
  const addToQueue = (track: Track) => {
    setQueue((prev) => [...prev, track]);
  };

  const removeFromQueue = (index: number) => {
    setQueue((prev) => prev.filter((_, i) => i !== index));
    if (index === queueIndex) {
      nextTrack();
    } else if (index < queueIndex) {
      setQueueIndex((idx) => idx - 1);
    }
  };

  const reorderQueue = (fromIndex: number, toIndex: number) => {
    setQueue((prev) => {
      const next = [...prev];
      const [moved] = next.splice(fromIndex, 1);
      next.splice(toIndex, 0, moved);
      return next;
    });
  };

  return (
    <AudioContext.Provider
      value={{
        currentTrack,
        isPlaying,
        currentTime,
        duration,
        volume,
        isMuted,
        playbackRate,
        repeatMode,
        isShuffle,
        queue,
        queueIndex,
        abLoop,
        eqBands,
        eqEnabled,
        bitPerfectMode,
        volumeNormalization,
        isExpanded,
        isFullScreen,
        playTrack,
        togglePlay,
        pause,
        resume,
        seek,
        nextTrack,
        prevTrack,
        setVolume,
        toggleMute,
        setPlaybackRate,
        setRepeatMode,
        toggleShuffle,
        setAbPointA,
        setAbPointB,
        clearAbLoop,
        setEqGain,
        toggleEq,
        toggleBitPerfect,
        toggleVolumeNormalization,
        setIsExpanded,
        setIsFullScreen,
        addToQueue,
        removeFromQueue,
        reorderQueue,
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
