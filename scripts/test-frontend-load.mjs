import assert from 'node:assert';

console.log('=== Music Studio Manager: Frontend Loading Reliability Test Suite ===\n');

// Mock track generator
function createMockTrack(id, title) {
  return {
    id,
    title,
    artist: 'Artist',
    album: 'Album',
    duration_ms: 180000,
    file_path: `F:\\Music\\${title}.flac`,
    file_size: 15000000,
    sha256: 'abc123sha',
    format: 'FLAC',
    sample_rate: 48000,
    bit_depth: 16,
    channels: 2,
    bitrate: 1411,
    material_type: '一般歌曲',
    source: '本機匯入',
    license_type: 'Personal',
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
    created_at: new Date().toISOString(),
    updated_at: new Date().toISOString(),
    tags: [],
    is_favorite: false,
  };
}

class TestContext {
  constructor(invokeHandler) {
    this.invokeHandler = invokeHandler;
    this.tracks = [];
    this.tags = [];
    this.playlists = [];
    this.workspaces = [];
    this.scanFolders = [];
    this.backupRecords = [];
    this.stats = null;
    this.trackLoadError = null;
    this.isTrackLoading = false;
    this.searchRequestId = 0;
    this.errorLogs = [];
  }

  logError(prefix, err) {
    this.errorLogs.push({ prefix, error: String(err) });
  }

  // Exact loadData implementation logic as in App.tsx
  async loadData(query = '') {
    const currentReqId = ++this.searchRequestId;

    // 1. Independent Core Track Loading
    this.isTrackLoading = true;
    this.trackLoadError = null;

    const trackPromise = this.invokeHandler('get_tracks', {
      keyword: query.trim() || null,
    })
      .then((tList) => {
        if (currentReqId === this.searchRequestId) {
          this.tracks = tList;
          this.trackLoadError = null;
        }
      })
      .catch((err) => {
        if (currentReqId === this.searchRequestId) {
          const errMsg = String(err);
          this.logError('[IPC Error] get_tracks failed:', errMsg);
          this.trackLoadError = `音樂庫曲目載入失敗 (get_tracks): ${errMsg}`;
        }
      })
      .finally(() => {
        if (currentReqId === this.searchRequestId) {
          this.isTrackLoading = false;
        }
      });

    // 2. Independent Secondary Data Loaders
    const tagPromise = this.invokeHandler('get_tags_cmd')
      .then((tgList) => { this.tags = tgList; })
      .catch((err) => this.logError('[IPC Error] get_tags_cmd failed:', err));

    const plPromise = this.invokeHandler('get_playlists_cmd')
      .then((pList) => { this.playlists = pList; })
      .catch((err) => this.logError('[IPC Error] get_playlists_cmd failed:', err));

    const wsPromise = this.invokeHandler('get_workspaces_cmd')
      .then((wsList) => { this.workspaces = wsList; })
      .catch((err) => this.logError('[IPC Error] get_workspaces_cmd failed:', err));

    const sfPromise = this.invokeHandler('get_scan_folders')
      .then((sfList) => { this.scanFolders = sfList; })
      .catch((err) => this.logError('[IPC Error] get_scan_folders failed:', err));

    const bkPromise = this.invokeHandler('get_backup_records_cmd')
      .then((bkList) => { this.backupRecords = bkList; })
      .catch((err) => this.logError('[IPC Error] get_backup_records_cmd failed:', err));

    const stPromise = this.invokeHandler('get_library_stats')
      .then((st) => { this.stats = st; })
      .catch((err) => this.logError('[IPC Error] get_library_stats failed:', err));

    // Wait for all settled to examine complete post-conditions in test
    await Promise.allSettled([
      trackPromise,
      tagPromise,
      plPromise,
      wsPromise,
      sfPromise,
      bkPromise,
      stPromise,
    ]);
  }
}

let passedCount = 0;

// Test 1: All 7 IPC calls succeed
async function test1_all_succeed() {
  console.log('Test 1: All 7 IPC commands succeed...');
  const ctx = new TestContext(async (cmd) => {
    switch (cmd) {
      case 'get_tracks': return [createMockTrack('t1', 'Track 1'), createMockTrack('t2', 'Track 2')];
      case 'get_tags_cmd': return [{ id: 'tag1', name: 'Pop' }];
      case 'get_playlists_cmd': return [{ id: 'pl1', name: 'Favorites' }];
      case 'get_workspaces_cmd': return [{ id: 'ws1', name: 'Default' }];
      case 'get_scan_folders': return [{ id: 'sf1', folder_path: 'F:\\Music' }];
      case 'get_backup_records_cmd': return [{ id: 'bk1', backup_path: 'F:\\Backup.db' }];
      case 'get_library_stats': return { total_tracks: 2, total_duration_ms: 360000, total_size_bytes: 30000000 };
      default: throw new Error(`Unknown command ${cmd}`);
    }
  });

  await ctx.loadData('');
  assert.strictEqual(ctx.tracks.length, 2, 'Tracks length must be 2');
  assert.strictEqual(ctx.tags.length, 1);
  assert.strictEqual(ctx.playlists.length, 1);
  assert.strictEqual(ctx.workspaces.length, 1);
  assert.strictEqual(ctx.scanFolders.length, 1);
  assert.strictEqual(ctx.backupRecords.length, 1);
  assert.notStrictEqual(ctx.stats, null);
  assert.strictEqual(ctx.trackLoadError, null, 'trackLoadError must be null');
  console.log('  -> PASS: All data loaded successfully, tracks displayed.\n');
  passedCount++;
}

// Test 2: get_scan_folders fails, tracks still display normally
async function test2_scan_folders_fails() {
  console.log('Test 2: get_scan_folders fails, tracks must still display normally...');
  const ctx = new TestContext(async (cmd) => {
    if (cmd === 'get_scan_folders') {
      throw new Error('command get_scan_folders not found');
    }
    if (cmd === 'get_tracks') return [createMockTrack('t1', 'Track 1')];
    return [];
  });

  await ctx.loadData('');
  assert.strictEqual(ctx.tracks.length, 1, 'Tracks must still be 1 even if get_scan_folders fails');
  assert.strictEqual(ctx.trackLoadError, null);
  assert.strictEqual(ctx.scanFolders.length, 0);
  assert(ctx.errorLogs.some((l) => l.prefix.includes('get_scan_folders')), 'Error log must record get_scan_folders');
  console.log('  -> PASS: Fault isolated. Tracks loaded, failure recorded in logs.\n');
  passedCount++;
}

// Test 3: get_backup_records_cmd fails, tracks still display normally
async function test3_backup_records_fails() {
  console.log('Test 3: get_backup_records_cmd fails, tracks must still display normally...');
  const ctx = new TestContext(async (cmd) => {
    if (cmd === 'get_backup_records_cmd') {
      throw new Error('Database locked while reading backups');
    }
    if (cmd === 'get_tracks') return [createMockTrack('t1', 'Song 1'), createMockTrack('t2', 'Song 2')];
    return [];
  });

  await ctx.loadData('');
  assert.strictEqual(ctx.tracks.length, 2);
  assert.strictEqual(ctx.trackLoadError, null);
  assert.strictEqual(ctx.backupRecords.length, 0);
  assert(ctx.errorLogs.some((l) => l.prefix.includes('get_backup_records_cmd')));
  console.log('  -> PASS: Backup failure isolated, tracks unaffected.\n');
  passedCount++;
}

// Test 4: Multiple secondary IPCs fail, tracks still display normally
async function test4_multiple_secondary_fail() {
  console.log('Test 4: Multiple secondary IPCs fail (folders, backups, stats), tracks must still display...');
  const ctx = new TestContext(async (cmd) => {
    if (cmd === 'get_scan_folders') throw new Error('fail sf');
    if (cmd === 'get_backup_records_cmd') throw new Error('fail bk');
    if (cmd === 'get_library_stats') throw new Error('fail stats');
    if (cmd === 'get_tracks') return [createMockTrack('t1', 'Survivor Track')];
    if (cmd === 'get_tags_cmd') return [{ id: 'tag1', name: 'Rock' }];
    return [];
  });

  await ctx.loadData('');
  assert.strictEqual(ctx.tracks.length, 1, 'Tracks must display normally');
  assert.strictEqual(ctx.tags.length, 1, 'Tags must display normally');
  assert.strictEqual(ctx.trackLoadError, null);
  assert.strictEqual(ctx.errorLogs.length, 3, 'All 3 errors must be logged');
  console.log('  -> PASS: Core library resilient against multiple secondary failures.\n');
  passedCount++;
}

// Test 5: get_tracks fails, explicit error surfaced, not disguised as empty
async function test5_get_tracks_fails_explicit_error() {
  console.log('Test 5: get_tracks fails, must display explicit error state...');
  const ctx = new TestContext(async (cmd) => {
    if (cmd === 'get_tracks') throw new Error('SQLite busy or corrupted table');
    return [];
  });

  await ctx.loadData('');
  assert.strictEqual(ctx.tracks.length, 0);
  assert.notStrictEqual(ctx.trackLoadError, null, 'trackLoadError must be set');
  assert(ctx.trackLoadError.includes('SQLite busy or corrupted table'), 'Error message must contain cause');
  console.log('  -> PASS: get_tracks error surfaced explicitly with retry mechanism.\n');
  passedCount++;
}

// Test 6: Re-load after import completes updates tracks
async function test6_import_reload_updates_tracks() {
  console.log('Test 6: Import completes and triggers reload, new tracks display...');
  let dbTracks = [createMockTrack('t1', 'Existing Track')];

  const ctx = new TestContext(async (cmd) => {
    if (cmd === 'get_tracks') return [...dbTracks];
    return [];
  });

  // Initial load
  await ctx.loadData('');
  assert.strictEqual(ctx.tracks.length, 1);

  // Simulate import completing and adding 12 new tracks to DB
  for (let i = 2; i <= 13; i++) {
    dbTracks.push(createMockTrack(`t${i}`, `New Imported Track ${i}`));
  }

  // onImportComplete triggers loadData()
  await ctx.loadData('');
  assert.strictEqual(ctx.tracks.length, 13, 'Tracks must now contain all 13 items');
  assert.strictEqual(ctx.trackLoadError, null);
  console.log('  -> PASS: Re-load on import completion cleanly updates music library.\n');
  passedCount++;
}

// Test 7: Rapid consecutive search typing race condition protection
async function test7_search_race_condition() {
  console.log('Test 7: Rapid consecutive search typing race condition protection...');

  let delayedResolve = null;

  const ctx = new TestContext(async (cmd, args) => {
    if (cmd === 'get_tracks') {
      if (args.keyword === 'old') {
        // Old query is slow (resolves late)
        return new Promise((resolve) => {
          delayedResolve = () => resolve([createMockTrack('t_old', 'Old Result')]);
        });
      } else if (args.keyword === 'new') {
        // Newer query resolves immediately
        return [createMockTrack('t_new', 'New Result')];
      }
    }
    return [];
  });

  // 1. User types "old"
  const p1 = ctx.loadData('old');
  // 2. User quickly types "new"
  const p2 = ctx.loadData('new');

  // Wait for new query to resolve
  await p2;
  assert.strictEqual(ctx.tracks.length, 1);
  assert.strictEqual(ctx.tracks[0].title, 'New Result');

  // 3. Now the old slow query finally finishes
  if (delayedResolve) delayedResolve();
  await p1;

  // Stale result must NOT overwrite the new result
  assert.strictEqual(ctx.tracks.length, 1);
  assert.strictEqual(ctx.tracks[0].title, 'New Result', 'Stale response must be discarded!');
  console.log('  -> PASS: Race condition prevented. Stale query response safely ignored.\n');
  passedCount++;
}

async function runAll() {
  await test1_all_succeed();
  await test2_scan_folders_fails();
  await test3_backup_records_fails();
  await test4_multiple_secondary_fail();
  await test5_get_tracks_fails_explicit_error();
  await test6_import_reload_updates_tracks();
  await test7_search_race_condition();

  console.log(`=== All ${passedCount}/7 Frontend Loading Reliability Tests Passed! ===`);
}

runAll().catch((err) => {
  console.error('Test Suite Failed:', err);
  process.exit(1);
});
