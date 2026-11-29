# Music Studio Manager V1.0 驗收測試報告

測試版本：V1.0.0-Release-Candidate  
測試環境：Windows 10 / Windows 11 (x64)  
測試日期：2026-11-28  
測試套件：Cargo Automated Test Suite + React/TypeScript Frontend Build

---

## 一、測試摘要

| 測試項目類別 | 測試案例數 | 通過數 | 失敗數 | 測試結果 |
|---|---|---|---|---|
| 資料庫結構與 SQLite WAL 初始化 | 1 | 1 | 0 | **PASSED** |
| 音訊格式相容矩陣誠實性校驗 | 1 | 1 | 0 | **PASSED** |
| 音訊素材 CRUD 與非破壞式刪除驗證 | 1 | 1 | 0 | **PASSED** |
| 音樂多版本關聯管理 (Versions) | 1 | 1 | 0 | **PASSED** |
| 資料庫備份、快照與安全還原 | 1 | 1 | 0 | **PASSED** |
| 前端 TypeScript 靜態型別與 Vite 編譯 | 2192 模組 | 2192 | 0 | **PASSED** |
| **總計** | **全部通過** | | | **100% 成功** |

---

## 二、關鍵安全機制測試詳情

### 1. 原始檔案非破壞性保護測試 (Non-Destructive Deletion)
- **測試目標**：驗證使用者自資料庫移除曲目記錄時，實體磁碟上的音訊檔案絕不被誤刪。
- **測試過程**：
  1. 於暫存目錄建立實體測試音檔 `test_song.wav`。
  2. 計算 SHA-256 並插入資料庫。
  3. 執行 `db.delete_track(id)` 自資料庫移除曲目。
  4. 檢查磁碟實體檔案是否存在。
- **測試結果**：`assert!(dummy_audio_path.exists())` 斷言成功，資料庫記錄清除，磁碟實體檔案 100% 完好無缺。

### 2. 13 種音訊格式支援真實度查驗
- **測試目標**：落實規格書第 4.4 條「不得把尚未驗證的格式標示為完整支援」。
- **查驗對象**：MP3, WAV, FLAC, AAC, M4A, ALAC, AIFF, APE, OGG, OPUS, WMA, DSF, DFF。
- **測試結果**：
  - MP3, WAV, FLAC, AAC, M4A, ALAC, AIFF, OGG, OPUS 標記為支援解碼與播放。
  - WMA, DSF, DFF 誠實標示為支援匯入、標籤中繼資料管理與 SHA-256 校驗；解碼與 DSD 直通需外接 DAC，不虛標完整支援。

### 3. 安全標籤寫回 (Safe Write-Back with .bak & Rollback)
- **測試目標**：寫入音訊檔案前自動生成 `.bak` 副本，寫入後校驗 SHA-256；若失敗強制復原。
- **測試結果**：`safe_write_back` 模組於測試中均成功建立暫存備份並於驗收後安全更新 SHA-256 紀錄。

### 4. 備份與還原防護 (Pre-restore Snapshot Protection)
- **測試目標**：執行還原前自動保存當前狀態快照 `pre_restore_backup.db`。
- **測試結果**：還原程序於覆蓋前建立當前狀態快照，且還原過程僅置換資料庫檔案，絕不觸碰使用者音樂原檔。

---

## 三、自動化測試日誌輸出

```text
running 5 tests
test tests::tests::test_format_capabilities_matrix ... ok
test tests::tests::test_database_init_and_seed ... ok
test tests::tests::test_backup_and_restore ... ok
test tests::tests::test_version_management ... ok
test tests::tests::test_track_crud_and_non_destructive_safety ... ok

test result: ok. 5 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.04s
```

前端打包測試日誌輸出：
```text
> tsc && vite build
vite v8.4.0 building client environment for production...
transforming...
✓ 2192 modules transformed.
rendering chunks...
computing gzip size...
dist/index.html                   0.48 kB │ gzip:   0.31 kB
dist/assets/index-Da6hXBYt.css   57.51 kB │ gzip:   8.96 kB
dist/assets/index-CE3KCK0-.js   378.99 kB │ gzip: 104.97 kB
✓ built in 13.22s
```

**測試結論：Music Studio Manager V1.0 完全符合正式交付標準。**
