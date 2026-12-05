import type { MetadataFieldPatch, Track } from '../types/index.ts';

export const U32_MAX = 4294967295;

export interface TrackMetadataFormValues {
  title: string;
  artist: string;
  album: string;
  albumArtist: string;
  trackNumber: string;
  discNumber: string;
  releaseYear: string;
}

export interface TrackMetadataPatchPayload {
  title: string;
  artist: string | null;
  album: MetadataFieldPatch<string>;
  albumArtist: MetadataFieldPatch<string>;
  trackNumber: MetadataFieldPatch<number>;
  discNumber: MetadataFieldPatch<number>;
  releaseYear: MetadataFieldPatch<number>;
}

export type PositiveIntPatchResult =
  | { ok: true; patch: MetadataFieldPatch<number> }
  | { ok: false; error: string };

export type TrackMetadataPatchBuildResult =
  | { ok: true; payload: TrackMetadataPatchPayload }
  | { ok: false; error: string };

export function keepMetadataField<T>(): MetadataFieldPatch<T> {
  return { mode: 'keep' };
}

export function buildBatchKeepMetadataFields(): {
  album: MetadataFieldPatch<string>;
  albumArtist: MetadataFieldPatch<string>;
  trackNumber: MetadataFieldPatch<number>;
  discNumber: MetadataFieldPatch<number>;
  releaseYear: MetadataFieldPatch<number>;
} {
  return {
    album: { mode: 'keep' },
    albumArtist: { mode: 'keep' },
    trackNumber: { mode: 'keep' },
    discNumber: { mode: 'keep' },
    releaseYear: { mode: 'keep' },
  };
}

export function formatPositiveIntInput(value: number | null | undefined): string {
  if (typeof value === 'number' && Number.isInteger(value) && value > 0) {
    return String(value);
  }
  return '';
}

export function buildTextMetadataPatch(
  initialValue: string | null | undefined,
  currentInput: string
): MetadataFieldPatch<string> {
  const trimmedCurrent = currentInput.trim();
  const trimmedInitial = (initialValue ?? '').trim();

  if (currentInput === (initialValue ?? '') || trimmedCurrent === trimmedInitial) {
    return { mode: 'keep' };
  }

  if (trimmedCurrent.length === 0) {
    return { mode: 'clear' };
  }

  return { mode: 'set', value: trimmedCurrent };
}

export function buildPositiveIntMetadataPatch(
  initialValue: number | null | undefined,
  currentInput: string,
  fieldLabel: string
): PositiveIntPatchResult {
  const trimmed = currentInput.trim();
  const normalizedInitial =
    typeof initialValue === 'number' && Number.isInteger(initialValue) && initialValue > 0
      ? initialValue
      : null;

  if (trimmed.length === 0) {
    if (normalizedInitial === null) {
      return { ok: true, patch: { mode: 'keep' } };
    }
    return { ok: true, patch: { mode: 'clear' } };
  }

  if (!/^\d+$/.test(trimmed)) {
    return {
      ok: false,
      error: `${fieldLabel} 必須為大於 0 的正整數（不可為小數、負數或非數字）`,
    };
  }

  const parsed = Number(trimmed);
  if (!Number.isSafeInteger(parsed) || parsed < 1) {
    return {
      ok: false,
      error: `${fieldLabel} 必須為大於 0 的正整數（不可為 0）`,
    };
  }

  if (parsed > U32_MAX) {
    return {
      ok: false,
      error: `${fieldLabel} 超出支援整數範圍`,
    };
  }

  if (normalizedInitial === parsed) {
    return { ok: true, patch: { mode: 'keep' } };
  }

  return { ok: true, patch: { mode: 'set', value: parsed } };
}

export function buildTrackMetadataPatchInput(
  initialTrack: Pick<
    Track,
    'title' | 'artist' | 'album' | 'album_artist' | 'track_number' | 'disc_number' | 'release_year'
  >,
  values: TrackMetadataFormValues
): TrackMetadataPatchBuildResult {
  const trimmedTitle = values.title.trim();
  if (trimmedTitle.length === 0) {
    return { ok: false, error: '素材標題不可為空白' };
  }

  const trackNumRes = buildPositiveIntMetadataPatch(
    initialTrack.track_number,
    values.trackNumber,
    '音軌編號 (Track Number)'
  );
  if (!trackNumRes.ok) {
    return trackNumRes;
  }

  const discNumRes = buildPositiveIntMetadataPatch(
    initialTrack.disc_number,
    values.discNumber,
    '碟片編號 (Disc Number)'
  );
  if (!discNumRes.ok) {
    return discNumRes;
  }

  const yearRes = buildPositiveIntMetadataPatch(
    initialTrack.release_year,
    values.releaseYear,
    '發行年份 (Release Year)'
  );
  if (!yearRes.ok) {
    return yearRes;
  }

  return {
    ok: true,
    payload: {
      title: trimmedTitle,
      artist: values.artist.trim() || null,
      album: buildTextMetadataPatch(initialTrack.album, values.album),
      albumArtist: buildTextMetadataPatch(initialTrack.album_artist, values.albumArtist),
      trackNumber: trackNumRes.patch,
      discNumber: discNumRes.patch,
      releaseYear: yearRes.patch,
    },
  };
}
