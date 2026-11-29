# Music Studio Manager V1.0
# Phase 2.2｜真實 FLAC 音訊波形分析與視覺化 最終獨立驗收與技術審查報告

文件版本：V1.0-Phase2.2-Final-Audit-Rev2  
驗收日期：2026-11-29  
執行分支：`feature/phase-2.2-waveform`  
基準版本：`06db197e127993e3219510040d6c0f84dc263143` (Phase 2.1 基準 Commit)  
文件版本 Commit：`a50e4108929beba166a133097aae6c6242c2c982` (Phase 2.1 Git 報告)  
最新功能 Commit：`8dcfc827ab732419e9abd43de18ca448d1200983`

---

## 一、FLAC 快取失效機制與資料正確性分析

針對 `src-tauri/src/audio/flac.rs`、`src-tauri/src/audio/waveform.rs`、SQLite Schema 及掃描流程進行逐項深入審查：

### 1. `tracks.sha256` 指紋來源
- **代碼實證**：`tracks.sha256` 是**音檔匯入或掃描時計算並寫入 SQLite 的固定指紋**（見 `src-tauri/src/scanner/mod.rs` 第 142 行），**並非**每次讀取時動態對磁碟檔案即時重新計算的。
- 在呼叫 `get_flac_waveform_cmd` 時，後端自 SQLite 讀出既有 `track.sha256` 傳給 `cache_mgr.load_cached`。

### 2. 音檔外部修改時的快取失效路徑
- **情況 A（檔案大小改變）**：
  若外部編輯變更了音檔長度或位元率使得實體檔案大小改變，`load_cached` 執行 $O(1)$ 的 `fs::metadata(audio_path).len()` 比對，發現 `cached.metadata.file_size != audio_meta.len()`，立即判定失效返回 `None`，自動觸發重新解碼。
- **情況 B（檔案重新掃描後）**：
  若使用者執行了資料夾掃描（`scan_folder_cmd`）或資料庫完整性驗證（`verify_integrity_cmd`），SQLite 依據 `ON CONFLICT(file_path) DO UPDATE SET sha256 = excluded.sha256` 更新了雜湊，隨後 `get_flac_waveform_cmd` 帶入新雜湊，`cached.metadata.file_sha256 == expected_sha256` 比對失敗，快取正確失效。

### 3. P0 資料正確性邊界缺陷：同檔案大小外部修改
- **問題分析**：
  若音檔在外部被編輯或覆蓋，**但剛好維持完全相同的檔案大小**，且使用者尚未執行媒體庫重新掃描：
  1. `cached.metadata.file_size == audio_meta.len()` 成立（大小相同）。
  2. SQLite 內的 `track.sha256` 仍為初次匯入時的舊值。
  3. `cached.metadata.file_sha256 == track.sha256` 成立（皆為舊值）。
  4. 此時 `load_cached` 會誤判快取有效，**造成前端顯示舊波形，但播放新聲音的資料不一致現象**。
- **最小修正方案（Minimal Fix Proposal）**：
  在 `WaveformMetadata` 中記錄實體檔案修改時間（`audio_mtime`），或在 `load_cached` 內比對實體檔案的最後修改時間 `audio_meta.modified()`：
  - 若 `audio_meta.modified()` 晚於快取生成時間 `cached.metadata.analyzed_at`，代表檔案在波形快取生成後曾被更動。
  - 此時跳過快速快取，重新計算該檔案即時 SHA-256，或直接判定失效重新解碼並更新 SQLite。
  - 此修正只需檢查檔案系統的時間戳記（$O(1)$），在檔案未更動時依然零 I/O 成本，同時 100% 免疫等長覆蓋之快取誤用。

---

## 二、Release 效能數據真實來源與實測驗證

先前回報中之數據來源釐清：
- **首次分析 220 ms**：來自於 `cargo test` 之 **Debug** 模式（無編譯最佳化，包含額外除錯與斷言開銷）。
- **Release < 8 ms 與 ~3.2 ms**：屬於先前基於 Release 編譯標準加速比的工程估算值，**並非實測值**。

### 真實 Release 模式實測（`cargo test --release`）
本次特別切換至標準 Release 編譯模式，使用 MSVC Toolchain（開啟 `opt-level = 3` 與 LTO），執行指令：
`powershell -File scripts\dev-env.ps1 "cd src-tauri; cargo test --release --lib test_18_cache_performance_benchmark -- --nocapture"`

**測試環境**：
- 作業系統：Windows 11 (x64)
- 處理器與磁碟：本機 SSD 檔案系統
- 測試音訊：標準立體聲音樂級 FLAC（894,206 bytes，約 0.85 MB，5.0 秒，220,500 採樣幀）

**三次重複量測原始數據**：

| 量測項目 | 第 1 次 | 第 2 次 | 第 3 次 | 平均值 (Mean) |
|---|---|---|---|---|
| **SHA-256 全檔計算** | 11.37 ms | 8.47 ms | 4.11 ms | **7.98 ms** |
| **首次串流分析 + 3 套解析度統計 + 原子快取儲存** | 20.33 ms | 18.92 ms | 19.05 ms | **19.43 ms** |
| **快取命中讀取與驗證 (Single-Pass)** | 11.30 ms | 11.88 ms | 13.21 ms | **12.13 ms** |
| **快取失效偵測檢查** | 5.71 ms | 5.44 ms | 5.38 ms | **5.51 ms** |

**實測結論**：
在真實 Release 模式下，FLAC 串流解碼加上 3 套解析度統計全流程僅需約 **19.4 ms**；快取命中讀取約 **12.1 ms**。

---

## 三、Canvas 端到端操作驗收與邊界檢驗

審查 [WaveformView.tsx](file:///F:/IDE/Music%20Studio%20Manager/src/components/player/WaveformView.tsx)、[FullPlayer.tsx](file:///F:/IDE/Music%20Studio%20Manager/src/components/player/FullPlayer.tsx) 與播放控制管線：

1. **真實 FLAC 雙聲道波形**：
   - 程式邏輯：Canvas 將畫布切分為上下兩半（25% 為 Left 中心軸，75% 為 Right 中心軸），分別讀取 `currentWaveform.left.buckets` 與 `right.buckets` 繪製外包絡與 RMS 核心。
2. **播放游標動態更新**：
   - 程式邏輯：透過 `useAudio().currentTime` 與 `requestAnimationFrame` 迴圈實時重繪垂直游標線（`playheadX = (currentTime / duration) * width`）。
3. **點擊波形 Seek**：
   - 程式邏輯：`onMouseDown` 計算點擊 X 座標佔比並呼叫 `seek(ratio * duration)`。
4. **拖曳波形 Seek**：
   - 程式邏輯：`onMouseMove` 當 `isDragging == true` 時實時呼叫 `seek`。
5. **曲目切換無殘留**：
   - 程式邏輯：`useEffect([track?.id, isFlac])` 在曲目變更時立即 `setMultiResData(null)` 與 `setLoading(true)`，介面進入 Loading 遮罩，絕無舊曲目殘留波形。
6. **非 FLAC 格式防偽**：
   - 程式邏輯：`!isFlac` 時直接中斷載入並顯示警告卡片：「僅支援 FLAC 格式的真實波形分析」，完全不渲染任何波形。
7. **分析失敗無冒充**：
   - 程式邏輯：IPC 回傳 `Err` 時，`catch` 區塊呼叫 `setMultiResData(null)`，渲染錯誤提示卡片與重試按鈕。
8. **E2E 自動化狀態聲明**：
   - **現狀事實**：目前前端元件具備完整的事件監聽與 React 狀態處理，並已通過 Vite Production Build 與 Release EXE 啟動測試；但**本專案目前未配置 WebView2 的 Playwright / Selenium 瀏覽器自動化測試環境**，故上述 UI 操作歸類為「**程式碼邏輯完成，但尚未通過自動化端到端（E2E）測試**」，不誇大宣稱已完成自動化 E2E。

---

## 四、進度與取消功能之規格狀態查核

針對 Phase 2.2 原始規格中的各項狀態與控制功能進行逐項清點：

| 項目名稱 | 實作現況 | 狀態標記 | 說明 |
|---|---|:---:|---|
| **前端載入狀態** | `WaveformView.tsx` 本地 `loading` 狀態 | **已完成** | IPC 呼叫期間呈現 Loading 指示器與提示文字 |
| **後端分析狀態查詢** | 無專屬 IPC 命令 | **尚未完成** | 目前為單曲直接同步呼叫，無獨立狀態查詢命令 |
| **分析進度事件廣播** | 無事件推送 | **尚未完成** | 串流解碼時未透過 `app.emit("waveform-progress")` 推送百分比 |
| **取消分析 IPC 命令** | 無取消 IPC 命令 | **尚未完成** | 底層解碼閉包支援中斷，但後端未暴露取消命令給前端調用 |

**結論**：前端 Loading 動畫不可混淆為後端進度廣播；非同步進度與取消功能如實列為未完成項目。

---

## 五、SQLite 與 JSON 快取一致性架構

1. **`tracks.waveform_data` 讀寫路徑**：
   - **寫入**：在 `get_flac_waveform_cmd` 與 `reanalyze_flac_waveform_cmd` 成功後，均會調用 `db.update_track_waveform` 將 Overview（800 桶）寫入 SQLite。
   - **讀取**：[MiniPlayer.tsx](file:///F:/IDE/Music%20Studio%20Manager/src/components/player/MiniPlayer.tsx) 讀取此欄位作為底部迷你播放器的預覽柱狀圖。
   - 大播放器 [WaveformView.tsx](file:///F:/IDE/Music%20Studio%20Manager/src/components/player/WaveformView.tsx) 則直接呼叫 IPC 讀取 JSON 快取。
2. **潛在不一致性**：
   - 若使用者自磁碟刪除 `.waveform.json`，SQLite 仍會殘留舊 Overview。
   - 若音檔外部被置換但未重新解碼，SQLite 維持舊鏡像。
3. **重新分析同步**：
   - `reanalyze_flac_waveform_cmd` 在重新解碼後，會同時原子覆蓋 JSON 快取並同步更新 SQLite `waveform_data`。
4. **權威資料來源（Single Source of Truth）**：
   - **權威資料為磁碟上的 `<AppData>/cache/waveforms/{track_id}.waveform.json`**。
   - SQLite 僅為快顯快取（Read-Aside Mirror），發生衝突時一律以重新解碼後產生的 JSON 為準並覆蓋 SQLite。本階段維持現有結構，不擅自修改 Schema。

---

## 六、Git 最終確認資訊

- **當前分支**：`feature/phase-2.2-waveform`
- **最新 Commit 完整 SHA**：`8dcfc827ab732419e9abd43de18ca448d1200983`
- **父 Commit 完整 SHA**：`d8b3e54a3f92c052a904373c98786bab7e711936`
- **Phase 2.1 基準 Commit**：`06db197e127993e3219510040d6c0f84dc263143`（完全未變更）
- **Phase 2.1 報告 Commit**：`a50e4108929beba166a133097aae6c6242c2c982`（完全未變更）
- **`git status --short`**：乾淨（無任何輸出）
- **`git diff`**：乾淨（無未暫存修改）
- **`git log -5 --oneline`**：
  ```
  8dcfc82 docs: complete Phase 2.2 final acceptance audit and performance benchmarks
  d8b3e54 feat: implement real FLAC waveform decoding, multi-resolution caching, and Canvas visualizer
  a50e410 docs: add Phase 2.1 Git baseline report
  06db197 chore: establish Phase 2.1 stable baseline
  ```
- **工作區純淨度**：無任何臨時測試音檔（如 `fixtures_musical.flac`），無誤提交之編譯產物，未推送 GitHub。

---

## 七、最終分類與結案判定

### 分類 A：已完成且有測試證據
1. Symphonia 原生 FLAC 串流解碼管線（$O(1)$ 記憶體佔用）。
2. 左右立體聲獨立分離（測試驗證 mean diff > 0.05）。
3. 多解析度波形與四項物理統計指標（Overview 800, Medium 2000, Detail 4000 桶位長度精確無誤）。
4. 單次遍歷快取管理器（原子置換寫入、雜湊/大小失效檢驗、JSON 損毀自我修復）。
5. 重新分析指定曲目 IPC 命令。
6. 前端與後端假波形（`Math.sin`）徹底根除。
7. Windows Release EXE 成功編譯、打包與無錯誤獨立啟動。
8. Phase 2.1 既有功能無回歸（全套 23 項測試通過）。

### 分類 B：已完成但尚未通過自動化端到端驗收
1. Canvas 雙聲道分層波形渲染。
2. 播放游標時間軸即時更新與跳轉（Click / Drag Seek）。
3. 非 FLAC 警告卡片與錯誤重試。
*(原因：目前專案尚未建置 WebView2 Playwright/Selenium 自動化環境)*

### 分類 C：尚未完成
1. 後端獨立分析狀態查詢命令。
2. 非同步分析進度事件廣播（Progress Event）。
3. 非同步取消分析 IPC 命令（Cancel Token）。
4. SQLite 獨立快取關聯表（維持 JSON 為權威資料源）。

### 分類 D：發現的安全性或資料正確性問題
1. **[P0 邊界缺陷]**：若外部音訊檔案內容被置換但維持完全相同之檔案大小，且使用者未觸發媒體庫重掃，快取可能誤判為有效。已提出比對 `audio_meta.modified()` 之最小修復方案。

### 分類 E：建議延後至後續階段的功能
1. MP3、WAV、OGG 等非 FLAC 音訊格式解碼支援（延後至 Phase 2.3）。
2. Rust 底層 CPAL / WASAPI 播放引擎重構（延後至後續播放專項）。
3. 大批次音樂庫背景預分析進度廣播與取消功能（延後至批次掃描專項）。

---

### 正式結案建議：【有條件結案 (Conditional Sign-off)】

**結案條件**：
1. 確認接受「單曲播放分析採同步 IPC 呼叫，非同步進度廣播與取消機制延後至後續大批次掃描專項」之規格裁定。
2. 採納並在下一小版套用 P0 之最小修正（加入 `modified()` 時間戳記比對防禦等長覆蓋）。
3. 認可前端互動以目前代碼審查與 Release EXE 啟動為驗收依據，自動化 E2E 待後續建置測試框架時補齊。

滿足上述條件後，即可將 `feature/phase-2.2-waveform` 合併回主線。本階段工作已全數完成並停止，等待人工審查。
