# Music Studio Manager V1.0｜Phase 2.1 Git 基準版本建立報告

**文件版本**：V1.0-Git-Baseline-Report-01  
**建立日期**：2026-11-29  
**執行目標**：為 Phase 2.1 穩定成果建立本機 Git 版本控制，保存可追溯、可回退的基準點。  
**專案位置**：`F:\IDE\Music Studio Manager`

---

## 一、Git Repository 建立狀態

- **初始化狀態**：已於 `F:\IDE\Music Studio Manager\.git\` 成功初始化本機 Git 版本庫。
- **Git 版本**：`git version 2.54.0.windows.1`
- **預設分支**：`master`
- **遠端倉庫 (Remote)**：無配置（完全遵守「不推送 GitHub」原則，純本機受控）。

---

## 二、基準 Commit 資訊

- **Commit 訊息**：`chore: establish Phase 2.1 stable baseline`
- **基準 Commit 完整 SHA**：
  ```
  06db197e127993e3219510040d6c0f84dc263143
  ```
- **Commit 檔案總數**：**79 個檔案**（變更總計：`79 files changed, 18293 insertions(+)`）
- **根 Commit 標記**：`[master (root-commit) 06db197]`

### 納入之關鍵產出與程式碼：
1. **規格與審查文件**：`docs/CODE_AUDIT_REPORT.md`、`docs/PHASE_2_1_REPORT.md`、`docs/TEST_REPORT.md`、`docs/USER_MANUAL_ZH-TW.md`、`docs/CHANGELOG.md`、`docs/THIRD_PARTY_LICENSES_SBOM.md`。
2. **前後端正式原始碼**：`src/`（包含新實作之 `AddToPlaylistModal.tsx`、改版之 `PlaylistsView.tsx`、`AllMusicView.tsx` 等全數 UI）、`src-tauri/src/`（包含 N+1 消除之 `db/mod.rs`、批次交易 `scanner/mod.rs`、IPC 指令與 Serde 模型）。
3. **驗證與開發腳本**：`scripts/dev-env.ps1`（MSVC+SDK 開發環境）、`scripts/verify-exe.ps1`（Release EXE 進程驗收腳本）、`scripts/check-db.py`（SQLite 資料庫實體表與種子資料驗證腳本）。
4. **單元測試程式**：`src-tauri/src/tests.rs`（包含 Phase 2.1 要求的 10 大情境及 5 項基礎模型測試，共 15 項獨立單元測試）。
5. **套件設定與鎖定檔**：`package.json`、`package-lock.json`（已鎖定 `@tauri-apps/api@2.12.5`）、`src-tauri/Cargo.toml`、`src-tauri/Cargo.lock`。

---

## 三、`.gitignore` 排除項目清單

根目錄 `.gitignore` 經全面檢視與配置，排除所有編譯產物、執行期資料庫、媒體檔案及隱私設定：

```gitignore
# Build and artifact outputs
node_modules/
dist/
dist-ssr/
target/
src-tauri/target/
src-tauri/gen/schemas/

# Databases and runtime data
*.db
*.db-shm
*.db-wal
*.sqlite
*.sqlite3
.data/

# User audio material and media files
*.mp3
*.wav
*.flac
*.aac
*.m4a
*.alac
*.aiff
*.ape
*.ogg
*.opus
*.wma
*.dsf
*.dff

# Backups and temporary files
*.bak
*.backup
*.tmp
*.temp

# Secrets and environment configurations
.env
.env.*
!.env.example
*.pem
*.key
*.pfx
*.cert
*.p12

# Logs
logs/
*.log
npm-debug.log*
yarn-debug.log*
yarn-error.log*
pnpm-debug.log*

# Editor directories and files
.vscode/*
!.vscode/extensions.json
!.vscode/settings.json
.idea/
.DS_Store
Thumbs.db
*.suo
*.ntvs*
*.njsproj
*.sln
*.sw?
```

---

## 四、敏感資料與非預期檔案稽核

經逐項對照暫存區與 Commit 清單，確認：
- **無 SQLite 資料庫檔案**：`music_studio.db`、`music_studio.db-wal` 等均未納入。
- **無實體音訊素材**：工作區內無任何個人或使用者的音樂檔案被誤納。
- **無個人備份檔案**：無 `*.bak`、`*.backup`。
- **無建置暫存雜湊**：`node_modules/`、`dist/`、`src-tauri/target/` 均被成功忽略。
- **無金鑰憑證**：無私密憑證、API 金鑰或私鑰檔案。

---

## 五、基準 Commit 建立後三項重新驗證結果

建立基準 commit 後，立即在完全乾淨的基準環境下執行全套驗證：

### 1. 前端建置 (`npm run build`)
```text
> tauri-app@0.1.0 build
> tsc && vite build

vite v8.4.0 building client environment for production...
transforming...
✓ 2193 modules transformed.
rendering chunks...
computing gzip size...
dist/index.html                   0.48 kB │ gzip:   0.31 kB
dist/assets/index-DFmE2O-C.css   59.24 kB │ gzip:   9.21 kB
dist/assets/index-x1PxwDwg.js   395.32 kB │ gzip: 108.23 kB

✓ built in 849ms
```
- **執行結果**：**PASS (Exit code 0)**，前端 TypeScript 與 Vite 建置在 849ms 內乾淨編譯完成。

### 2. 後端編譯檢查 (`cargo check`)
```powershell
powershell -File scripts\dev-env.ps1 "cd src-tauri; cargo check"
```
```text
    Checking music-studio-manager v1.0.0 (F:\IDE\Music Studio Manager\src-tauri)
    Finished `dev` profile [unoptimized + debuginfo] target(s) in 30.54s
```
- **執行結果**：**PASS (Exit code 0)**，後端 Rust 程式碼無任何型別錯誤或警告。

### 3. 自動化單元測試 (`cargo test`)
```powershell
powershell -File scripts\dev-env.ps1 "cd src-tauri; cargo test"
```
```text
running 15 tests
test tests::tests::test_05_playlist_tracks_inspection ... ok
test tests::tests::test_09_track_query_and_batch_tags_without_n_plus_one ... ok
test tests::tests::test_format_capabilities_matrix ... ok
test tests::tests::test_08_missing_audio_track_in_playlist ... ok
test tests::tests::test_backup_and_restore ... ok
test tests::tests::test_01_create_playlist ... ok
test tests::tests::test_database_init_and_seed ... ok
test tests::tests::test_03_batch_add_tracks_to_playlist ... ok
test tests::tests::test_07_playback_queue_separation_from_playlist ... ok
test tests::tests::test_02_add_single_track_to_playlist ... ok
test tests::tests::test_04_same_track_in_multiple_playlists ... ok
test tests::tests::test_06_playlist_position_ordering ... ok
test tests::tests::test_10_scanner_transaction_failure_and_data_integrity ... ok
test tests::tests::test_version_management ... ok
test tests::tests::test_track_crud_and_non_destructive_safety ... ok

test result: ok. 15 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.09s
```
- **執行結果**：**PASS (15 passed; 0 failed)**，全部 15 項獨立單元測試 100% 通過，與 Phase 2.1 報告完全吻合。

---

## 六、最終 `git status`

基準 commit 完成時之狀態：
```text
On branch master
nothing to commit, working tree clean
```

本報告文件產出後之工作區狀態：
```text
On branch master
Untracked files:
  (use "git add <file>..." to include in what will be committed)
	docs/GIT_BASELINE_REPORT.md

nothing added to commit but untracked files present (use "git add" to track)
```

---

## 七、尚未解決的問題（保留至後續階段）

本 Git 基準版本鎖定了穩固的基礎骨架與操作閉環，以下已知限制留待後續專案階段實施：

1. **Rust 原生音訊解碼核心 (Symphonia / CPAL)**：
   - 目前依賴 WebView2 播放，非 Chromium 格式（AIFF、APE、WMA、DSF、DFF）尚無法播放（屬 Phase 2.2 核心目標）。
2. **硬體位元直通與 ASIO**：
   - WASAPI Exclusive 與 ASIO 專用輸出執行緒尚未建立。
3. **真實 PCM 振幅波形分析**：
   - 假隨機波形數值已在 Phase 2.1 清理置空，真實 PCM 波形演算需在 Phase 2.2 實作。
4. **目錄即時監控 (Watcher)**：
   - 尚未整合 `notify` 模組。
5. **Release EXE 前端自動化 E2E 測試裝備**：
   - 尚未配置 `tauri-driver` / WebDriver。

---

## 八、任務總結

Phase 2.1 本機 Git 基準版本已成功建立，基準 SHA 為 `06db197e127993e3219510040d6c0f84dc263143`。所有修復成果、測試與腳本已安全封存，且建置與 15 項單元測試重新驗收通過。

依照任務停止條件，未推送到遠端 GitHub，未新增功能，未改動音訊引擎，工作已停止並等待使用者指示。
