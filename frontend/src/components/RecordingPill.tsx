import React, { useEffect, useState } from 'react';
import { IconStop } from './Icons';

interface RecordingPillProps {
  isRecording: boolean;
  startedEpochMs: number | null;
  onStop: () => void;
  title: string;
}

function formatElapsed(startMs: number | null): string {
  if (!startMs) return '00:00';
  const secs = Math.max(0, Math.floor((Date.now() - startMs) / 1000));
  const mm = String(Math.floor(secs / 60)).padStart(2, '0');
  const ss = String(secs % 60).padStart(2, '0');
  return `${mm}:${ss}`;
}

export const RecordingPill: React.FC<RecordingPillProps> = ({
  isRecording,
  startedEpochMs,
  onStop,
  title,
}) => {
  const [, setTick] = useState(0);

  useEffect(() => {
    if (!isRecording) return;
    const id = window.setInterval(() => setTick((n) => n + 1), 1000);
    return () => window.clearInterval(id);
  }, [isRecording]);

  if (!isRecording) return null;

  return (
    <button
      id="btn-header-rec-stop"
      type="button"
      onClick={onStop}
      className="h-8 px-2.5 rounded-md text-[12px] font-semibold bg-red-500/15 border border-red-500/50 text-red-300 flex items-center gap-1.5 cursor-pointer tabular-nums whitespace-nowrap shrink-0"
      title={title}
    >
      <span className="w-2 h-2 rounded-full bg-red-400" />
      <span>REC {formatElapsed(startedEpochMs)}</span>
      <IconStop size={11} />
    </button>
  );
};
