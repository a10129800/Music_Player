# Changelog

All notable changes to **Music Studio Manager** will be documented in this file.

## [1.0.0] - 2026-11-28

### Added
- **Core Desktop Architecture**:
  - Tauri 2 framework with native Rust backend and React 19 frontend.
  - High performance local SQLite database configured with WAL mode and foreign key integrity.
  - Responsive 3-panel UI layout: Collapsible left navigation sidebar, central workspace, persistent bottom mini-player.
  - Multilingual support: Traditional Chinese (繁體中文, default), Simplified Chinese (简体中文), English.
  - Theme switching: Dark (Studio default), Light, Follow Windows.
- **Material Management**:
  - Support for 7 material categories: 一般歌曲 (Song), 背景音樂 BGM (BGM), 音效 SFX (SFX), 環境音 (Ambience), 影片配樂 (Soundtrack), 遊戲音樂 (Game Audio), 演奏／純音樂 (Instrumental).
  - Flexible source tracking: Personal Collection, Web Download, AI Generated (Suno, Udio, etc.), Game Music, Self-recorded, Custom.
  - Dual import options: Non-destructive In-Place Indexing vs Copy Import into dedicated storage.
  - Full SHA-256 cryptographic hashing on every imported track.
  - 13 audio formats supported in the management matrix: MP3, WAV, FLAC, AAC, M4A, ALAC, AIFF, APE, OGG, OPUS, WMA, DSF, DFF.
- **Audio Engine & Player**:
  - Persistent bottom mini-player that continues playing across page navigation.
  - Expandable Full Player with interactive canvas visualizer and synchronized lyrics/notes display.
  - 10-Band Graphic Equalizer with presets (Flat, Bass+, Vocal, Treble+).
  - Bit-Perfect Direct Output mode (bypasses all software DSP/EQ for pure uncolored audio).
  - A-B loop segment repetition with precision seek and scrub.
  - Playback speed adjustment (0.5x, 0.75x, 1.0x, 1.25x, 1.5x, 2.0x).
  - Independent playback queue with drag-and-drop / index controls.
  - Volume normalization and mute toggle.
- **Metadata & Versions**:
  - SQLite metadata first, with optional Safe Write-Back to physical audio tags.
  - Safe Write-Back mechanism creates `.bak` copy, verifies SHA-256 post-write, and automatically rolls back if errors occur.
  - Multiple audio versions per track: Original, Modified, Remix, Derivative, with primary version indicator.
  - Project usage history tracking for game and film production.
  - Tag management across Emotion, Scene, Genre, and Custom categories.
- **Safety, Backup & System**:
  - Whole library SHA-256 integrity scanner detecting missing, moved, or externally modified files.
  - Pre-restore snapshot mechanism (`pre_restore_backup.db`) safeguarding current state before restore.
  - Automated unit test suite with 100% pass rate.
  - Comprehensive Software Bill of Materials (SBOM) and third-party license registry.
