pub mod flac;
pub mod waveform;

use cpal::traits::{DeviceTrait, HostTrait};
use crate::models::{AudioDeviceInfo, FormatCapability};

pub fn get_format_capabilities() -> Vec<FormatCapability> {
    vec![
        FormatCapability {
            extension: "MP3".to_string(),
            format_name: "MPEG Audio Layer III".to_string(),
            can_import: true,
            can_metadata: true,
            can_playback: true,
            can_waveform: true,
            can_special_output: true,
            notes: "原生支援完整解碼與中繼資料標籤讀寫 (ID3v1/ID3v2)".to_string(),
        },
        FormatCapability {
            extension: "WAV".to_string(),
            format_name: "Waveform Audio File Format".to_string(),
            can_import: true,
            can_metadata: true,
            can_playback: true,
            can_waveform: true,
            can_special_output: true,
            notes: "無損未壓縮 PCM，極佳相容性與低延遲輸出".to_string(),
        },
        FormatCapability {
            extension: "FLAC".to_string(),
            format_name: "Free Lossless Audio Codec".to_string(),
            can_import: true,
            can_metadata: true,
            can_playback: true,
            can_waveform: true,
            can_special_output: true,
            notes: "支援 Vorbis Comments 標籤、24-bit/192kHz 高解析度音訊".to_string(),
        },
        FormatCapability {
            extension: "OGG".to_string(),
            format_name: "Ogg Vorbis".to_string(),
            can_import: true,
            can_metadata: true,
            can_playback: true,
            can_waveform: true,
            can_special_output: false,
            notes: "常見於遊戲音效與背景音樂，支援完整解碼".to_string(),
        },
        FormatCapability {
            extension: "OPUS".to_string(),
            format_name: "Opus Audio".to_string(),
            can_import: true,
            can_metadata: true,
            can_playback: true,
            can_waveform: true,
            can_special_output: false,
            notes: "低延遲高效率語音與音樂壓縮格式".to_string(),
        },
        FormatCapability {
            extension: "AAC".to_string(),
            format_name: "Advanced Audio Coding".to_string(),
            can_import: true,
            can_metadata: true,
            can_playback: true,
            can_waveform: true,
            can_special_output: false,
            notes: "標準有損串流編碼，透過 Symphonia/MediaFoundation 解碼".to_string(),
        },
        FormatCapability {
            extension: "M4A".to_string(),
            format_name: "MPEG-4 Audio".to_string(),
            can_import: true,
            can_metadata: true,
            can_playback: true,
            can_waveform: true,
            can_special_output: false,
            notes: "支援 AAC/ALAC 容器與 QuickTime 標籤結構".to_string(),
        },
        FormatCapability {
            extension: "ALAC".to_string(),
            format_name: "Apple Lossless Audio Codec".to_string(),
            can_import: true,
            can_metadata: true,
            can_playback: true,
            can_waveform: true,
            can_special_output: true,
            notes: "Apple 無損編碼，支援完整管理與解碼".to_string(),
        },
        FormatCapability {
            extension: "AIFF".to_string(),
            format_name: "Audio Interchange File Format".to_string(),
            can_import: true,
            can_metadata: true,
            can_playback: true,
            can_waveform: true,
            can_special_output: true,
            notes: "Apple 標準 PCM 無損格式，支援完整 ID3/AIFF 標籤".to_string(),
        },
        FormatCapability {
            extension: "APE".to_string(),
            format_name: "Monkey's Audio".to_string(),
            can_import: true,
            can_metadata: true,
            can_playback: true,
            can_waveform: false,
            can_special_output: false,
            notes: "APE 無損格式，支援音樂庫管理與標籤讀取".to_string(),
        },
        FormatCapability {
            extension: "WMA".to_string(),
            format_name: "Windows Media Audio".to_string(),
            can_import: true,
            can_metadata: true,
            can_playback: false,
            can_waveform: false,
            can_special_output: false,
            notes: "微軟舊版音訊格式；支援音樂庫歸檔與中繼資料，播放需轉碼".to_string(),
        },
        FormatCapability {
            extension: "DSF".to_string(),
            format_name: "Direct Stream Digital File".to_string(),
            can_import: true,
            can_metadata: true,
            can_playback: false,
            can_waveform: false,
            can_special_output: true,
            notes: "1-bit 高解析音訊；V1.0 支援音樂庫管理與 ID3 中繼資料，DSD 原生直通待專業 DAC 模組驗證".to_string(),
        },
        FormatCapability {
            extension: "DFF".to_string(),
            format_name: "DSD Interchange File Format".to_string(),
            can_import: true,
            can_metadata: true,
            can_playback: false,
            can_waveform: false,
            can_special_output: true,
            notes: "DSDIFF 格式；V1.0 支援音樂庫管理與基本讀取，播放需 DoP 或 DSD 轉 PCM 專用模式".to_string(),
        },
    ]
}

pub fn get_audio_devices() -> Vec<AudioDeviceInfo> {
    let host = cpal::default_host();
    let default_device_name = host.default_output_device().and_then(|d| d.name().ok());

    let mut devices = Vec::new();

    if let Ok(device_iter) = host.output_devices() {
        for device in device_iter {
            if let Ok(name) = device.name() {
                let is_default = default_device_name.as_ref().map(|d| d == &name).unwrap_or(false);

                let mut min_rate = 44100;
                let mut max_rate = 192000;
                let mut channels = 2;
                let mut default_rate = 48000;

                if let Ok(default_config) = device.default_output_config() {
                    channels = default_config.channels();
                    default_rate = default_config.sample_rate().0;
                }

                if let Ok(configs) = device.supported_output_configs() {
                    for c in configs {
                        let min_r = c.min_sample_rate().0;
                        let max_r = c.max_sample_rate().0;
                        if min_r < min_rate {
                            min_rate = min_r;
                        }
                        if max_r > max_rate {
                            max_rate = max_r;
                        }
                    }
                }

                devices.push(AudioDeviceInfo {
                    name,
                    is_default,
                    max_channels: channels,
                    min_sample_rate: min_rate,
                    max_sample_rate: max_rate,
                    default_sample_rate: default_rate,
                    supported_formats: vec!["WASAPI Shared".to_string(), "WASAPI Exclusive".to_string()],
                });
            }
        }
    }

    devices
}
