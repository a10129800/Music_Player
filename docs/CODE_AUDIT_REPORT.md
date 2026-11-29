# Music Studio Manager V1.0｜第一階段獨立程式碼審查報告

**文件版本**：V1.0-Audit-Report-01  
**審查日期**：2026-11-29  
**審查性質**：第一階段獨立唯讀程式碼審查 (Read-Only Independent Code Audit)  
**審查原則**：依據實際原始碼，不以宣稱作為完成證據；區分「已實作」、「部分實作」、「只有介面」、「尚未實作」；不刪除使用者資料，不執行破壞性變更。

---

## 一、專案整體審查結論

經過對前端 React/TypeScript 原始碼、Rust 後端模組、SQLite 資料庫結構、IPC 指令與建置環境的逐行檢驗，審查結論如下：

1. **基礎框架與骨架完成度良好**：
   - Tauri 2 與 React 19、TypeScript 6、Tailwind CSS 成功搭建並可編譯。
   - 建立了涵蓋 10 大視圖（導覽、總覽、音樂庫、資料夾、播放清單、收藏、歷史、標籤、統計、設定）的三區式版面。
   - SQLite 資料庫、Lofty 標籤讀取、SHA-256 雜湊與安全寫回備份等檔案安全機制已有紮實的基礎程式碼並通過基本單元測試。

2. **核心架構存在四大「宣稱與實作脫節」重大落差 (P0 級)**：
   - **音訊引擎未真正接通 Rust**：Rust 端雖然在 `Cargo.toml` 宣告了 `symphonia` 與 `cpal`，但在整個後端原始碼中**從未呼叫 Symphonia 進行任何音訊解碼，也從未透過 CPAL 建立音訊輸出串流**。實際播放完全仰賴 WebView2（Chromium）內建的 HTML5 `<audio>` 標籤。
   - **特殊格式播放與直通為不可行**：由於依賴瀏覽器 HTML5 `<audio>`，導致 Chromium 不支援的格式（AIFF、APE、WMA、DSF、DFF）在播放時必然失敗；WASAPI Exclusive 獨占模式與 ASIO 完全無法啟用；前端所謂的「BIT-DIRECT」僅為把 Web Audio 濾波器增益設為 0，音訊仍受 Chromium 混音與 Windows WASAPI Shared 48kHz 重採樣影響，並非真正的硬體位元直通。
   - **波形數據為偽隨機假數據 (Mock Data)**：`src-tauri/src/scanner/mod.rs:23-39` 的 `generate_waveform_peaks` 是使用字串 SHA-256 與 duration_ms 計算出的假數據，完全未解碼音訊 PCM 振幅；FullPlayer 的視覺化也是純數學 `Math.sin()` 動畫。
   - **播放清單無法檢視與加入歌曲**：前端播放清單卡片無點擊開啟事件，無清單歌曲檢視介面；全部音樂列表無「加入播放清單」功能。
   - **正式 Windows 安裝建置中斷**：因 `@tauri-apps/api` (v2.13.0) 與 `tauri` crate (v2.12.7) minor 版本不匹配，`tauri build` 目前直接報錯退出。

3. **結論判斷**：
   本專案目前處於 **「Phase 1 架構骨架與資料模型已就緒、Phase 2 音樂庫與檔案安全部分完成、Phase 3 音訊引擎與播放器多數屬於前端模擬/只有介面」** 的開發階段，**尚未達到 V1.0 正式交付與發布標準**，絕不可宣告完成。

---

## 二、功能清單實作狀態對照表

| 功能模組 | 規格書要求功能 | 實作狀態 | 程式碼位置 / 實測依據 | 審查詳細說明 |
|---|---|---|---|---|
| **專案骨架** | Tauri 2 + React + TS 整合 | **已實作** | `src/App.tsx`<br>`src-tauri/src/lib.rs` | 前端可透過 `invoke` 與後端正常通訊，介面正常渲染。 |
| **主介面** | 三區式主介面 (導覽、中央、底部) | **已實作** | `src/components/layout/` | 導覽列收合、常駐迷你播放器運作正常。 |
| **主題與多語** | 深色/淺色/跟隨系統，繁/簡/英 | **已實作** | `src/i18n/index.ts`<br>`src/components/layout/Header.tsx` | 繁體、簡體、英文即時切換已實作。 |
| **音樂庫索引** | 原地索引 (In-Place Index) | **已實作** | `src-tauri/src/scanner/mod.rs:41` | 只記錄路徑與雜湊，不移動實體原檔。 |
| **音樂庫匯入** | 複製匯入 (Copy Import) | **已實作** | `src-tauri/src/scanner/mod.rs:56` | 可複製至專屬庫存目錄。 |
| **檔案安全** | 刪除曲目不刪除實體檔案 | **已實作** | `src-tauri/src/db/mod.rs:413`<br>`src-tauri/src/tests.rs:114` | 單元測試 `test_track_crud_and_non_destructive_safety` 通過。 |
| **檔案安全** | SHA-256 密碼學完整性校驗 | **已實作** | `src-tauri/src/metadata/mod.rs:25` | 串流分塊雜湊計算，支援全庫比對。 |
| **檔案安全** | 外部異動/損毀/遺失偵測 | **已實作** | `src-tauri/src/scanner/mod.rs:205` | 標記 normal, missing, unreadable。 |
| **中繼資料管理** | 13 種格式標籤讀取 | **部分實作** | `src-tauri/src/metadata/mod.rs:39` | Lofty 支援 MP3, WAV, FLAC, M4A, OGG, OPUS；APE, DSF, WMA 支援度有限；DFF 無標籤支援。 |
| **中繼資料管理** | 安全寫回 (備份、寫入、SHA驗證、失敗復原) | **部分實作** | `src-tauri/src/metadata/mod.rs:163`<br>`src/components/modals/TrackDetailModal.tsx` | 單曲寫回與 `.bak` 復原已實作；**批次寫回與衝突比對未實作**。 |
| **版本管理** | 多版本 (原始/修改/混音/衍生) 與主要版本指派 | **已實作** | `src-tauri/src/db/mod.rs:556`<br>`src/components/modals/TrackDetailModal.tsx` | 支援關聯獨立檔案路徑與 SHA-256。 |
| **進階資訊** | 來源、授權證明、AI 工具、AI Prompt、評分 | **已實作** | `src-tauri/src/models.rs:23`<br>`src/components/modals/TrackDetailModal.tsx` | 資料庫與編輯視窗均已連通。 |
| **進階資訊** | 專案使用歷史 (Project Usages) | **已實作** | `src-tauri/src/db/mod.rs:643` | 支援記錄專案名稱與角色。 |
| **進階資訊** | 音樂片段管理 (Cues / Slices) | **尚未實作** | 無 | 資料庫無此表，前後端皆無程式碼。 |
| **播放器** | 常駐播放、切換頁面不中斷 | **已實作** | `src/context/AudioContext.tsx` | 全域 Context 包覆，路由不重載 Audio。 |
| **播放器** | 佇列管理、上一首、下一首、循環、隨機 | **已實作** | `src/context/AudioContext.tsx:280` | 支援單曲循環、列表循環與隨機播放。 |
| **播放器** | A-B 片段循環 | **部分實作** | `src/context/AudioContext.tsx:94` | 前端可標記 A、B 點，但依賴 `timeupdate`（約 200ms 誤差），非音訊取樣級精確循環。 |
| **播放器** | 播放速度調整 (0.5x~2.0x) | **已實作** | `src/context/AudioContext.tsx:215` | HTML5 `audio.playbackRate` 實作。 |
| **播放器** | 10-Band 圖形等化器 (EQ) | **部分實作** | `src/context/AudioContext.tsx:142` | Web Audio BiquadFilterNodes 串接；但**僅對 Chromium 能播放的格式有效，且未與後端 WASAPI 關聯**。 |
| **播放器** | 音量標準化 (Normalization) | **只有介面** | `src/context/AudioContext.tsx:207` | 程式碼僅為 `targetVol * 1.15`，完全非 EBU R128 / ReplayGain 標準化算法。 |
| **播放器** | 無損直通模式 (BIT-DIRECT) | **只有介面** | `src/context/AudioContext.tsx:189` | 程式碼僅為 bypass 濾波器，音訊依然經 Chromium 32-bit float 轉換與 Windows 48kHz 重採樣，非真實 Bit-Perfect。 |
| **播放器** | 無縫播放 (Gapless) | **尚未實作** | 無 | 換曲時直接重設 `audio.src`，存在瀏覽器解碼載入間隙。 |
| **播放器** | 音訊淡入淡出 (Fade In/Out) | **尚未實作** | 無 | 無任何自動淡入淡出音量漸變程式碼。 |
| **播放器** | 全域快捷鍵 | **尚未實作** | 無 | 未引入 `tauri-plugin-global-shortcut`。 |
| **音訊引擎** | Symphonia 解碼器整合 | **尚未實作** | `src-tauri/src/audio/mod.rs` | 宣告了依賴，但整個專案中完全未曾被引用或呼叫。 |
| **音訊引擎** | CPAL 音訊輸出串流 | **只有介面** | `src-tauri/src/audio/mod.rs:139` | 僅呼叫 `host.output_devices()` 列舉裝置名稱，從未建立 output stream。 |
| **音訊引擎** | WASAPI Exclusive / ASIO | **尚未實作** | 無 | 輸出完全走 WebView2 Shared 路徑，無法獨占裝置。 |
| **音訊分析** | 真實波形分析 (Waveform Analysis) | **只有介面** | `src-tauri/src/scanner/mod.rs:23`<br>`src/components/player/FullPlayer.tsx:162` | 後端使用 SHA-256 產出偽隨機數列；前端使用 `Math.sin()` 假動畫。 |
| **播放清單** | 建立清單、刪除清單 | **已實作** | `src/components/views/PlaylistsView.tsx` | 清單資料庫 CRUD 正常。 |
| **播放清單** | 檢視清單曲目、自清單播放 | **尚未實作** | `src/components/views/PlaylistsView.tsx` | 清單卡片無點擊開啟事件，無曲目清單介面。 |
| **播放清單** | 將曲目加入播放清單 | **尚未實作** | `src/components/views/AllMusicView.tsx` | 曲目列上無任何「加入清單」選單或按鈕。 |
| **播放清單** | 智慧播放清單 (自動規則) | **尚未實作** | 無 | 資料庫有欄位，但無規則引擎與前端介面。 |
| **標籤系統** | 情緒、場景、曲風、自訂標籤管理 | **已實作** | `src/components/views/TagsView.tsx` | 支援建立、色彩設定、刪除與分類。 |
| **音樂庫監控** | Windows 檔案系統通知即時監控 (Watcher) | **尚未實作** | 無 | 未引入 `notify` 套件，無背景檔案監聽任務。 |
| **工作區管理** | 多工作區切換、自訂欄位、排序、密度 | **只有介面** | `src/components/layout/Header.tsx:64`<br>`src/App.tsx:349` | 下拉選單選取只改變獨立 state，完全未連動 `AllMusicView`。 |
| **批次操作** | 批次修改素材類型、批次刪除 | **已實作** | `src/components/views/AllMusicView.tsx:237` | 支援選取多曲並批次執行。 |
| **批次操作** | 批次改名、修改作者、批次套用/移除標籤 | **尚未實作** | `src/components/views/AllMusicView.tsx` | 批次工具列中缺少這些選項。 |
| **批次操作** | 批次操作前衝突檢查與預覽確認 | **尚未實作** | `src/components/views/AllMusicView.tsx` | 僅有瀏覽器原生的 `window.confirm`。 |
| **資料匯出** | JSON 匯出 | **部分實作** | `src/components/views/AllMusicView.tsx:101` | 純前端下載已選取的曲目 JSON。 |
| **資料匯出** | CSV、XLSX、M3U 播放清單、封面、批次素材包 | **尚未實作** | 無 | 前後端皆無相關匯出與打包代碼。 |
| **備份與還原** | SQLite 管理資料備份與安全還原 | **已實作** | `src-tauri/src/commands.rs:324`<br>`src-tauri/src/tests.rs:209` | 還原前自動產生 `pre_restore_backup.db` 快照。 |
| **備份與還原** | 備份加密 | **尚未實作** | `src-tauri/src/commands.rs:319` | 僅使用 `fs::copy`，無加密處理。 |
| **重複偵測** | 相同 SHA-256 重複檔案偵測 | **尚未實作** | `src-tauri/src/scanner/mod.rs` | 只有路徑衝突 UPDATE，無跨目錄內容重複偵測。 |
| **系統設定** | 音訊輸出裝置與緩衝設定生效 | **只有介面** | `src/components/views/SettingsView.tsx` | 下拉選單只儲存於 React 本地 state，未儲存亦未套用。 |

---

## 三、發現的錯誤與風險詳細剖析

### 1. 致命缺陷 (P0 級)

#### (1) 音訊解碼與輸出架構脫節 (Symphonia & CPAL Phantom Dependency)
- **問題檔案**：[src-tauri/src/audio/mod.rs](file:///f:/IDE/Music%20Studio%20Manager/src-tauri/src/audio/mod.rs)、[src/context/AudioContext.tsx](file:///f:/IDE/Music%20Studio%20Manager/src/context/AudioContext.tsx)
- **程式碼事實**：
  - `src-tauri/Cargo.toml` 第 28、29 行雖然引入了 `cpal` 與 `symphonia`。
  - 但檢索整個 `src-tauri` 目錄，`symphonia` **完全沒有任何一行 `use` 或呼叫代碼**。
  - `cpal` 僅在 `get_audio_devices`（第 140 行）被呼叫以透過 `host.output_devices()` 列出裝置名稱。
  - 前端播放（`AudioContext.tsx` 第 223 行）直接建立 HTML5 `new Audio()`，並透過 Tauri `convertFileSrc` 傳入本機路徑交由 WebView2 播放。
- **後果與風險**：
  - **規格宣稱失效**：規格書第 7 條「模組化混合音訊架構：Rust 音訊控制核心、Symphonia 基礎解碼、CPAL/WASAPI 輸出」在目前程式碼中**完全不存在**。
  - **格式無法播放**：Chromium 不支援解碼 APE、AIFF、WMA、DSF、DFF 等格式，使用者點擊這些格式的檔案時，播放器將直接拋出解碼錯誤。
  - **WASAPI 獨占模式與 ASIO 為假宣稱**：WebView2 無法啟用 WASAPI Exclusive Mode，使用者在設定頁面選擇「WASAPI Exclusive」完全不具備任何效力。

#### (2) 波形數據與視覺效果均為假數值 (Mock Waveform & Visualizer)
- **問題檔案**：[src-tauri/src/scanner/mod.rs:23-39](file:///f:/IDE/Music%20Studio%20Manager/src-tauri/src/scanner/mod.rs#L23-L39)、[src/components/player/FullPlayer.tsx:162-171](file:///f:/IDE/Music%20Studio%20Manager/src/components/player/FullPlayer.tsx#L162-L171)
- **程式碼事實**：
  ```rust
  pub fn generate_waveform_peaks(duration_ms: i64, seed_str: &str) -> String {
      let mut hash: u32 = 5381;
      for b in seed_str.bytes() { hash = ... }
      for i in 0..count {
          let pseudo = ...;
          peaks.push(value);
      }
      serde_json::to_string(&peaks)...
  }
  ```
  在掃描音樂時，波形振幅根本沒有解碼音訊 PCM，而是根據檔案路徑與 SHA-256 算出的偽隨機數字！
  在前端展開播放器時：
  ```ts
  const activeHeight = isPlaying ? 20 + Math.sin(i * 0.5 + currentTime * 3) * 35 + Math.cos(i * 0.2) * 20 : 10;
  ```
  視覺效果僅為一個以 `Math.sin()` 計算的純裝飾動畫，未連接 Web Audio `AnalyserNode`。
- **後果與風險**：
  - 專業音訊使用者無法看見真實音量波形，無法用於精確找尋靜音段或音效觸發點，嚴重損害專業軟體信譽。

#### (3) 播放清單功能殘缺 (Playlists View Broken Workflow)
- **問題檔案**：[src/components/views/PlaylistsView.tsx](file:///f:/IDE/Music%20Studio%20Manager/src/components/views/PlaylistsView.tsx)、[src/components/views/AllMusicView.tsx](file:///f:/IDE/Music%20Studio%20Manager/src/components/views/AllMusicView.tsx)
- **程式碼事實**：
  - `PlaylistsView.tsx` 只有建立清單的對話框與清單卡片，但卡片**完全沒有綁定點擊開啟事件**（第 78 行）。點擊任何清單均無反應，無法檢視清單內的曲目，無法從清單啟動播放。
  - 在音樂列表 `AllMusicView.tsx` 的每筆曲目列上，只有收藏、編輯與刪除三個按鈕，**完全沒有「加入播放清單」的介面**。
- **後果與風險**：
  - 使用者即使建立了清單，也無法把歌曲加入清單，更無法使用清單，該模組形同虛設。

#### (4) Tauri 正式發行建置失敗 (Release Build Version Mismatch)
- **問題檔案**：[package.json](file:///f:/IDE/Music%20Studio%20Manager/package.json)、[src-tauri/Cargo.toml](file:///f:/IDE/Music%20Studio%20Manager/src-tauri/Cargo.toml)
- **實測證據**：執行 `npx tauri build --no-bundle` 時立即報錯終止：
  ```text
  Error Found version mismatched Tauri packages. Make sure the NPM package and Rust crate versions are on the same major/minor releases:
  tauri (v2.12.7) : @tauri-apps/api (v2.13.0)
  ```
- **後果與風險**：
  - 目前專案無法產出正式 release 執行檔；且系統未安裝 NSIS 編譯器，無法產出安裝程式 `.exe`。

---

### 2. 重要缺陷 (P1 級)

#### (1) 資料庫查詢 N+1 嚴重效能隱患
- **問題檔案**：[src-tauri/src/db/mod.rs:293-310](file:///f:/IDE/Music%20Studio%20Manager/src-tauri/src/db/mod.rs#L293-L310)
- **程式碼事實**：
  ```rust
  for track in &mut tracks {
      let mut tag_stmt = conn.prepare("SELECT t.id, t.name... FROM tags t JOIN track_tags tt... WHERE tt.track_id = ?1")?;
      ...
  }
  ```
  在 `get_tracks` 查詢曲目時，每有一首曲目就單獨執行一次 SQL 查詢其標籤。若音樂庫有 5,000 首曲目，進入首頁將連續發送 5,001 次 SQL 查詢，將直接導致前端介面凍結與資料庫鎖定。
- **修復建議**：應改為單一 SQL `GROUP_CONCAT` 或一次性 `SELECT * FROM track_tags WHERE track_id IN (...)` 於記憶體聚合。

#### (2) 批次掃描寫入缺乏 Transaction 包裝
- **問題檔案**：[src-tauri/src/scanner/mod.rs:72-187](file:///f:/IDE/Music%20Studio%20Manager/src-tauri/src/scanner/mod.rs#L72-L187)
- **程式碼事實**：
  在 `scan_directory` 的迴圈中，針對每一筆掃描到的檔案個別呼叫 `db.insert_or_update_track(&track)`，每次呼叫各自獲取 Mutex 並單獨進行 SQLite 交易 commit。
- **後果與風險**：
  在掃描數千首音效素材時，硬碟每次 commit 都需做 WAL fsync 寫入，導致掃描速度大幅降低數十倍；若遇中途強制關閉，資料庫狀態將停留在半完成點。

#### (3) 工作區與音效設定為斷線介面 (Disconnected State)
- **問題檔案**：
  - [src/components/layout/Header.tsx:64-77](file:///f:/IDE/Music%20Studio%20Manager/src/components/layout/Header.tsx#L64-L77)：工作區下拉選單改變 `currentWorkspace` 後，在 `App.tsx` 完全未對 `AllMusicView` 的欄位定義、檢視模式或篩選器產生任何傳遞。
  - [src/components/views/SettingsView.tsx:32-34](file:///f:/IDE/Music%20Studio%20Manager/src/components/views/SettingsView.tsx#L32-L34)：輸出裝置、WASAPI 模式、緩衝區大小等下拉選單僅為本地 `useState`，未透過 IPC 傳至後端，未儲存至資料庫，亦未套用於音訊輸出。

#### (4) 音量標準化與直通模式的邏輯假象
- **問題檔案**：[src/context/AudioContext.tsx:189-211](file:///f:/IDE/Music%20Studio%20Manager/src/context/AudioContext.tsx#L189-L211)
- **程式碼事實**：
  - `volumeNormalization`：代碼寫死 `finalGain = Math.min(1.0, targetVol * 1.15)`。這只是把音量放大 15%，完全不具備偵測音訊 RMS、峰值或 EBU R128 響度運算。
  - `bitPerfectMode`：僅是判斷若開啟則 `filter.gain.value = 0`。但 Web Audio 的音訊管線仍會經過浮點數轉換與瀏覽器內部輸出，無法阻止 Windows WASAPI Shared Resampler 的重採樣。

#### (5) 資料庫 Schema 無法滿足多檔案位置規範
- **問題檔案**：[src-tauri/src/db/schema.rs:2-36](file:///f:/IDE/Music%20Studio%20Manager/src-tauri/src/db/schema.rs#L2-L36)
- **程式碼事實**：
  `tracks` 資料表將 `file_path TEXT NOT NULL UNIQUE` 設為單一欄位。
- **規格衝突**：
  規格書第 10 條明定：「每首音樂建立唯一 ID，檔案位置與音樂素材紀錄分開管理。同一音樂可關聯多個檔案位置，但必須區分原始檔、管理副本及備份副本」。現有 Schema 是一對一死綁定，無法表達同素材的多份實體副本。

---

### 3. 次要缺陷與未覆蓋項目 (P2 級)

1. **批次操作與匯出能力不足**：目前僅有純前端 JSON 下載，無 CSV、XLSX、M3U 播放清單與 ZIP 素材包打包匯出。
2. **缺乏資料庫遷移機制**：`src-tauri/src/db/mod.rs` 僅在初次執行 `CREATE TABLE IF NOT EXISTS`，若未來更新增加資料表欄位，將無法對既有使用者資料庫自動遷移。
3. **無背景檔案變更監聽 (File Watcher)**：未整合 Windows ReadDirectoryChangesW 或 `notify` crate，資料夾外部變更必須手動按「重新掃描」才能察覺。
4. **無無縫播放 (Gapless) 與淡入淡出**：目前換曲依賴 `<audio>` 標籤，無法消除換曲時數百毫秒的間隙。
5. **備份無加密保護**：規格書第 18 條提及「備份可加密」，目前 `create_backup_cmd` 為純檔案複製。

---

## 四、音訊引擎真實整合程度評估

| 評估維度 | 規格書宣稱 / 預定方案 | 程式碼真實狀態 | 整合百分比 | 審查分析與佐證 |
|---|---|---|---|---|
| **底層解碼核心** | Symphonia 純 Rust 解碼 | 完全未呼叫 | **0%** | `Cargo.toml` 雖引入 `symphonia`，但 `src-tauri` 程式碼中 0 處使用。 |
| **硬體輸出核心** | CPAL (WASAPI Shared / Exclusive) | 僅有裝置列舉 | **10%** | 僅呼叫 `host.output_devices()` 取得名稱清單，從未呼叫 `build_output_stream`。 |
| **前端播放管線** | 混合音訊架構 | HTML5 `<audio>` 標籤 | **100% (但非 Rust 核心)** | 由 Edge WebView2 瀏覽器內核處理 MP3/WAV/FLAC 解碼與輸出。 |
| **圖形等化器 (EQ)** | DSP 10-Band EQ | Web Audio BiquadFilter | **80% (限瀏覽器格式)** | Web Audio 串接 10 個濾波節點運作正常，但對瀏覽器不支援之格式無效。 |
| **無損直通輸出** | Bit-Perfect 直通 | 濾波器 Gain 歸零 | **20% (概念模擬)** | 音訊仍受系統重採樣影響，非硬體直通。 |
| **音量標準化** | 響度分析與增益平準 | 增益固定乘 1.15 | **5% (假實作)** | 無任何音訊響度演算法。 |
| **A-B 循環** | 取樣級精確循環 | DOM 事件輪詢 | **60%** | 功能可用，但精度受瀏覽器 timeupdate 週期限制。 |
| **波形分析** | 音訊振幅波形計算 | 假數據 (Hash Pseudo-Random) | **0% (假數據)** | 完全未讀取 PCM 振幅數據。 |

---

## 五、13 種音訊格式支援驗證矩陣

| 格式副檔名 | 匯入管理 | 中繼資料讀取 | 中繼資料寫回 | 解碼與實際播放 | 波形分析 | 綜合支援等級 |
|---|---|---|---|---|---|---|
| **MP3** | ✓ 已實作 | ✓ 已實作 (Lofty ID3) | ✓ 已實作 (含 .bak 復原) | ✓ 可播放 (Chromium) | ✗ 假數據 | **良好 (波形待補)** |
| **WAV** | ✓ 已實作 | ✓ 已實作 (Lofty RIFF) | ✓ 已實作 (Lofty) | ✓ 可播放 (Chromium) | ✗ 假數據 | **良好 (波形待補)** |
| **FLAC** | ✓ 已實作 | ✓ 已實作 (Lofty Vorbis) | ✓ 已實作 (Lofty) | ✓ 可播放 (Chromium) | ✗ 假數據 | **良好 (波形待補)** |
| **AAC** | ✓ 已實作 | △ 部分實作 | △ 部分實作 | ✓ 可播放 (WMF/Chromium) | ✗ 假數據 | **基本可用** |
| **M4A** | ✓ 已實作 | ✓ 已實作 (Lofty MP4) | ✓ 已實作 (Lofty) | ✓ 可播放 (Chromium) | ✗ 假數據 | **良好 (波形待補)** |
| **ALAC** | ✓ 已實作 | ✓ 已實作 (Lofty) | ✓ 已實作 (Lofty) | △ 需環境支援 | ✗ 假數據 | **部分可用** |
| **AIFF** | ✓ 已實作 | ✓ 已實作 (Lofty ID3) | ✓ 已實作 (Lofty) | ✗ **無法播放** (HTML5限制) | ✗ 假數據 | **僅限管理與標籤** |
| **APE** | ✓ 已實作 | ✓ 已實作 (Lofty APE) | △ 部分實作 | ✗ **無法播放** (HTML5限制) | ✗ 假數據 | **僅限管理與標籤** |
| **OGG** | ✓ 已實作 | ✓ 已實作 (Lofty Vorbis) | ✓ 已實作 (Lofty) | ✓ 可播放 (Chromium) | ✗ 假數據 | **良好 (波形待補)** |
| **OPUS** | ✓ 已實作 | ✓ 已實作 (Lofty Opus) | ✓ 已實作 (Lofty) | ✓ 可播放 (Chromium) | ✗ 假數據 | **良好 (波形待補)** |
| **WMA** | ✓ 已實作 | △ 部分實作 (Lofty ASF) | ✗ 不支援 | ✗ **無法播放** (HTML5限制) | ✗ 假數據 | **僅限管理歸檔** |
| **DSF** | ✓ 已實作 | ✓ 已實作 (Lofty ID3) | ✗ 不支援 | ✗ **無法播放** (需專用DAC) | ✗ 假數據 | **僅限管理歸檔** |
| **DFF** | ✓ 已實作 | ✗ 不支援 | ✗ 不支援 | ✗ **無法播放** (需專用DAC) | ✗ 假數據 | **僅限管理歸檔** |

> **查驗結論**：目前系統僅有 MP3, WAV, FLAC, M4A, OGG, OPUS 具備端到端完整管理與播放能力。其餘格式（AIFF, APE, WMA, DSF, DFF）在未真正導入 Rust 解碼串流前，**不可標示為具備播放能力**。

---

## 六、資料庫與檔案安全檢查結論

1. **實體音檔防護 (Pass)**：
   - 經單元測試與程式碼審查，`delete_track` 確切只刪除 SQLite 記錄，不刪除實體檔案。
   - `safe_write_back` 具備前置備份與校驗後置還原機制。
2. **完整性保護 (Pass)**：
   - SHA-256 分塊計算運作正常，比對機制健全。
3. **備份與還原防護 (Pass)**：
   - 還原時自動建立 `pre_restore_backup.db`，且僅置換資料庫檔案，不誤刪使用者音樂原檔。
4. **交易與併發隱患 (Warning)**：
   - `Database` 以 `Mutex<rusqlite::Connection>` 單一鎖保護，高頻存取下容易造成鎖競爭。
   - 缺少 SQLite Transaction 批次加速，大量匯入效能低下。
   - 缺少 Schema 遷移機制（Migration Versioning）。

---

## 七、測試結果與未覆蓋範圍

### 1. 現有測試覆蓋範圍
- `src-tauri/src/tests.rs`：
  - `test_database_init_and_seed` (通過)
  - `test_track_crud_and_non_destructive_safety` (通過)
  - `test_version_management` (通過)
  - `test_format_capabilities_matrix` (通過)
  - `test_backup_and_restore` (通過)

### 2. 尚未覆蓋之測試範圍
- **音訊格式播放測試**：沒有任何針對各格式實際解碼、播放進度與音訊輸出之自動化測試。
- **大量資料庫效能測試**：未進行 10,000+ 筆素材庫存下的查詢與篩選延遲測試（N+1 查詢在此情況下會暴露嚴重問題）。
- **八小時長時間播放測試**：未執行記憶體洩漏與音訊緩衝累積測試。
- **前後端端到端整合測試 (E2E)**：未進行實際 UI 點擊、對話框與 IPC 的自動化驅動測試。

---

## 八、正式 Windows 建置狀態

| 建置目標 | 測試指令 | 狀態 | 阻礙原因與細節 |
|---|---|---|---|
| **前端靜態檔案** | `npm run build` | **SUCCESS** | 2192 模組成功轉譯，產出於 `dist/`。 |
| **Rust 模組編譯** | `cargo check` | **SUCCESS** | 透過 `dev-env.ps1` 載入 Windows SDK，編譯正常。 |
| **單元測試** | `cargo test` | **SUCCESS** | 5 項單元測試全數通過。 |
| **Tauri 本機執行檔** | `tauri build --no-bundle` | **FAILED** | `@tauri-apps/api (v2.13.0)` 與 `tauri crate (v2.12.7)` minor 版本不符報錯。 |
| **Windows 安裝套件** | `tauri build` (.msi / .exe) | **FAILED** | 缺少 NSIS (`makensis.exe`) 與 WiX 工具鏈支援。 |

---

## 九、問題嚴重性等級清單 (Issue Backlog)

### 🔴 P0 級問題（必須優先解決的阻礙性問題）
1. **[P0-1] Tauri 相依套件版本不相容修復**：統一 `@tauri-apps/api` 與 `tauri` crate 版本至相同 minor release，確保 `tauri build` 可順利編譯 Windows 執行檔。
2. **[P0-2] 播放清單工作流接通**：
   - 於 `PlaylistsView.tsx` 實作點擊展開清單曲目列表與一鍵播放功能。
   - 於 `AllMusicView.tsx` 增加右鍵或選單按鈕「加入播放清單」。
3. **[P0-3] 波形數據生成實作真實音訊分析或明確標示**：
   - 移除 `generate_waveform_peaks` 中的 SHA-256 假偽隨機算法，改由 Rust 端解碼讀取音訊峰值（PCM Peak RMS Extraction），或暫以「待波形分析」標記，不得輸出假數據。
4. **[P0-4] 釐清音訊架構與格式支援定位**：
   - 將「Symphonia/CPAL/WASAPI Exclusive」明確歸入下階段開發路徑，或於當前階段正式在 Rust 端完成 Symphonia 解碼管道串接；不得在文件與介面中將尚未接通的 CPAL/Symphonia 宣稱為已完成。

---

### 🟡 P1 級問題（重要功能缺失與架構缺陷）
1. **[P1-1] 消除資料庫 N+1 查詢**：改寫 `Database::get_tracks`，避免在每一筆 track 上都做一次 SQL 標籤查詢。
2. **[P1-2] 批次掃描寫入引入 Transaction**：在 `scan_directory` 批次寫入時使用 `conn.transaction()`，提升大量匯入速度。
3. **[P1-3] 工作區選擇器 (Workspace) 真實連通**：將 Header 的工作區狀態傳入 `AllMusicView`，並真正綁定欄位顯示與版面配置切換。
4. **[P1-4] 輸出裝置設定連通**：將 Settings 中的音訊裝置與偏好設定持久化至 SQLite `app_settings` 資料表。
5. **[P1-5] 音量標準化與直通模式真實化或修正說明**：修正 `volumeNormalization` 固定乘 1.15 的假算法，修正直通模式的說明以符合客觀事實。
6. **[P1-6] 資料庫 Schema 加入 Migration 版本控制**：建立 `PRAGMA user_version` 或遷移機制。
7. **[P1-7] 補齊「音樂片段管理 (Cues / Slices)」資料模型**：依據規格書第 14 條補充欄位與介面。

---

### 🟢 P2 級問題（次要功能與體驗優化）
1. **[P2-1] 擴充資料匯出功能**：實作 CSV、M3U 播放清單檔案匯出。
2. **[P2-2] 補全批次操作**：支援批次套用/移除標籤與批次改名衝突預覽。
3. **[P2-3] 資料夾樹狀檢視 (Folder Browser)**：允許使用者點開目錄檢視個別音檔。
4. **[P2-4] 資料庫結構解耦**：將 `tracks.file_path` 解耦為獨立的多實體副本表。
5. **[P2-5] 備份加密選項支援**。

---

## 十、下一階段建議修復與開發順序 (Action Plan)

建議在進入下一階段前，依照下列四個步驟循序推進：

### 階段 2.1：解除建置阻礙與接通既有工作流 (解決 P0)
1. **修復 Tauri 版本相依性**：將 `package.json` 中的 `@tauri-apps/api` 釘選至對應之 `~2.12.0`（或將 Rust 依賴同步升級至 2.13），驗證 `npx tauri build --no-bundle` 可產出可執行的 Windows `.exe`。
2. **打通播放清單工作流**：
   - 於 `AllMusicView` 增加「加入播放清單」下拉按鈕。
   - 於 `PlaylistsView` 增加「點擊播放清單卡片進入清單檢視」與「播放此清單曲目」。
3. **客觀校正音訊宣稱與假數據**：
   - 清除波形中的 SHA-256 偽隨機生成邏輯，在真正引入 PCM 解碼分析前，清楚標示為「未分析」或改寫為輕量真實峰值取樣。
   - 修正 FullPlayer 的假波形動畫，連接 Web Audio 真正的 `AnalyserNode` 以反映當前音量。

### 階段 2.2：資料庫與系統效能重構 (解決 P1)
1. 重構 `db/mod.rs`：消除 `get_tracks` 的 N+1 查詢，改為一次性關聯讀取。
2. 在 `scanner/mod.rs` 中引入 SQLite Transaction，確保大量檔案掃描匯入具備秒級效能與交易原子性。
3. 將工作區切換器 (Workspace) 真正綁定到音樂列表的欄位顯示過濾上。

### 階段 2.3：模組化音訊核心與格式真正落地 (落實音訊引擎)
1. 實作 Rust 原生音訊解碼服務或外掛通道（結合 Symphonia），解決非瀏覽器原生格式（AIFF, APE）之播放問題。
2. 評估與實作真正的 CPAL 音訊輸出串流或確立 WebView2 與原生輸出的分工邊界。

---

**審查結論聲明**：  
本報告已完整反映專案原始碼現況，已提交至 [docs/CODE_AUDIT_REPORT.md](file:///f:/IDE/Music%20Studio%20Manager/docs/CODE_AUDIT_REPORT.md)，未對專案程式碼執行擅自修改。請審閱報告內容並確認後續修復優先級。
