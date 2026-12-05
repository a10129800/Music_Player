import assert from 'node:assert/strict';
import fs from 'node:fs';
import path from 'node:path';
import { fileURLToPath } from 'node:url';
import {
  U32_MAX,
  buildBatchKeepMetadataFields,
  buildPositiveIntMetadataPatch,
  buildTextMetadataPatch,
  buildTrackMetadataPatchInput,
  formatPositiveIntInput,
  keepMetadataField,
} from '../src/utils/trackMetadataEdit.ts';

const __filename = fileURLToPath(import.meta.url);
const __dirname = path.dirname(__filename);
const projectRoot = path.resolve(__dirname, '..');

console.log('=== Music Studio Manager: Phase 2.3.3-A4 (P233-03) Metadata Edit Tests ===\n');

// Test 1: Keep helpers & batch keep builder
{
  console.log('Test 1: keepMetadataField & buildBatchKeepMetadataFields...');
  assert.deepEqual(keepMetadataField(), { mode: 'keep' });
  const batchKeep = buildBatchKeepMetadataFields();
  assert.deepEqual(batchKeep, {
    album: { mode: 'keep' },
    albumArtist: { mode: 'keep' },
    trackNumber: { mode: 'keep' },
    discNumber: { mode: 'keep' },
    releaseYear: { mode: 'keep' },
  });
}

// Test 2: Text metadata Keep / Clear / Set & whitespace rules
{
  console.log('Test 2: buildTextMetadataPatch Keep / Clear / Set / whitespace...');
  // Unmodified keeps original (both null & non-null)
  assert.deepEqual(buildTextMetadataPatch(null, ''), { mode: 'keep' });
  assert.deepEqual(buildTextMetadataPatch(null, '   '), { mode: 'keep' });
  assert.deepEqual(buildTextMetadataPatch('Album A', 'Album A'), { mode: 'keep' });
  assert.deepEqual(buildTextMetadataPatch('Album A', '  Album A  '), { mode: 'keep' });

  // Clearing non-empty text (empty or whitespace-only) emits Clear
  assert.deepEqual(buildTextMetadataPatch('Album A', ''), { mode: 'clear' });
  assert.deepEqual(buildTextMetadataPatch('Album A', '   \t  '), { mode: 'clear' });

  // Modifying text trims and emits Set
  assert.deepEqual(buildTextMetadataPatch(null, '  Debut Album  '), {
    mode: 'set',
    value: 'Debut Album',
  });
  assert.deepEqual(buildTextMetadataPatch('Album A', ' Album B '), {
    mode: 'set',
    value: 'Album B',
  });
}

// Test 3: Positive integer Keep / Clear / Set / Validation (no arbitrary caps)
{
  console.log('Test 3: buildPositiveIntMetadataPatch validation & huge positive integers...');
  assert.equal(formatPositiveIntInput(null), '');
  assert.equal(formatPositiveIntInput(undefined), '');
  assert.equal(formatPositiveIntInput(0), '');
  assert.equal(formatPositiveIntInput(-3), '');
  assert.equal(formatPositiveIntInput(12), '12');

  // Unmodified -> Keep
  assert.deepEqual(buildPositiveIntMetadataPatch(null, '', 'Track #'), {
    ok: true,
    patch: { mode: 'keep' },
  });
  assert.deepEqual(buildPositiveIntMetadataPatch(null, '   ', 'Track #'), {
    ok: true,
    patch: { mode: 'keep' },
  });
  assert.deepEqual(buildPositiveIntMetadataPatch(5, '5', 'Track #'), {
    ok: true,
    patch: { mode: 'keep' },
  });
  assert.deepEqual(buildPositiveIntMetadataPatch(5, ' 5 ', 'Track #'), {
    ok: true,
    patch: { mode: 'keep' },
  });

  // Cleared -> Clear
  assert.deepEqual(buildPositiveIntMetadataPatch(5, '', 'Track #'), {
    ok: true,
    patch: { mode: 'clear' },
  });
  assert.deepEqual(buildPositiveIntMetadataPatch(5, '  ', 'Track #'), {
    ok: true,
    patch: { mode: 'clear' },
  });

  // Valid Set including large positive integers (120, 10000, U32_MAX)
  for (const [raw, expected] of [
    ['1', 1],
    [' 42 ', 42],
    ['120', 120],
    ['10000', 10000],
    [String(U32_MAX), U32_MAX],
  ]) {
    assert.deepEqual(buildPositiveIntMetadataPatch(null, raw, 'Year'), {
      ok: true,
      patch: { mode: 'set', value: expected },
    });
  }

  // Invalid values MUST fail: 0, negative, decimal, non-numeric, +sign, scientific notation
  for (const invalid of ['0', '00', '-1', '-99', '1.5', '2.0', 'abc', '12a', '+3', '1e3']) {
    const res = buildPositiveIntMetadataPatch(null, invalid, 'Track #');
    assert.equal(res.ok, false, `Expected '${invalid}' to be rejected`);
    assert.ok(res.error.length > 0);
  }
}

// Test 4: Combined buildTrackMetadataPatchInput end-to-end
{
  console.log('Test 4: buildTrackMetadataPatchInput mixed Keep/Clear/Set & title validation...');
  const baseTrack = {
    title: 'Original Title',
    artist: 'Original Artist',
    album: 'Old Album',
    album_artist: null,
    track_number: 4,
    disc_number: 1,
    release_year: null,
  };

  // Blank title rejected
  const blankTitleRes = buildTrackMetadataPatchInput(baseTrack, {
    title: '   ',
    artist: '',
    album: 'Old Album',
    albumArtist: '',
    trackNumber: '4',
    discNumber: '1',
    releaseYear: '',
  });
  assert.equal(blankTitleRes.ok, false);

  // Mixed Keep + Clear + Set + large positive int
  const mixedRes = buildTrackMetadataPatchInput(baseTrack, {
    title: '  Updated Title  ',
    artist: '   ',
    album: 'Old Album', // unchanged -> Keep
    albumArtist: '  New AA  ', // null -> Set
    trackNumber: '', // 4 -> Clear
    discNumber: '1', // 1 -> Keep
    releaseYear: '10000', // null -> Set(10000)
  });
  assert.equal(mixedRes.ok, true);
  assert.deepEqual(mixedRes.payload, {
    title: 'Updated Title',
    artist: null,
    album: { mode: 'keep' },
    albumArtist: { mode: 'set', value: 'New AA' },
    trackNumber: { mode: 'clear' },
    discNumber: { mode: 'keep' },
    releaseYear: { mode: 'set', value: 10000 },
  });
}

// Test 5: App.tsx batch safety & TrackDetailModal.tsx DB-only isolation checks
{
  console.log('Test 5: Structural safety checks on App.tsx & TrackDetailModal.tsx...');
  const appSrc = fs.readFileSync(path.join(projectRoot, 'src', 'App.tsx'), 'utf8');
  const modalSrc = fs.readFileSync(
    path.join(projectRoot, 'src', 'components', 'modals', 'TrackDetailModal.tsx'),
    'utf8'
  );

  assert.ok(
    appSrc.includes('buildBatchKeepMetadataFields()'),
    'App.tsx handleBatchUpdateMaterial must use buildBatchKeepMetadataFields()'
  );
  const saveBlock =
    modalSrc.match(/const handleSaveMetadata[\s\S]*?const handleAddVersion/)?.[0] ?? '';
  assert.ok(saveBlock.length > 0);
  assert.ok(
    !saveBlock.includes('execute_write_back') && !saveBlock.includes('preview_write_back'),
    'handleSaveMetadata must remain strictly DB-only without invoking file writeback'
  );
}

console.log('\n=== All Phase 2.3.3-A4 (P233-03) Metadata Edit Tests Passed! ===');
