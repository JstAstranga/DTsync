import React from 'react';
import { useI18n } from '../I18nProvider';
import { useDtsync } from '../../hooks/useDtsyncIpc';
import { HelpTip, PillSwitchRow } from './SharedControls';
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
  } = useDtsync();

  const activeCodecText =
    videoCodec === 'av1' ? 'AV1' : videoCodec === 'h265' ? 'H.265' : 'H.264';

  return (
    <div id="right-tab-quality" role="tabpanel" aria-labelledby="tab-btn-quality" className="flex flex-col gap-3">
      <div>
        <div className="text-[11px] font-semibold text-[var(--text-muted)] mb-1.5">
          {t('codec_header', 'Codec Vidéo')}
        </div>
        <div className="grid grid-cols-3 gap-1.5">
          <div className="relative">
            <button
              id="codec-h264"
              type="button"
              onClick={() => {
                onClearPreset();
                selectCodec('h264');
              }}
              className={`w-full h-full p-2 pr-7 rounded-lg border text-left cursor-pointer transition-colors ${
                videoCodec === 'h264'
                  ? 'bg-[var(--accent-muted)] border-[var(--accent-border)]'
                  : 'bg-[var(--bg-card)] hover:bg-[var(--bg-card-hover)] border-[var(--border-subtle)]'
              }`}
            >
              <div className="text-[12px] font-semibold text-[var(--text-primary)] truncate">
                H.264 (AVC)
              </div>
              <div className="text-[10.5px] font-medium text-[var(--accent)] mt-0.5 leading-tight">
                {t('codec_hint_usb', 'Idéal en USB')}
              </div>
              <div className="text-[10.5px] text-[var(--text-secondary)] leading-tight">
                {t('sub_codec_h264', 'Latence Zéro (Recommandé)')}
              </div>
            </button>
            <div className="absolute top-2 right-2">
              <HelpTip
                id="codec-h264"
                text={t(
                  'tip_codec_h264',
                  'Standard universel à latence minimale. Le meilleur choix en câble USB ou sur tablette plus ancienne.',
                )}
                openId={openHelpId}
                onToggle={onToggleHelp}
              />
            </div>
          </div>

          <div className="relative">
            <button
              id="codec-h265"
              type="button"
              onClick={() => {
                onClearPreset();
                selectCodec('h265');
              }}
              className={`w-full h-full p-2 pr-7 rounded-lg border text-left cursor-pointer transition-colors ${
                videoCodec === 'h265'
                  ? 'bg-[var(--accent-muted)] border-[var(--accent-border)]'
                  : 'bg-[var(--bg-card)] hover:bg-[var(--bg-card-hover)] border-[var(--border-subtle)]'
              }`}
            >
              <div className="text-[12px] font-semibold text-[var(--text-primary)] truncate">
                H.265 (HEVC)
              </div>
              <div className="text-[10.5px] font-medium text-[var(--accent)] mt-0.5 leading-tight">
                {t('codec_hint_wifi', 'Optimal Wi-Fi')}
              </div>
              <div className="text-[10.5px] text-[var(--text-secondary)] leading-tight">
                {t('sub_codec_h265', 'Haute Compression')}
              </div>
            </button>
            <div className="absolute top-2 right-2">
              <HelpTip
                id="codec-h265"
                text={t(
                  'tip_codec_h265',
                  'Compresse environ 30 % de plus que H.264 : optimal en Wi-Fi sur tablette moderne pour éviter les ralentissements.',
                )}
                openId={openHelpId}
                onToggle={onToggleHelp}
              />
            </div>
          </div>

          <div className="relative">
            <button
              id="codec-av1"
              type="button"
              onClick={() => {
                onClearPreset();
                selectCodec('av1');
              }}
              className={`w-full h-full p-2 pr-7 rounded-lg border text-left cursor-pointer transition-colors ${
                videoCodec === 'av1'
                  ? 'bg-[var(--accent-muted)] border-[var(--accent-border)]'
                  : 'bg-[var(--bg-card)] hover:bg-[var(--bg-card-hover)] border-[var(--border-subtle)]'
              }`}
            >
              <div className="text-[12px] font-semibold text-[var(--text-primary)] truncate">
                AV1
              </div>
              <div className="text-[10.5px] font-medium text-[var(--accent)] mt-0.5 leading-tight">
                {t('codec_hint_av1', 'Wi-Fi moderne')}
              </div>
              <div className="text-[10.5px] text-[var(--text-secondary)] leading-tight">
                {t('sub_codec_av1', 'Wi-Fi récent')}
              </div>
            </button>
            <div className="absolute top-2 right-2">
              <HelpTip
                id="codec-av1"
                text={t(
                  'tip_codec_av1',
                  'Le plus léger en débit Wi-Fi, mais exige une tablette et un PC récents compatibles AV1. Sinon utilisez H.265 ou H.264.',
                )}
                openId={openHelpId}
                onToggle={onToggleHelp}
              />
            </div>
          </div>
        </div>
        {(openHelpId === 'codec-h264' ||
          openHelpId === 'codec-h265' ||
          openHelpId === 'codec-av1') && (
          <div
            id="codec-help-banner"
            className="mt-1.5 px-2.5 py-1.5 rounded-md bg-[var(--bg-inset)] border border-[var(--accent-border)] text-[11px] text-[var(--text-secondary)] leading-snug"
          >
            {openHelpId === 'codec-h264'
              ? t(
                  'tip_codec_h264',
                  'Standard universel à latence minimale. Le meilleur choix en câble USB ou sur tablette plus ancienne.',
                )
              : openHelpId === 'codec-h265'
                ? t(
                    'tip_codec_h265',
                    'Compresse environ 30 % de plus que H.264 : optimal en Wi-Fi sur tablette moderne pour éviter les ralentissements.',
                  )
                : t(
                    'tip_codec_av1',
                    'Le plus léger en débit Wi-Fi, mais exige une tablette et un PC récents compatibles AV1. Sinon utilisez H.265 ou H.264.',
                  )}
          </div>
        )}
      </div>

      <div>
        <div className="text-[11px] font-semibold uppercase tracking-wider text-[var(--text-muted)] mb-1.5">
          {t('fluidity_header', 'Profils de Fluidité')}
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
          label={t('render_d3d11_label', 'Rendu Direct3D')}
          sublabel={t(
            'render_d3d11_sub',
            'Accélération vidéo matérielle sous Windows',
          )}
          checked={renderDriverD3d11}
          onToggle={toggleRenderDriverD3d11}
          helpId="render-d3d11"
          helpText={t(
            'tip_render_d3d11',
            'Active Direct3D 11 + décodage matériel D3D11VA zéro-copie sous Windows pour une fluidité optimale. Laissez activé sauf écran noir sur ancien PC.',
          )}
          openHelpId={openHelpId}
          onToggleHelp={onToggleHelp}
        />
      </div>
    </div>
  );
};
