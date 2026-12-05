import type { Track } from '../types/index.ts';
import { isTrackPlayable } from './playbackQueue.ts';

export type PlaybackErrorCode =
  | 'audio_graph_failed'
  | 'load_failed'
  | 'track_unplayable'
  | 'resume_failed';

export interface PlaybackErrorInfo {
  code: PlaybackErrorCode;
  trackTitle?: string;
  detail?: string;
}

export interface AudioLoadAdapter {
  pauseAndReset: () => void;
  ensureAudioGraph: () => Promise<void>;
  setSourceAndPlay: (src: string) => Promise<void>;
  readFallbackBase64: (filePath: string) => Promise<string>;
  clearSource: () => void;
  setPlayingState: (playing: boolean) => void;
  onPlaybackError?: (error: PlaybackErrorInfo) => void;
}

export type AudioLoadOutcome = 'played' | 'stale' | 'unplayable' | 'failed';

function extractErrorDetail(err: unknown): string {
  if (err instanceof Error && err.message) {
    return err.message;
  }
  return String(err);
}

/**
 * Loads and starts playback for `track` with strict monotonic request-ID guarding
 * across every async boundary (`ensureAudioGraph`/`resume`, `play`, and base64 fallback).
 * Ensures stale requests never overwrite newer tracks, newer failures/stale failures
 * never stop or overwrite an active newer playback session or error banner, and
 * `ensureAudioGraph` rejections are caught cleanly without unhandled rejections.
 */
export async function loadAudioSourceWithRaceGuard(
  reqId: number,
  getLatestReqId: () => number,
  track: Track,
  convertFileSrcFn: (filePath: string) => string,
  adapter: AudioLoadAdapter
): Promise<AudioLoadOutcome> {
  if (reqId !== getLatestReqId()) {
    return 'stale';
  }

  adapter.pauseAndReset();

  if (!isTrackPlayable(track)) {
    if (reqId === getLatestReqId()) {
      adapter.clearSource();
      adapter.setPlayingState(false);
      adapter.onPlaybackError?.({
        code: 'track_unplayable',
        trackTitle: track.title,
      });
    }
    return 'unplayable';
  }

  try {
    await adapter.ensureAudioGraph();
  } catch (err) {
    if (reqId !== getLatestReqId()) {
      return 'stale';
    }
    console.error('Failed to initialize audio graph:', err);
    adapter.clearSource();
    adapter.setPlayingState(false);
    adapter.onPlaybackError?.({
      code: 'audio_graph_failed',
      trackTitle: track.title,
      detail: extractErrorDetail(err),
    });
    return 'failed';
  }

  if (reqId !== getLatestReqId()) {
    return 'stale';
  }

  try {
    const assetUrl = convertFileSrcFn(track.file_path);
    await adapter.setSourceAndPlay(assetUrl);
    if (reqId !== getLatestReqId()) {
      return 'stale';
    }
    return 'played';
  } catch {
    if (reqId !== getLatestReqId()) {
      return 'stale';
    }

    try {
      const dataUrl = await adapter.readFallbackBase64(track.file_path);
      if (reqId !== getLatestReqId()) {
        return 'stale';
      }
      await adapter.setSourceAndPlay(dataUrl);
      if (reqId !== getLatestReqId()) {
        return 'stale';
      }
      return 'played';
    } catch (err) {
      if (reqId !== getLatestReqId()) {
        return 'stale';
      }
      console.error('Failed to load audio track:', err);
      adapter.clearSource();
      adapter.setPlayingState(false);
      adapter.onPlaybackError?.({
        code: 'load_failed',
        trackTitle: track.title,
        detail: extractErrorDetail(err),
      });
      return 'failed';
    }
  }
}

export interface PlaybackErrorTranslations {
  loadErrorPrefix: string;
  audioGraphError: string;
  trackUnplayableError: string;
  resumeError: string;
}

export function formatPlaybackErrorMessage(
  error: PlaybackErrorInfo | null | undefined,
  copy: PlaybackErrorTranslations
): string | null {
  if (!error) return null;

  let base: string;
  switch (error.code) {
    case 'audio_graph_failed':
      base = copy.audioGraphError;
      break;
    case 'track_unplayable':
      base = copy.trackUnplayableError;
      break;
    case 'resume_failed':
      base = copy.resumeError;
      break;
    case 'load_failed':
    default:
      base = copy.loadErrorPrefix;
      break;
  }

  const withTitle = error.trackTitle ? `${base}: ${error.trackTitle}` : base;
  return error.detail ? `${withTitle} (${error.detail})` : withTitle;
}
