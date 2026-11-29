import React, { useEffect, useState } from 'react';
import { Cpu, Check, X, AlertTriangle, ShieldCheck, Info } from 'lucide-react';
import { invoke } from '@tauri-apps/api/core';
import { FormatCapability } from '../../types';
import { Language, translations } from '../../i18n';

interface FormatsViewProps {
  lang: Language;
}

export const FormatsView: React.FC<FormatsViewProps> = ({ lang }) => {
  const [capabilities, setCapabilities] = useState<FormatCapability[]>([]);
  const [loading, setLoading] = useState(true);
  const t = translations[lang];

  useEffect(() => {
    invoke<FormatCapability[]>('get_format_capabilities_cmd')
      .then((data) => {
        setCapabilities(data);
        setLoading(false);
      })
      .catch((err) => {
        console.error('Failed to load format capabilities:', err);
        setLoading(false);
      });
  }, []);

  return (
    <div className="p-8 space-y-6 overflow-y-auto h-full custom-scrollbar">
      {/* Header */}
      <div>
        <h1 className="text-2xl font-bold text-white tracking-tight flex items-center gap-2">
          <Cpu className="w-6 h-6 text-indigo-400" />
          <span>13 種音訊格式支援相容矩陣</span>
        </h1>
        <p className="text-xs text-slate-400 mt-1">
          依據規格書第 4.4 條與第 7 條規範：嚴格區分「匯入管理」、「中繼資料讀取」、「解碼播放」、「波形分析」與「特殊輸出模式」。不得把尚未驗證的格式標示為完整支援。
        </p>
      </div>

      {/* Safety Notice */}
      <div className="p-4 rounded-2xl bg-amber-500/10 border border-amber-500/30 flex items-start gap-3">
        <AlertTriangle className="w-5 h-5 text-amber-400 shrink-0 mt-0.5" />
        <div className="text-xs text-amber-200 leading-relaxed">
          <span className="font-bold">真實支援狀態宣告：</span>
          Music Studio Manager 遵循誠實架構原則，對於 WMA、DSF、DFF 等特殊或舊格式，完整支援檔案索引、中繼資料管理與 SHA-256 完整性校驗；其音訊解碼與 DSD 原生直通需經專業 DAC 驗證，不虛假宣傳。
        </div>
      </div>

      {/* Capabilities Table */}
      <div className="bg-slate-900/60 border border-slate-800 rounded-3xl overflow-hidden shadow-sm">
        <table className="w-full text-left border-collapse text-xs">
          <thead className="bg-slate-950/80 border-b border-slate-800 text-slate-400 font-medium">
            <tr>
              <th className="py-3.5 px-4">副檔名</th>
              <th className="py-3.5 px-4">格式全稱</th>
              <th className="py-3.5 px-4 text-center">匯入及管理</th>
              <th className="py-3.5 px-4 text-center">讀取中繼資料</th>
              <th className="py-3.5 px-4 text-center">解碼及播放</th>
              <th className="py-3.5 px-4 text-center">波形分析</th>
              <th className="py-3.5 px-4 text-center">特殊輸出/直通</th>
              <th className="py-3.5 px-4">技術評估與相容性備註</th>
            </tr>
          </thead>
          <tbody className="divide-y divide-slate-800/40">
            {capabilities.map((cap) => (
              <tr key={cap.extension} className="hover:bg-slate-800/40 transition">
                <td className="py-3 px-4 font-mono font-bold text-indigo-300">
                  .{cap.extension.toLowerCase()}
                </td>
                <td className="py-3 px-4 text-slate-200 font-medium">{cap.format_name}</td>
                <td className="py-3 px-4 text-center">
                  {cap.can_import ? (
                    <span className="inline-flex p-1 rounded-full bg-emerald-500/10 text-emerald-400">
                      <Check className="w-3.5 h-3.5" />
                    </span>
                  ) : (
                    <span className="inline-flex p-1 rounded-full bg-rose-500/10 text-rose-400">
                      <X className="w-3.5 h-3.5" />
                    </span>
                  )}
                </td>
                <td className="py-3 px-4 text-center">
                  {cap.can_metadata ? (
                    <span className="inline-flex p-1 rounded-full bg-emerald-500/10 text-emerald-400">
                      <Check className="w-3.5 h-3.5" />
                    </span>
                  ) : (
                    <span className="inline-flex p-1 rounded-full bg-rose-500/10 text-rose-400">
                      <X className="w-3.5 h-3.5" />
                    </span>
                  )}
                </td>
                <td className="py-3 px-4 text-center">
                  {cap.can_playback ? (
                    <span className="inline-flex p-1 rounded-full bg-emerald-500/10 text-emerald-400">
                      <Check className="w-3.5 h-3.5" />
                    </span>
                  ) : (
                    <span className="inline-flex px-2 py-0.5 rounded text-[10px] font-mono bg-amber-500/10 text-amber-400 border border-amber-500/30">
                      需轉碼/外掛
                    </span>
                  )}
                </td>
                <td className="py-3 px-4 text-center">
                  {cap.can_waveform ? (
                    <span className="inline-flex p-1 rounded-full bg-emerald-500/10 text-emerald-400">
                      <Check className="w-3.5 h-3.5" />
                    </span>
                  ) : (
                    <span className="inline-flex p-1 rounded-full bg-slate-800 text-slate-500">
                      <X className="w-3.5 h-3.5" />
                    </span>
                  )}
                </td>
                <td className="py-3 px-4 text-center">
                  {cap.can_special_output ? (
                    <span className="inline-flex px-1.5 py-0.5 rounded font-mono text-[10px] bg-indigo-500/15 text-indigo-300 font-semibold border border-indigo-500/30">
                      WASAPI/DoP
                    </span>
                  ) : (
                    <span className="text-slate-600">—</span>
                  )}
                </td>
                <td className="py-3 px-4 text-slate-400 text-[11px] leading-relaxed max-w-xs">
                  {cap.notes}
                </td>
              </tr>
            ))}
          </tbody>
        </table>
      </div>
    </div>
  );
};
