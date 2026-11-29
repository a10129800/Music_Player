import React, { useEffect, useState } from 'react';
import {
  Settings,
  Volume2,
  Cpu,
  Shield,
  FileCode,
  Globe,
  Sun,
  Moon,
  Monitor,
  CheckCircle,
} from 'lucide-react';
import { invoke } from '@tauri-apps/api/core';
import { AudioDeviceInfo } from '../../types';
import { Language, translations } from '../../i18n';

interface SettingsViewProps {
  theme: 'dark' | 'light' | 'system';
  onSetTheme: (th: 'dark' | 'light' | 'system') => void;
  lang: Language;
  onSetLang: (l: Language) => void;
}

export const SettingsView: React.FC<SettingsViewProps> = ({
  theme,
  onSetTheme,
  lang,
  onSetLang,
}) => {
  const t = translations[lang];
  const [devices, setDevices] = useState<AudioDeviceInfo[]>([]);
  const [selectedDevice, setSelectedDevice] = useState<string>('');
  const [outputMode, setOutputMode] = useState<'shared' | 'exclusive'>('shared');
  const [bufferSize, setBufferSize] = useState<number>(256);

  useEffect(() => {
    invoke<AudioDeviceInfo[]>('get_audio_devices_cmd')
      .then((devs) => {
        setDevices(devs);
        const def = devs.find((d) => d.is_default);
        if (def) setSelectedDevice(def.name);
      })
      .catch(console.error);
  }, []);

  const thirdPartyLicenses = [
    { name: 'Tauri 2', version: '2.12', license: 'MIT / Apache-2.0', url: 'https://tauri.app', role: '桌面框架與本機安全核心' },
    { name: 'rusqlite', version: '0.33', license: 'MIT', url: 'https://github.com/rusqlite/rusqlite', role: 'SQLite 嵌入式關聯資料庫' },
    { name: 'lofty', version: '0.21', license: 'MIT / Apache-2.0', url: 'https://github.com/Serial-ATA/lofty-rs', role: '跨格式音訊中繼資料與標籤引擎' },
    { name: 'cpal', version: '0.15', license: 'Apache-2.0', url: 'https://github.com/RustAudio/cpal', role: 'Windows WASAPI 音訊輸出核心' },
    { name: 'symphonia', version: '0.5', license: 'MPL-2.0', url: 'https://github.com/pdeljanov/Symphonia', role: '純 Rust 音訊解碼與多媒體容器格式' },
    { name: 'sha2 & hex', version: '0.10', license: 'MIT / Apache-2.0', url: 'https://github.com/RustCrypto/hashes', role: 'SHA-256 密碼學檔案完整性保護' },
    { name: 'React', version: '19.1', license: 'MIT', url: 'https://react.dev', role: '前端響應式介面框架' },
    { name: 'Tailwind CSS', version: '4.0', license: 'MIT', url: 'https://tailwindcss.com', role: '專業深色主題樣式系統' },
    { name: 'Lucide React', version: '0.400', license: 'ISC', url: 'https://lucide.dev', role: '高解析向量工作站圖示' },
  ];

  return (
    <div className="p-8 space-y-8 overflow-y-auto h-full custom-scrollbar">
      <div>
        <h1 className="text-2xl font-bold text-white tracking-tight flex items-center gap-2">
          <Settings className="w-6 h-6 text-indigo-400" />
          <span>偏好設定與音訊輸出設定</span>
        </h1>
        <p className="text-xs text-slate-400 mt-1">
          配置 Windows WASAPI 輸出模式、語言環境、外觀主題與第三方開源授權 SBOM 清單。
        </p>
      </div>

      {/* Audio Engine Configuration */}
      <div className="bg-slate-900/70 border border-slate-800 rounded-3xl p-6 shadow-sm space-y-5">
        <h2 className="text-base font-bold text-white flex items-center gap-2">
          <Volume2 className="w-5 h-5 text-indigo-400" />
          <span>Windows 音訊輸出與裝置</span>
        </h2>

        <div className="grid grid-cols-1 md:grid-cols-2 gap-4">
          <div>
            <label className="block text-xs font-medium text-slate-400 mb-1.5">
              輸出裝置 (WASAPI)
            </label>
            <select
              value={selectedDevice}
              onChange={(e) => setSelectedDevice(e.target.value)}
              className="w-full px-3.5 py-2.5 bg-slate-950 border border-slate-800 rounded-xl text-xs text-white focus:outline-none focus:border-indigo-500"
            >
              {devices.map((d) => (
                <option key={d.name} value={d.name}>
                  {d.name} {d.is_default ? '(系統預設)' : ''}
                </option>
              ))}
            </select>
          </div>

          <div>
            <label className="block text-xs font-medium text-slate-400 mb-1.5">
              輸出模式 (Output Mode)
            </label>
            <select
              value={outputMode}
              onChange={(e) => setOutputMode(e.target.value as 'shared' | 'exclusive')}
              className="w-full px-3.5 py-2.5 bg-slate-950 border border-slate-800 rounded-xl text-xs text-white focus:outline-none focus:border-indigo-500"
            >
              <option value="shared">WASAPI Shared Mode (共用模式 • 推薦日常)</option>
              <option value="exclusive">WASAPI Exclusive Mode (獨占模式 • 位元直通 Bit-Perfect)</option>
            </select>
          </div>

          <div>
            <label className="block text-xs font-medium text-slate-400 mb-1.5">
              緩衝區大小 (Buffer Size)
            </label>
            <select
              value={bufferSize}
              onChange={(e) => setBufferSize(parseInt(e.target.value))}
              className="w-full px-3.5 py-2.5 bg-slate-950 border border-slate-800 rounded-xl text-xs text-white focus:outline-none focus:border-indigo-500 font-mono"
            >
              <option value="128">128 samples (極低延遲 - 2.9ms)</option>
              <option value="256">256 samples (平衡預設 - 5.8ms)</option>
              <option value="512">512 samples (高穩定度 - 11.6ms)</option>
              <option value="1024">1024 samples (大型無損檔案安全緩衝)</option>
            </select>
          </div>

          <div>
            <label className="block text-xs font-medium text-slate-400 mb-1.5">
              DSD 解碼策略
            </label>
            <div className="px-3.5 py-2.5 bg-slate-950/60 border border-slate-800 rounded-xl text-xs text-slate-300">
              DSD 轉 PCM 模式 (需專用 DAC 啟用 DoP 原生直通)
            </div>
          </div>
        </div>
      </div>

      {/* Appearance & Language */}
      <div className="bg-slate-900/70 border border-slate-800 rounded-3xl p-6 shadow-sm space-y-5">
        <h2 className="text-base font-bold text-white flex items-center gap-2">
          <Globe className="w-5 h-5 text-indigo-400" />
          <span>介面與語言</span>
        </h2>

        <div className="grid grid-cols-1 md:grid-cols-2 gap-4">
          <div>
            <label className="block text-xs font-medium text-slate-400 mb-1.5">
              外觀色彩主題
            </label>
            <div className="grid grid-cols-3 gap-2">
              <button
                onClick={() => onSetTheme('dark')}
                className={`flex items-center justify-center gap-2 py-2 px-3 rounded-xl border text-xs font-medium transition ${
                  theme === 'dark' ? 'bg-indigo-600 border-indigo-500 text-white' : 'bg-slate-950 border-slate-800 text-slate-400'
                }`}
              >
                <Moon className="w-3.5 h-3.5" />
                <span>深色模式</span>
              </button>
              <button
                onClick={() => onSetTheme('light')}
                className={`flex items-center justify-center gap-2 py-2 px-3 rounded-xl border text-xs font-medium transition ${
                  theme === 'light' ? 'bg-indigo-600 border-indigo-500 text-white' : 'bg-slate-950 border-slate-800 text-slate-400'
                }`}
              >
                <Sun className="w-3.5 h-3.5" />
                <span>淺色模式</span>
              </button>
              <button
                onClick={() => onSetTheme('system')}
                className={`flex items-center justify-center gap-2 py-2 px-3 rounded-xl border text-xs font-medium transition ${
                  theme === 'system' ? 'bg-indigo-600 border-indigo-500 text-white' : 'bg-slate-950 border-slate-800 text-slate-400'
                }`}
              >
                <Monitor className="w-3.5 h-3.5" />
                <span>跟隨系統</span>
              </button>
            </div>
          </div>

          <div>
            <label className="block text-xs font-medium text-slate-400 mb-1.5">
              語言環境 (Language)
            </label>
            <select
              value={lang}
              onChange={(e) => onSetLang(e.target.value as Language)}
              className="w-full px-3.5 py-2.5 bg-slate-950 border border-slate-800 rounded-xl text-xs text-white focus:outline-none focus:border-indigo-500"
            >
              <option value="zh-TW">繁體中文 (預設)</option>
              <option value="zh-CN">简体中文</option>
              <option value="en">English (US)</option>
            </select>
          </div>
        </div>
      </div>

      {/* Third Party Licenses & SBOM */}
      <div className="bg-slate-900/70 border border-slate-800 rounded-3xl p-6 shadow-sm space-y-4">
        <div>
          <h2 className="text-base font-bold text-white flex items-center gap-2">
            <Shield className="w-5 h-5 text-emerald-400" />
            <span>第三方套件授權聲明與軟體物料清單 (SBOM)</span>
          </h2>
          <p className="text-xs text-slate-400 mt-1">
            遵循規格書第 19 條規範：嚴格採用允許商業發行之授權套件，保留完整名稱、版本及授權條款清單。
          </p>
        </div>

        <div className="border border-slate-800 rounded-2xl overflow-hidden">
          <table className="w-full text-left border-collapse text-xs">
            <thead className="bg-slate-950/80 border-b border-slate-800 text-slate-400">
              <tr>
                <th className="py-2.5 px-3">套件名稱</th>
                <th className="py-2.5 px-3">版本</th>
                <th className="py-2.5 px-3">授權條款</th>
                <th className="py-2.5 px-3">用途與職責</th>
              </tr>
            </thead>
            <tbody className="divide-y divide-slate-800/40">
              {thirdPartyLicenses.map((lic) => (
                <tr key={lic.name} className="hover:bg-slate-800/30">
                  <td className="py-2.5 px-3 font-semibold text-white">
                    <a href={lic.url} target="_blank" rel="noreferrer" className="text-indigo-400 hover:underline">
                      {lic.name}
                    </a>
                  </td>
                  <td className="py-2.5 px-3 font-mono text-slate-300">{lic.version}</td>
                  <td className="py-2.5 px-3 font-mono text-emerald-400">{lic.license}</td>
                  <td className="py-2.5 px-3 text-slate-400 text-[11px]">{lic.role}</td>
                </tr>
              ))}
            </tbody>
          </table>
        </div>
      </div>
    </div>
  );
};
