import React from 'react';
import { useI18n } from '../I18nProvider';
import { useDtsync } from '../../hooks/useDtsyncIpc';
import { HelpTip, NextLaunchBadge, PillSwitchRow } from './SharedControls';
import type { DisplayModeId, QualityPresetId } from '../../types/dtsync';

function bitrateMbpsFor(preset: QualityPresetId, displayMode: DisplayModeId): string {
  const is2k = displayMode === 'tablet2k';
  switch (preset) {
    case 'ultra':
      return is2k ? '16' : '8';
    case 'perf':
      return is2k ? '12' : '6';
    case 'balanced':
      return is2k ? '8' : '4';
    case 'eco':
      return is2k ? '6' : '3';
  }
}

interface QualityTabProps {
  openHelpId: string | null;
  onToggleHelp: (id: string) => void;
  onClearPreset: () => void;
}

interface CodecCardDef {
  id: 'h264' | 'h265' | 'av1';
  title: string;
  hintKey: string;
  hintFallback: string;
  subKey: string;
  subFallback: string;
  tipKey: string;
  tipFallback: string;
}

const CODEC_CARDS: readonly CodecCardDef[] = [
  {
    id: 'h264',
    title: 'H.264 (AVC)',
    hintKey: 'codec_hint_usb',
    hintFallback: 'Idéal en USB',
    subKey: 'sub_codec_h264',
    subFallback: 'Latence Zéro (Recommandé)',
    tipKey: 'tip_codec_h264',
    tipFallback:
      'Standard universel à latence minimale. Le meilleur choix en câble USB ou sur tablette plus ancienne.',
  },
  {
    id: 'h265',
    title: 'H.265 (HEVC)',
    hintKey: 'codec_hint_wifi',
    hintFallback: 'Optimal Wi-Fi',
    subKey: 'sub_codec_h265',
    subFallback: 'Haute Compression',
    tipKey: 'tip_codec_h265',
    tipFallback:
      'Compresse environ 30 % de plus que H.264 : optimal en Wi-Fi sur tablette moderne pour éviter les ralentissements.',
  },
  {
    id: 'av1',
    title: 'AV1',
    hintKey: 'codec_hint_av1',
    hintFallback: 'Wi-Fi moderne',
    subKey: 'sub_codec_av1',
    subFallback: 'Wi-Fi récent',
    tipKey: 'tip_codec_av1',
    tipFallback:
      'Le plus léger en débit Wi-Fi, mais exige une tablette et un PC récents compatibles AV1. Sinon utilisez H.265 ou H.264.',
  },
];

export const QualityTab: React.FC<QualityTabProps> = ({
  openHelpId,
  onToggleHelp,
  onClearPreset,
}) => {
  const { t } = useI18n();
  const {
    videoCodec,
    selectCodec,
    qualityPreset,
    selectPreset,
    displayMode,
    autoUsbWifiCodec,
    toggleAutoUsbWifiCodec,
    lowLatencyIdr,
    toggleLowLatencyIdr,
    renderDriverD3d11,
    toggleRenderDriverD3d11,
    lowLatencyEncoder,
    toggleLowLatencyEncoder,
  } = useDtsync();

  const activeCodecText =
    videoCodec === 'av1' ? 'AV1' : videoCodec === 'h265' ? 'H.265' : 'H.264';
  const activeCodecMeta = CODEC_CARDS.find((c) => `codec-${c.id}` === openHelpId);

  return (
    <div id="right-tab-quality" role="tabpanel" aria-labelledby="tab-btn-quality" className="flex flex-col gap-3">
      <div>
        <div className="flex items-center justify-between gap-2 mb-1.5">
          <span className="text-[11px] font-semibold text-[var(--text-muted)]">
            {t('codec_header', 'Codec Vidéo')}
          </span>
          <NextLaunchBadge />
        </div>
        <div className="flex flex-col gap-1.5">
          {CODEC_CARDS.map((card) => {
            const active = videoCodec === card.id;
            return (
              <div key={card.id} className="relative">
                <button
                  id={`codec-${card.id}`}
                  type="button"
                  onClick={() => {
                    onClearPreset();
                    selectCodec(card.id);
                  }}
                  className={`w-full py-2 px-2.5 pr-9 rounded-lg border text-left cursor-pointer transition-colors ${
                    active
                      ? 'bg-[var(--accent-muted)] border-[var(--accent-border)]'
                      : 'bg-[var(--bg-card)] hover:bg-[var(--bg-card-hover)] border-[var(--border-subtle)]'
                  }`}
                >
                  <div className="flex items-center gap-2 flex-wrap">
                    <span className="text-[12.5px] font-semibold text-[var(--text-primary)]">
                      {card.title}
                    </span>
                    <span className="px-1.5 py-0.5 rounded text-[10px] font-medium bg-[var(--accent-muted)] text-[var(--accent)] border border-[var(--accent-border)]">
                      {t(card.hintKey, card.hintFallback)}
                    </span>
                  </div>
                  <div className="text-[11px] text-[var(--text-secondary)] mt-0.5 leading-snug">
                    {t(card.subKey, card.subFallback)}
                  </div>
                </button>
                <div className="absolute top-2 right-2">
                  <HelpTip
                    id={`codec-${card.id}`}
                    text={t(card.tipKey, card.tipFallback)}
                    openId={openHelpId}
                    onToggle={onToggleHelp}
                  />
                </div>
              </div>
            );
          })}
        </div>
        {activeCodecMeta && (
          <div
            id="codec-help-banner"
            className="mt-1.5 px-2.5 py-1.5 rounded-md bg-[var(--bg-inset)] border border-[var(--accent-border)] text-[11px] text-[var(--text-secondary)] leading-snug"
          >
            {t(activeCodecMeta.tipKey, activeCodecMeta.tipFallback)}
          </div>
        )}
      </div>

      <div>
        <div className="flex items-center justify-between gap-2 mb-1.5">
          <span className="text-[11px] font-semibold text-[var(--text-muted)]">
            {t('fluidity_header', 'Profils de Fluidité')}
          </span>
          <NextLaunchBadge />
        </div>
        <div className="flex flex-col gap-1.5">
          {(
            [
              {
                id: 'eco' as QualityPresetId,
                title: t('title_preset_eco', 'Mode Éco'),
                desc: `30 FPS · ${bitrateMbpsFor('eco', displayMode)} Mbps · ${activeCodecText}`,
              },
              {
                id: 'balanced' as QualityPresetId,
                title: t('title_preset_balanced', 'Équilibré'),
                desc: `45 FPS · ${bitrateMbpsFor('balanced', displayMode)} Mbps · ${activeCodecText}`,
              },
              {
                id: 'perf' as QualityPresetId,
                title: t('title_preset_perf', 'Performance'),
                desc: `60 FPS · ${bitrateMbpsFor('perf', displayMode)} Mbps · ${activeCodecText} · ${t('zero_latency', 'Zéro Latence (0ms)')}`,
              },
              {
                id: 'ultra' as QualityPresetId,
                title: t('title_preset_ultra', '120 FPS'),
                desc: `120 FPS · ${bitrateMbpsFor('ultra', displayMode)} Mbps · ${activeCodecText} · ${t('screens_120hz', 'Écrans 120Hz / 144Hz')}`,
              },
            ] as const
          ).map((item) => {
            const active = qualityPreset === item.id;
            return (
              <button
                key={item.id}
                type="button"
                onClick={() => {
                  onClearPreset();
                  selectPreset(item.id);
                }}
                className={`p-2.5 rounded-lg border text-left cursor-pointer transition-colors flex items-center justify-between gap-2 ${
                  active
                    ? 'bg-[var(--accent-muted)] border-[var(--accent-border)]'
                    : 'bg-[var(--bg-card)] hover:bg-[var(--bg-card-hover)] border-[var(--border-subtle)]'
                }`}
              >
                <div className="min-w-0">
                  <div className="text-[13px] font-semibold text-[var(--text-primary)]">
                    {item.title}
                  </div>
                  <div className="text-[11px] text-[var(--text-secondary)] mt-0.5">
                    {item.desc}
                  </div>
                </div>
                {active && (
                  <span className="w-2 h-2 rounded-full bg-[var(--accent)] shrink-0" />
                )}
              </button>
            );
          })}
        </div>
      </div>

      <div className="flex flex-col gap-2">
        <PillSwitchRow
          id="btn-toggle-auto-codec"
          label={t('auto_codec_label', 'Profil auto USB / Wi-Fi')}
          sublabel={t(
            'auto_codec_sub',
            'H.264 en USB, H.265 + Anti-coupure en Wi-Fi',
          )}
          checked={autoUsbWifiCodec}
          onToggle={toggleAutoUsbWifiCodec}
          nextLaunch
          helpId="auto-codec"
          helpText={t(
            'tip_auto_codec',
            'Bascule automatiquement vers H.264 dès que la tablette est en USB (latence minimale) et vers H.265 + IDR 1s dès qu’elle passe en Wi-Fi.',
          )}
          openHelpId={openHelpId}
          onToggleHelp={onToggleHelp}
        />

        <PillSwitchRow
          id="btn-toggle-low-latency-idr"
          label={t('low_latency_idr_label', 'Anti-coupure Wi-Fi (IDR 1s)')}
          sublabel={t(
            'low_latency_idr_sub',
            'Rattrapage instantané en cas de perte de paquets',
          )}
          checked={lowLatencyIdr}
          onToggle={toggleLowLatencyIdr}
          nextLaunch
          helpId="low-latency-idr"
          helpText={t(
            'tip_low_latency_idr',
            'En Wi-Fi uniquement, envoie une image complète chaque seconde pour éviter les images figées après micro-coupure (ignoré sur câble USB pour une fluidité maximale).',
          )}
          openHelpId={openHelpId}
          onToggleHelp={onToggleHelp}
        />

        <PillSwitchRow
          id="btn-toggle-render-d3d11"
          label={t('render_d3d11_label', 'Décodage GPU Direct3D 11')}
          sublabel={t(
            'render_d3d11_sub',
            'Décodage matériel D3D11VA zéro-copie sur la carte graphique PC',
          )}
          checked={renderDriverD3d11}
          onToggle={toggleRenderDriverD3d11}
          nextLaunch
          helpId="render-d3d11"
          helpText={t(
            'tip_render_d3d11',
            'Active Direct3D 11 + décodage matériel D3D11VA zéro-copie sous Windows pour une fluidité optimale. Laissez activé sauf écran noir sur ancien PC.',
          )}
          openHelpId={openHelpId}
          onToggleHelp={onToggleHelp}
        />

        <PillSwitchRow
          id="btn-toggle-low-latency-encoder"
          label={t('low_latency_enc_label', 'Encodeur faible latence (MediaTek)')}
          sublabel={t(
            'low_latency_enc_sub',
            'Active low-latency=1 sur puces Android 14+ compatibles (optionnel)',
          )}
          checked={lowLatencyEncoder}
          onToggle={toggleLowLatencyEncoder}
          nextLaunch
        />
      </div>
    </div>
  );
};
