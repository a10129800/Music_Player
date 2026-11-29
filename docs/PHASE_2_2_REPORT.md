# Music Studio Manager V1.0
# Phase 2.2｜真實 FLAC 音訊波形分析與視覺化驗收報告

文件版本：V1.0-Phase2.2-Final  
驗收日期：2026-11-29  
執行分支：`feature/phase-2.2-waveform`  
基準版本：`a50e4108929beba166a133097aae6c6242c2c982` (Phase 2.1 Git baseline report)

---

## 一、階段目標與執行原則

### 1. 階段目標
本階段專注於完成 **真實 FLAC 音訊波形分析與視覺化管線**：
- 拒絕任何隨機或假數學函數（如先前存在之 `Math.sin()` 偽波形）。
- 從 FLAC 音訊檔案中真正透過原生解碼器取得 PCM 原始採樣。
- 經過左右雙聲道分離、多解析度串流統計分析（Min / Max / Peak / RMS）、原子化快取儲存。
- 透過 Tauri 2 IPC 命令傳遞給前端，並由 HTML5 Canvas 實現雙聲道波形繪製、高精度時間軸跳轉與播放游標同步。

### 2. 邊界與限制
- **原型格式鎖定**：嚴格限定為 **FLAC** 單一格式；其他格式（MP3、WAV、OGG 等）明確標示為未支援，不作模糊混淆。
- **不重構底層播放引擎**：播放器仍維持現有架構，不進行過度工程之全套音訊播放引擎重寫。
- **無損原始檔案安全**：解碼與波形分析全程為唯讀操作，絕對不修改、搬移或刪除使用者原始音訊素材。

---

## 二、技術架構與解碼管線

```mermaid
flowchart TD
    A["FLAC 音訊檔案 (.flac)"] --> B["Symphonia Probing (串流格式探測)"]
    B --> C["Symphonia Streaming Packet Decoder"]
    C --> D["SampleBuffer::<f32> PCM 正規化 [-1.0, 1.0]"]
    D --> E["立體聲聲道分離 (Left Ch / Right Ch)"]
    E --> F["單次傳遞多解析度追蹤器 (ResolutionTracker)"]
    F --> G["Overview: 800 Buckets"]
    F --> H["Medium: 2000 Buckets"]
    F --> I["Detail: 4000 Buckets"]
    G & H & I --> J["原子化快取管理器 (WaveformCacheManager)"]
    J --> K[".tmp 暫存寫入 -> fs::rename 原子置換"]
    K --> L["AppData/cache/waveforms/{track_id}.waveform.json"]
    L --> M["Tauri IPC: get_flac_waveform_cmd"]
    M --> N["React WaveformView (HTML5 Canvas 雙聲道渲染)"]
```

### 1. Symphonia 原生串流解碼 (`src-tauri/src/audio/flac.rs`)
- 使用 `symphonia = 0.5` 之 `symphonia-bundle-flac`。
- **串流分塊處理（Streaming Chunk Decoding）**：
  採用 `decode_flac_streaming` 回呼機制，解碼器每次產出 Frame 即轉換為 `SampleBuffer::<f32>` 暫存塊，即時推送至波形追蹤器，**記憶體佔用量恆定為 $O(1)$**，即使面對數小時之高解析度 FLAC 檔案，亦不會將數百 MB 的未壓縮 PCM 載入記憶體。
- **立體聲獨立分離（Stereo Channel Separation）**：
  解碼幀時嚴格依交錯格式分離左聲道 `left_buf` 與右聲道 `right_buf`，杜絕退化為單聲道（Mono）平均值的情況。若遇到單聲道音訊，則標準鏡像至左右聲道。

### 2. 多解析度波形與統計計算 (`src-tauri/src/audio/waveform.rs`)
- 提供三種解析度規格：
  - **Overview (800 Buckets)**：迷你播放器進度條、標準曲目摘要預覽。
  - **Medium (2000 Buckets)**：標準展開播放器波形檢視。
  - **Detail (4000 Buckets)**：高解析度細節分析與視覺化審查。
- **單次遍歷追蹤器（Single-Pass `ResolutionTracker`）**：
  採用精確桶位映射算法：
  $$\text{target\_idx} = \min\left(B - 1, \; \left\lfloor \frac{i \times B}{N} \right\rfloor\right)$$
  其中 $i$ 為當前採樣幀編號，$B$ 為目標桶數（800/2000/4000），$N$ 為總幀數。此算法確保：
  1. 所有採樣皆被精準納入計算，無任何抽樣遺漏。
  2. 即使音訊幀數極小或極大，產出的波形陣列長度皆嚴格等於目標桶數。
- **四項統計指標（`WaveformBucket`）**：
  - `min`: 區間最小振幅（值域 $[-1.0, 1.0]$）。
  - `max`: 區間最大振幅。
  - `peak`: 區間絕對峰值 $\max(|\min|, |\max|)$。
  - `rms`: 均方根能量值 $\sqrt{\frac{1}{M}\sum_{k=1}^M s_k^2}$，反映人耳感知的音量飽和度。

---

## 三、原子化快取設計與無效化機制

### 1. 快取儲存規格
- **儲存位置**：`<AppData>/cache/waveforms/{track_id}.waveform.json`。
- **快取格式版本**：`format_version = 1`。
- **中繼資料頭（`WaveformMetadata`）**：
  記錄聲道數（`channels`）、採樣率（`sample_rate`）、總幀數（`total_samples`）、總時長（`duration_ms`）、實體檔案 SHA-256 雜湊（`file_sha256`）、實體檔案大小（`file_size`）與分析時間（`analyzed_at`）。

### 2. 快取失效規則（Invalidation Rules）
呼叫 `is_cache_valid` 時執行三重檢驗：
1. **格式版本匹配**：快取之 `format_version` 必須與程式常數完全相同。
2. **檔案大小一致**：快取記錄之 `file_size` 必須與實體硬碟音訊檔之 `std::fs::metadata().len()` 完全相符。
3. **SHA-256 雜湊一致**：快取記錄之 `file_sha256` 必須與資料庫中記錄之檔案雜湊完全相同。
4. **資料非空且語法正確**：若有任一不合，即判定快取失效，自動觸發重新解碼。

### 3. 原子寫入防損機制（Atomic Persistence）
- 儲存快取時，先於同一目錄下建立暫存檔案：`{track_id}.tmp.{uuid}`。
- 透過 `BufWriter` 完整序列化 JSON 並執行 `flush()`。
- 透過作業系統層級之 `fs::rename(&tmp_path, &final_path)` 進行不可分割（Atomic）的檔名覆蓋。
- 避免系統在寫入未完成時異常關閉或斷電，造成快取檔案損毀殘留。

---

## 四、Tauri 2 IPC 命令與前端整合

### 1. 後端命令宣告 (`src-tauri/src/commands.rs`)
- `get_flac_waveform_cmd(state, track_id, resolution)`：
  - 查詢曲目實體路徑與格式。
  - 格式檢查：非 FLAC 格式即刻返回友善錯誤提示。
  - 快取命中時直接由磁碟快取載入，耗時 $< 5\text{ms}$。
  - 快取未命中或已失效時，執行串流解碼並自動儲存快取，同時更新資料庫 `tracks.waveform_data`。
- `reanalyze_flac_waveform_cmd(state, track_id)`：
  - 明確刪除既有快取檔案，強制自原始檔案重新解碼並產生全新快取。
- 已於 `src-tauri/src/lib.rs` 之 `tauri::generate_handler!` 完成註冊。

### 2. 前端 Canvas 波形元件 (`src/components/player/WaveformView.tsx`)
- **雙聲道分層視覺化**：
  - 上半部：左聲道（`L CH`），以 25% 高度為水平零點中心軸向上下繪製。
  - 中間軸：立體聲分離虛線（`rgba(99, 102, 241, 0.25)`）。
  - 下半部：右聲道（`R CH`），以 75% 高度為水平零點中心軸向上下繪製。
  - 支援外包絡（Peak Envelope）與內核能量（RMS Energy）分層著色。
  - 已播放區域染色高亮（Indigo / Purple / Cyan 漸層），未播放區域維持沈穩灰藍（Slate）。
- **播放游標與跳轉同步**：
  - 紅色高亮游標線實時追蹤 `useAudio().currentTime`。
  - 支援點擊波形跳轉（Click-to-seek）與滑鼠按住拖曳跳轉（Drag-to-seek）。
  - 游標懸停時間提示標籤（Hover Tooltip，精確至毫秒）。
- **UI 狀態完整防呆**：
  - `未選取曲目`：顯示提示。
  - `非 FLAC 格式`：顯示明確警告卡片：「僅支援 FLAC 格式的真實波形分析（當前曲目格式：XXX）。」
  - `解碼分析中`：顯示動態 Spinner 與「正在解碼 FLAC PCM 串流並計算雙聲道波形...」。
  - `分析失敗`：顯示錯誤訊息與「重試分析」按鈕。
  - `分析完成`：支援動態切換總覽 (800)、標準 (2000)、精細 (4000) 桶位，並提供「重新分析」按鈕。
- **偽波形徹底根除**：
  - 完整移除 `FullPlayer.tsx` 視覺化頁籤中之 `Math.sin()` 隨機柱狀圖，替換為 `<WaveformView track={currentTrack} />`。
  - 調整 `MiniPlayer.tsx`，移除 `Math.sin(i * 0.4)` 假波形 fallback，若曲目無真實波形資料則乾淨隱藏預覽柱狀圖，不冒充假數據。

---

## 五、自動化測試與驗證成果

於本機 Windows 開發環境（MSVC Toolchain）執行完整測試套件：

### 1. 單元測試總覽 (`src-tauri/src/tests.rs`)
執行指令：`powershell -File scripts\dev-env.ps1 "cd src-tauri; cargo test --lib"`

```
running 21 tests
test tests::tests::test_01_create_playlist ... ok
test tests::tests::test_02_add_single_track_to_playlist ... ok
test tests::tests::test_03_batch_add_tracks_to_playlist ... ok
test tests::tests::test_04_same_track_in_multiple_playlists ... ok
test tests::tests::test_05_playlist_tracks_inspection ... ok
test tests::tests::test_06_playlist_position_ordering ... ok
test tests::tests::test_07_playback_queue_separation_from_playlist ... ok
test tests::tests::test_08_missing_audio_track_in_playlist ... ok
test tests::tests::test_09_track_query_and_batch_tags_without_n_plus_one ... ok
test tests::tests::test_10_scanner_transaction_failure_and_data_integrity ... ok
test tests::tests::test_11_flac_probe_synthetic_stream ... ok
test tests::tests::test_12_flac_streaming_decode_and_stereo_separation ... ok
test tests::tests::test_13_waveform_bucket_calculations ... ok
test tests::tests::test_14_waveform_multi_resolution_generation ... ok
test tests::tests::test_15_waveform_cache_lifecycle_and_invalidation ... ok
test tests::tests::test_16_flac_non_flac_and_missing_file_safety ... ok
test tests::tests::test_backup_and_restore ... ok
test tests::tests::test_database_init_and_seed ... ok
test tests::tests::test_format_capabilities_matrix ... ok
test tests::tests::test_track_crud_and_non_destructive_safety ... ok
test tests::tests::test_version_management ... ok

test result: ok. 21 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.35s
```

### 2. Phase 2.2 新增核心測試詳情

| 測試名稱 | 驗證項目 | 結果 |
|---|---|:---:|
| `test_11_flac_probe_synthetic_stream` | 驗證合成 FLAC 檔案串流探測：44.1kHz、16-bit、2 聲道、960 採樣幀、正數時長 | **通過** |
| `test_12_flac_streaming_decode_and_stereo_separation` | 驗證串流解碼至浮點 PCM `[-1.0, 1.0]`，並計算左右聲道差異和（L: 440Hz vs R: 880Hz, diff > 10.0），證實雙聲道完全分離無塌縮 | **通過** |
| `test_13_waveform_bucket_calculations` | 驗證已知樣本數組之 Min / Max / Peak / RMS 數學公式與精度計算 | **通過** |
| `test_14_waveform_multi_resolution_generation` | 驗證多解析度追蹤器精確產出 Overview (800)、Medium (2000)、Detail (4000) 桶位，且元資料格式完整 | **通過** |
| `test_15_waveform_cache_lifecycle_and_invalidation` | 驗證快取初始狀態、原子寫入、命中載入、雜湊不合失效、檔案損壞自動防禦判定、刪除清理 | **通過** |
| `test_16_flac_non_flac_and_missing_file_safety` | 驗證缺檔返回 `FileNotFound`，非 FLAC 檔案返回格式不支援，程序不崩潰不 panic | **通過** |

### 3. 建置靜態檢查
- **Rust 後端**：`cargo check` 通過，0 錯誤、0 警告。
- **前端建置**：`npm run build`（tsc + vite build）通過，0 錯誤，前端 bundle 正常產出。

---

## 六、異動檔案清單

| 檔案路徑 | 類型 | 說明 |
|---|---|---|
| `src-tauri/src/audio/flac.rs` | 新增 | Symphonia FLAC 探測、串流分塊解碼、合成 FLAC 測試產生器 |
| `src-tauri/src/audio/waveform.rs` | 新增 | 多解析度統計追蹤器、原子化快取管理器（tmp + rename） |
| `src-tauri/src/audio/mod.rs` | 修改 | 匯出 `pub mod flac;` 與 `pub mod waveform;` |
| `src-tauri/src/db/mod.rs` | 修改 | 新增 `get_track_by_id` 與 `update_track_waveform` 資料庫輔助方法 |
| `src-tauri/src/commands.rs` | 修改 | 新增 `get_flac_waveform_cmd` 與 `reanalyze_flac_waveform_cmd` IPC 命令 |
| `src-tauri/src/lib.rs` | 修改 | 註冊新增的 Tauri IPC 命令處理器 |
| `src-tauri/src/tests.rs` | 修改 | 新增 Phase 2.2 專屬自動化測試（`test_11` ~ `test_16`） |
| `src/types/index.ts` | 修改 | 新增 `WaveformBucket`、`StereoWaveform`、`WaveformMultiRes` 等型別 |
| `src/components/player/WaveformView.tsx` | 新增 | 雙聲道 Canvas 波形視覺化、進度游標、拖曳跳轉、解析度切換元件 |
| `src/components/player/FullPlayer.tsx` | 修改 | 移除 `Math.sin()` 假視覺化，整合正式 `WaveformView` |
| `src/components/player/MiniPlayer.tsx` | 修改 | 移除 `Math.sin(i * 0.4)` 假波形 fallback，接入真實波形快取 |
| `docs/PHASE_2_2_REPORT.md` | 新增 | 本階段驗收報告 |

---

## 七、後續階段銜接規劃

1. **Phase 2.3 音訊格式解碼擴充**：
   - 延續 Symphonia 串流解碼管線架構，依序擴充 WAV（未壓縮 PCM/BWF）、MP3、OGG 等格式支援。
2. **Phase 2.4 音訊播放引擎進階改造**：
   - 目前音訊播放核心為前端 Web Audio，已足供本機日常管理與試聽。
   - 後續階段將評估透過 Rust CPAL 原生音訊輸出與 WASAPI Exclusive / ASIO 低延遲通道之可行性。

---
報告簽署：Music Studio Manager 開發團隊  
狀態：Phase 2.2 開發與驗收全數完成
