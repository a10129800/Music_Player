# 第三方套件授權清單與軟體物料清單 (SBOM)

本文件遵循《Music Studio Manager V1.0 正式開發規格書》第十九條「第三方授權」規範編製。  
Music Studio Manager 嚴格優先採用允許商業發行的開源授權（MIT, Apache-2.0, ISC, MPL-2.0），所有套件均經授權審查。

---

## 軟體物料清單 (Software Bill of Materials)

| 套件名稱 | 模組層級 | 發行版本 | 授權條款 | 專案首頁 / 源碼倉庫 | 在本軟體中之職責 |
|---|---|---|---|---|---|
| **tauri** | 桌面核心 | 2.12 | MIT / Apache-2.0 | https://github.com/tauri-apps/tauri | 提供 Windows 桌面應用視窗、安全 IPC 通訊與生命週期管理 |
| **tauri-plugin-dialog** | 原生擴充 | 2.8 | MIT / Apache-2.0 | https://github.com/tauri-apps/plugins-workspace | Windows 原生資料夾與檔案瀏覽選取視窗 |
| **tauri-plugin-opener** | 原生擴充 | 2.7 | MIT / Apache-2.0 | https://github.com/tauri-apps/plugins-workspace | 開啟本機檔案目錄與外部連結 |
| **rusqlite** | 資料庫 | 0.33 | MIT | https://github.com/rusqlite/rusqlite | 嵌入式 SQLite 關聯式資料庫引擎，支援 WAL 模式與高併發交易 |
| **lofty** | 音訊處理 | 0.21 | MIT / Apache-2.0 | https://github.com/Serial-ATA/lofty-rs | 跨格式音訊中繼資料讀取與安全寫回 (ID3, Vorbis, MP4, APE) |
| **cpal** | 音訊輸出 | 0.15 | Apache-2.0 | https://github.com/RustAudio/cpal | Windows WASAPI (Shared / Exclusive Mode) 音訊裝置列舉與驅動 |
| **symphonia** | 音訊解碼 | 0.5 | MPL-2.0 | https://github.com/pdeljanov/Symphonia | 純 Rust 現代音訊解碼核心，支援 FLAC, MP3, WAV, AAC, Vorbis 等格式 |
| **sha2** | 密碼學 | 0.10 | MIT / Apache-2.0 | https://github.com/RustCrypto/hashes | SHA-256 密碼學雜湊計算，用於全庫檔案完整性校驗與防竄改 |
| **hex** | 資料處理 | 0.4 | MIT / Apache-2.0 | https://github.com/KokaKiwi/rust-hex | 十六進位字串編解碼 |
| **uuid** | 資料處理 | 1.10 | MIT / Apache-2.0 | https://github.com/uuid-rs/uuid | 生成 RFC 4122 第四版 (v4) 唯一辨識碼 |
| **chrono** | 系統時間 | 0.4 | MIT / Apache-2.0 | https://github.com/chronotope/chrono | 時間戳記計算與 ISO-8601 / RFC 3339 序列化 |
| **walkdir** | 檔案系統 | 2.5 | Unlicense / MIT | https://github.com/BurntSushi/walkdir | 遞迴資料夾目錄走訪與音訊副檔名掃描 |
| **base64** | 資料處理 | 0.22 | MIT / Apache-2.0 | https://github.com/marshallpierce/rust-base64 | 封面圖像與音訊串流 base64 轉換 |
| **serde / serde_json** | 資料交換 | 1.0 | MIT / Apache-2.0 | https://github.com/serde-rs/serde | 跨語言資料結構序列化與反序列化 |
| **React** | 前端核心 | 19.1 | MIT | https://react.dev | 響應式組件化前端介面引擎 |
| **react-dom** | 前端核心 | 19.1 | MIT | https://react.dev | React DOM 渲染器 |
| **tailwindcss** | 樣式系統 | 4.0 | MIT | https://tailwindcss.com | 現代化實用優先 CSS 樣式系統 |
| **lucide-react** | 圖示庫 | 0.400 | ISC | https://lucide.dev | 現代向量圖示組件庫 |
| **clsx / tailwind-merge** | 前端輔助 | 2.1 | MIT | https://github.com/lukeed/clsx | 條件式樣式類別名稱合併 |

---

## 授權義務評估結論

1. 本專案所使用之開源套件均為寬鬆型（Permissive）開源授權（如 MIT, Apache-2.0, ISC）或弱傳染性模組授權（MPL-2.0 僅約束 Symphonia 本身源碼修改，本專案以動態庫或 Cargo 依賴方式引入，無污染專利或閉源限制）。
2. 本專案**未包含** GPL、AGPL 等具有強傳染性或限制商業分發之授權元件。
3. 本專案發行時於安裝目錄包含本授權聲明文件，完全滿足所有依賴套件之 Attribution 告知義務。
