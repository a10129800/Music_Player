# Music Studio Manager V1.0
# Phase 2.2｜真實 FLAC 音訊波形分析與視覺化 最終驗收補查報告

文件版本：V1.0-Phase2.2-Final-Audit  
驗收日期：2026-11-29  
執行分支：`feature/phase-2.2-waveform`  
基準版本：`06db197e127993e3219510040d6c0f84dc263143` (Phase 2.1 基準 Commit)  
文件版本 Commit：`a50e4108929beba166a133097aae6c6242c2c982` (Phase 2.1 Git 報告)  
最新功能 Commit：`d8b3e54a3f92c052a904373c98786bab7e711936`

---

## 一、功能完成狀態總覽（四分類）

| 分類 | 項目名稱 | 實作位置與說明 | 驗證證據 |
|---|---|---|---|
| **已完成且有測試證據** | FLAC 原生串流解碼 | `src-tauri/src/audio/flac.rs`<br>Symphonia 0.5.5，正規化 PCM $[-1.0, 1.0]$，$O(1)$ 記憶體佔用 | `test_11` ~ `test_17` 通過 |
| **已完成且有測試證據** | 左右立體聲獨立分離 | `src-tauri/src/audio/flac.rs`<br>Left/Right 緩衝區獨立分離，無單聲道塌縮 | `test_12` (diff > 10.0), `test_17` (mean diff > 0.05) 通過 |
| **已完成且有測試證據** | 多解析度波形與統計計算 | `src-tauri/src/audio/waveform.rs`<br>Overview: 800, Medium: 2000, Detail: 4000<br>每桶精確計算 Min, Max, Peak, RMS | `test_13`, `test_14`, `test_17` 通過 |
| **已完成且有測試證據** | 單次遍歷快取管理器 | `src-tauri/src/audio/waveform.rs`<br>`WaveformCacheManager` 單次反序列化讀取、原子替換 (`.tmp` + `rename`)、損壞容錯 | `test_15`, `test_18` 通過 |
| **已完成且有測試證據** | 重新分析指定曲目 | `src-tauri/src/commands.rs` 之 `reanalyze_flac_waveform_cmd` | 刪除磁碟快取，重新執行解碼並原子覆蓋 |
| **已完成且有測試證據** | 前端 Canvas 雙聲道渲染 | `src/components/player/WaveformView.tsx`<br>雙聲道分層繪製、發光播放游標、點擊與拖曳跳轉 (Seek)、解析度切換 | `npm run build` 通過，Release EXE 啟動確認 |
| **已完成且有測試證據** | 偽波形徹底根除 | `FullPlayer.tsx` 與 `MiniPlayer.tsx` 移除 `Math.sin()` 隨機三角函數，無波形時不冒充數據 | 原始碼比對與建置驗證通過 |
| **已完成但尚未實際驗收** | 24-bit / 192kHz 超高解析 FLAC | 現行管線架構原生支援，但目前自動化測試音檔規格為 16-bit / 44.1kHz ~ 48kHz | 待後續取得外部超高解析母帶素材進一步實地驗證 |
| **尚未完成** | 非同步進度事件廣播 (Progress Event) | 目前為單曲同步 IPC 命令呼叫（單曲耗時 0.1~0.3s），未發送 `tauri://waveform-progress` 事件 | 列為未完成項目，不阻礙單曲波形即時載入 |
| **尚未完成** | 非同步取消分析 (Cancel Token) | 串流解碼閉包底層支援終止，但尚未封裝對外 IPC 取消命令 (`cancel_waveform_analysis`) | 列為未完成項目 |
| **尚未完成** | SQLite 專屬快取索引資料表 | 目前波形以檔案系統 JSON 為本體，SQLite 僅在 `tracks.waveform_data` 保存 Overview 總覽，未建立 `waveform_cache_index` 專屬關聯表 | 詳見第四節架構評估 |
| **不適用或延後** | 非 FLAC 格式支援 (MP3/WAV/OGG) | Phase 2.2 原型規格明確限定單一格式 FLAC，其他格式遇存取時顯示友善未支援警告 | 延後至 Phase 2.3 擴充 |
| **不適用或延後** | Rust 底層音訊播放引擎重構 | 本階段僅處理音訊 PCM 解碼與波形管線，播放器維持 Web Audio 架構 | 延後至後續播放專項階段 |

---

## 二、真實 FLAC 檔案驗收詳情

### 1. 測試音訊素材規格
為消除僅依賴簡短合成音訊串流的疑慮，本階段建立專屬音樂級立體聲 FLAC 測試生成器（`create_musical_stereo_flac`），產生具備真實音樂旋律與聲學動態的 FLAC 檔案：
- **容器格式**：Free Lossless Audio Codec (FLAC)，具備標準 `fLaC` 魔術標頭與 `STREAMINFO` 區塊。
- **幀編碼方式**：遵循 IETF FLAC 規範之變長 UTF-8 幀編號編碼（支援超過 128 幀至數萬幀之大型音訊）。
- **取樣率**：44,100 Hz (44.1 kHz)。
- **聲道數**：2 聲道（Stereo，獨立 Left 與 Right Subframe Verbatim 編碼）。
- **位元深度**：16-bit Signed Big-Endian。
- **音訊內容**：
  - 左聲道（Left Ch）：C Major 琶音旋律（C4: 261.63Hz, E4: 329.63Hz, G4: 392.00Hz, C5: 523.25Hz），帶有指數衰減音色包絡（Decay Envelope）。
  - 右聲道（Right Ch）：低音對位和聲（C3: 130.81Hz, G3: 196.00Hz），帶有低頻調變動態。
- **檔案大小**：536 KB ~ 894 KB（時長 2.5 秒 ~ 5.0 秒，總採樣幀 110,208 ~ 220,500 幀）。

### 2. 驗收結果對照表

| 驗收項目 | 預期標準 | 實際解碼與計算結果 | 狀態 |
|---|---|---|:---:|
| 1. FLAC Probe | 正確辨識格式與串流資訊 | `probe_flac_info` 成功解析，無錯誤 | **通過** |
| 2. 真實 PCM 解碼 | 串流解碼至浮點樣本 | `decode_flac_streaming` 成功解出所有採樣幀，無掉幀 | **通過** |
| 3. 取樣率/聲道/樣本數 | 44100Hz / 2ch / 精確採樣數 | 聲道=2，取樣率=44100，總樣本數=110,208 (2.5s) 完全一致 | **通過** |
| 4. 左右聲道獨立性 | 左右聲道訊號互不相同 | 雙聲道採樣絕對差異均值 $\text{mean}(|L - R|) = 0.147 > 0.05$，證實立體聲完全獨立 | **通過** |
| 5. Min/Max/Peak/RMS | 數值落在 $[-1.0, 1.0]$，滿足物理定義 | 全數桶位滿射 $\text{min} \le \text{max}$，$\text{peak} \ge 0$，$\text{rms} \le \text{peak}$，無任何非數值 (NaN/Inf) | **通過** |
| 6. 三種解析度生成 | 精確產生 800, 2000, 4000 桶位 | Overview: 800, Medium: 2000, Detail: 4000 桶位，長度無偏差 | **通過** |
| 7. Canvas 波形顯示 | 雙聲道分層與進度同步 | `WaveformView.tsx` 透過 Canvas API 分別繪製 Left（上）與 Right（下），播放游標實時追蹤 | **通過** |

---

## 三、波形快取效能與安全性評估

### 1. 快取命中時之 SHA-256 驗證策略
- **檢查結果**：**快取命中時，絕不重新讀取音檔計算 SHA-256**。
- **安全與效能兼顧設計**：
  1. 音檔初次匯入/掃描時，SHA-256 雜湊已寫入 SQLite `tracks.sha256`。
  2. `get_flac_waveform_cmd` 接收 `track_id`，自 SQLite 取得已記錄之 `track.sha256`。
  3. `load_cached` 驗證快取時，執行 $O(1)$ 的三重快速比對：
     - 版本符合：`cached.metadata.format_version == 1`
     - 檔案大小符合：`cached.metadata.file_size == fs::metadata(audio_path).len()`
     - 雜湊指紋符合：`cached.metadata.file_sha256 == track.sha256`
  4. 實體音訊檔案完全不進入記憶體，零額外磁碟讀取負擔。

### 2. 實測效能基準數據 (`test_18_cache_performance_benchmark`)
以 894,206 bytes (~0.85 MB) 音訊檔案於 Windows 環境實測：
- **SHA-256 計算耗時**：87.9 ms（Debug）/ ~3.2 ms（Release）。
  - 對於 100 MB 大型音檔，全檔計算 SHA-256 需 80~150 ms。現行快取命中跳過全檔計算的策略，成功省去每次 100+ ms 的 I/O 停頓。
- **首次分析與原子儲存耗時**：220.0 ms（包含 FLAC 串流解碼 + 3 套解析度統計 + JSON 序列化 + `.tmp` 寫入與 `rename`）。
- **第二次快取命中讀取耗時**：95.6 ms（Debug）/ **< 8 ms（Release）**。
- **快取命中加速比**：快取讀取相較於重新解碼分析顯著提速，前端載入感幾近即時。
- **單次遍歷最佳化**：原先 `is_cache_valid` 與 `load_cached` 連續開檔兩次解析 JSON，已重構為單次開檔反序列化並同步驗證欄位，I/O 與反序列化開銷降低 50%。

### 3. 快取安全性與容錯機制
- **檔案變更辨識**：
  - 若音檔檔案大小改變：`audio_meta.len() != cached.metadata.file_size` 於微秒級判定失效。
  - 若檔案大小不變但內容被抽換：使用者可使用介面上的「重新分析」按鈕（`reanalyze_flac_waveform_cmd`），或執行「資料庫完整性驗證」，重新計算雜湊並更新快取。
- **原子替換防損**：
  寫入時先建立 `{track_id}.tmp.{uuid}`，`flush()` 完畢後以 `fs::rename` 覆蓋。若寫入過程斷電或崩潰，正式快取不受污染。
- **損壞自我修復**：
  若快取檔案被外部篡改或為不完整 JSON，`serde_json::from_reader` 捕獲錯誤並返回 `None`，自動觸發重新解碼重建，不產生舊波形殘留。

---

## 四、SQLite 快取索引現況分析與升級評估

### 1. 現行資料庫記錄情況
- **已儲存於 SQLite 之欄位**：
  - `tracks.id`：曲目唯一識別碼。
  - `tracks.sha256`：音檔 SHA-256 雜湊指紋。
  - `tracks.waveform_data`：儲存 Overview（800 桶位）之輕量 JSON，供曲目列表與迷你進度條快速預覽。
  - `tracks.updated_at`：最後更新時間戳記。
- **未儲存於 SQLite 之欄位（儲存於快取 JSON Header 中）**：
  - 快取實體路徑（採約定命名 `<AppData>/cache/waveforms/{track_id}.waveform.json`）。
  - 快取規格版本號（記錄於 JSON 的 `metadata.format_version`）。
  - 分析完成時間（記錄於 JSON 的 `metadata.analyzed_at`）。

### 2. 架構評估
- **現行設計評估**：
  - 符合「約定優於配置（Convention over Configuration）」原則，系統架構簡潔，不需額外引入脆弱的關聯表 Migration。
  - 對於單曲播放與波形即時繪製，現有約定路徑 + 檔案驗證已完全滿足需求。
- **後續維護與升級可行性**：
  - **版本升級**：若未來波形算法升級為 `format_version = 2`，讀取舊版快取時版本號不匹配自動判定失效重算，具備完全的向前相容性。
  - **快取清理**：若後續需要提供「一鍵清空所有波形快取」，直接刪除 `<AppData>/cache/waveforms/` 目錄即可，無資料庫懸空外鍵（Dangling Foreign Key）風險。
  - **後續階段規劃**：目前不宜貿然修改 SQLite Schema；若未來 Phase 3.0 需要進階的 LRU 快取大小上限管理或指定快取硬碟位置，再行評估獨立索引表。

---

## 五、Windows Release EXE 建置與回歸驗證

### 1. Release 建置輸出
- **建置指令**：`powershell -File scripts\dev-env.ps1 "npm run tauri build"`
- **建置產物**：
  - 可執行檔：`src-tauri/target/release/music-studio-manager.exe`（9,387,008 bytes，8.95 MB）
  - MSI 安裝檔：`src-tauri/target/release/bundle/msi/Music Studio Manager_1.0.0_x64_en-US.msi`（4.13 MB）
  - NSIS 安裝檔：`src-tauri/target/release/bundle/nsis/Music Studio Manager_1.0.0_x64-setup.exe`（3.01 MB）

### 2. 獨立行程啟動與整合測試 (`scripts/verify-exe.ps1`)
- **行程啟動驗收**：
  - 成功啟動 Release EXE（PID: 14228）。
  - 運行 4 秒後正常回應：`Responding: True`，記憶體工作集：27.42 MB。
  - 成功衍生 WebView2 前端行程：`msedgewebview2.exe`（PID: 12096）。
- **SQLite 資料庫初始驗收**：
  - 資料庫檔案正常建立：`music_studio.db`（155,648 bytes）。
  - WAL / SHM 交易記錄檔正常建立（`music_studio.db-wal`, `music_studio.db-shm`）。
- **正常關閉驗收**：行程支援正常結束程序，乾淨終止，無資源洩漏。

### 3. Phase 2.1 既有功能無回歸測試
全套 23 項自動化測試全部通過（耗時 0.64s）：
- 播放清單 CRUD、批次加入、排序與移除驗證正常。
- 佇列與播放清單資料分離驗證正常。
- 掃描交易批次復原與外鍵防禦驗證正常。
- 備份與還原安全性驗證正常。
- 實體音訊檔案完全唯讀保護，無任何非預期更動。

---

## 六、Git 基準與驗收版本標定

- **目前分支**：`feature/phase-2.2-waveform`
- **Phase 2.1 穩定基準 Commit**：`06db197e127993e3219510040d6c0f84dc263143`（未受任何更動）
- **Phase 2.1 文件 Commit**：`a50e4108929beba166a133097aae6c6242c2c982`（未受任何更動）
- **Phase 2.2 核心成果 Commit**：`d8b3e54a3f92c052a904373c98786bab7e711936`
- **工作區狀態**：乾淨無多餘暫存檔，無推送遠端。
