import React, { useEffect, useState } from 'react';
import { useI18n } from '../I18nProvider';
import { DOFUS_CLASSES, getClassSwatchStyle, type DofusClassMeta } from '../../types/dtsync';

export interface AccountClassPickerProps {
  uid: number;
  deviceSerial: string;
  classMeta: DofusClassMeta | undefined;
  setAccountClass: (userId: number, classId: string, serial?: string) => void;
}

export const AccountClassPicker: React.FC<AccountClassPickerProps> = ({
  uid,
  deviceSerial,
  classMeta,
  setAccountClass,
}) => {
  const { t } = useI18n();
  const [isOpen, setIsOpen] = useState(false);
  const containerRef = React.useRef<HTMLDivElement | null>(null);

  useEffect(() => {
    if (!isOpen) return;
    const onDocClick = (e: MouseEvent) => {
      const target = e.target as Node | null;
      if (containerRef.current && target && containerRef.current.contains(target)) return;
      setIsOpen(false);
    };
    const onDocKey = (e: KeyboardEvent) => {
      if (e.key === 'Escape') setIsOpen(false);
    };
    document.addEventListener('mousedown', onDocClick);
    window.addEventListener('keydown', onDocKey);
    return () => {
      document.removeEventListener('mousedown', onDocClick);
      window.removeEventListener('keydown', onDocKey);
    };
  }, [isOpen]);

  return (
    <div ref={containerRef} className="relative shrink-0" data-class-picker>
      <button
        type="button"
        onClick={() => setIsOpen((prev) => !prev)}
        className="px-2 h-6 min-w-[24px] rounded border border-[var(--border-subtle)] bg-[var(--bg-card)] hover:bg-[var(--bg-card-hover)] flex items-center gap-1 cursor-pointer transition-colors"
        title={
          classMeta
            ? t('class_picker_current_title', 'Classe : {name} (cliquer pour choisir)').replace(
                '{name}',
                classMeta.name,
              )
            : t('class_picker_choose_title', 'Choisir la classe DOFUS Touch')
        }
        aria-label={
          classMeta
            ? t('class_picker_selected_aria', 'Classe {name}, ouvrir le sélecteur').replace(
                '{name}',
                classMeta.name,
              )
            : t('class_picker_aria', 'Choisir une classe')
        }
        aria-expanded={isOpen}
      >
        <span
          className="w-2.5 h-2.5 rounded-full shrink-0"
          style={getClassSwatchStyle(classMeta)}
        />
        {classMeta && (
          <span className="text-[10px] font-semibold text-[var(--text-secondary)]">
            {classMeta.name}
          </span>
        )}
      </button>

      {isOpen && (
        <div
          role="listbox"
          aria-label={t('class_picker_listbox_aria', 'Sélectionner une classe')}
          className="absolute left-0 top-6 z-[200] w-[224px] rounded-lg bg-[var(--bg-panel)] border border-[var(--border-strong)] shadow-xl p-1.5 grid grid-cols-3 gap-1"
        >
          {DOFUS_CLASSES.map((cls) => {
            const selected = classMeta?.id === cls.id;
            return (
              <button
                key={cls.id}
                type="button"
                role="option"
                aria-selected={selected}
                onClick={() => {
                  setAccountClass(uid, cls.id, deviceSerial);
                  setIsOpen(false);
                }}
                className={`px-1.5 py-1 rounded text-[11px] font-medium flex items-center gap-1 truncate cursor-pointer border ${
                  selected
                    ? 'bg-[var(--accent-muted)] border-[var(--accent-border)] text-[var(--accent)]'
                    : 'bg-[var(--bg-card)] hover:bg-[var(--bg-card-hover)] border-[var(--border-subtle)] text-[var(--text-primary)]'
                }`}
              >
                <span
                  className="w-2 h-2 rounded-full shrink-0"
                  style={getClassSwatchStyle(cls)}
                />
                <span className="truncate">{cls.name}</span>
              </button>
            );
          })}
          {classMeta && (
            <button
              type="button"
              onClick={() => {
                setAccountClass(uid, '', deviceSerial);
                setIsOpen(false);
              }}
              className="col-span-3 mt-0.5 py-1 rounded text-[11px] font-medium bg-[var(--bg-inset)] hover:bg-[var(--bg-card-hover)] border border-[var(--border-subtle)] text-[var(--text-muted)] hover:text-[var(--status-err)] cursor-pointer"
            >
              {t('clear_class_btn', 'Effacer la classe')}
            </button>
          )}
        </div>
      )}
    </div>
  );
};
