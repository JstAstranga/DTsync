import React, { useEffect, useState } from 'react';
import { IconStop } from './Icons';
import { formatDurationMmSs } from '../utils/devices';

interface RecordingPillProps {
  id?: string;
  active?: boolean;
  isRecording: boolean;
  startedEpochMs: number | null;
  audioEnabled?: boolean;
  onStop: () => void;
  title: string;
}

function formatElapsed(startMs: number | null): string {
  if (!startMs) return '00:00';
  return formatDurationMmSs((Date.now() - startMs) / 1000);
}

export const RecordingPill: React.FC<RecordingPillProps> = ({
  id = 'btn-header-rec-stop',
  active = true,
  isRecording,
  startedEpochMs,
  audioEnabled = false,
  onStop,
  title,
}) => {
  const [, setTick] = useState(0);

  useEffect(() => {
    if (!isRecording || !active) return;
    const idTimer = window.setInterval(() => setTick((n) => n + 1), 1000);
    return () => window.clearInterval(idTimer);
  }, [isRecording, active]);

  if (!isRecording || !active) return null;

  return (
    <button
      id={id}
      type="button"
      onClick={onStop}
      className="h-8 px-3 rounded-md text-[12px] font-medium bg-[var(--status-err-bg,rgba(239,68,68,0.14))] border border-[var(--status-err)] text-[var(--status-err)] flex items-center gap-2 cursor-pointer tabular-nums whitespace-nowrap shrink-0"
      title={title}
    >
      <span className="w-2 h-2 rounded-full bg-[var(--status-err)]" />
      <span>REC {formatElapsed(startedEpochMs)}</span>
      {audioEnabled && (
        <span className="px-1 rounded text-[10px] font-semibold bg-[var(--status-ok-bg)] border border-[var(--status-ok-border)] text-[var(--status-ok)]">
          AAC
        </span>
      )}
      <IconStop size={12} />
    </button>
  );
};
