import type { LogRule } from '../logTranslator';

export function translateStateWord(raw: string, lang: 'en' | 'es'): string {
  const low = raw.trim().toLowerCase();
  if (low === 'activé' || low === 'activée') return lang === 'en' ? 'Enabled' : 'Activado';
  if (low === 'désactivé' || low === 'désactivée') return lang === 'en' ? 'Disabled' : 'Desactivado';
  if (low === 'coupé' || low === 'muet') return lang === 'en' ? 'muted' : 'silenciado';
  if (low === 'rétabli' || low === 'activé (son)') return lang === 'en' ? 'unmuted' : 'reactivado';
  if (low === 'normal') return 'Normal';
  return raw;
}

export const LAUNCH_RULES: readonly LogRule[] = [
  // Codec auto-fallback & launch / display
  {
    pattern: /^Cette tablette \((.+)\) ne supporte pas le codec (.+) : utilisation automatique de H\.264\.$/,
    en: 'This tablet ($1) does not support $2 codec: switching automatically to H.264.',
    es: 'Esta tableta ($1) no admite el códec $2: usando H.264 automáticamente.',
  },
  {
    pattern: /^Cette tablette \((.+)\) ne supporte pas le codec (.+)\. Bascule automatique vers H\.264\.\.\.$/,
    en: 'This tablet ($1) does not support $2 codec. Switching automatically to H.264...',
    es: 'Esta tableta ($1) no admite el códec $2. Cambiando automáticamente a H.264...',
  },
  {
    pattern: /^Affichage virtuel id=(\d+) créé pour Compte (\d+) \((.+)\)\. Lancement du jeu \((.+)\)\.\.\.$/,
    en: 'Virtual display id=$1 created for Account $2 ($3). Launching game ($4)...',
    es: 'Pantalla virtual id=$1 creada para Cuenta $2 ($3). Iniciando juego ($4)...',
  },
  {
    pattern: /^Dofus Touch lancé avec succès pour Compte (\d+) \((.+)\) sur affichage (\d+) !$/,
    en: 'DOFUS Touch launched successfully for Account $1 ($2) on display $3!',
    es: 'DOFUS Touch iniciado con éxito para Cuenta $1 ($2) en pantalla $3.',
  },
  {
    pattern: /^Échec lancement Dofus Touch pour Compte (\d+) \((.+)\): (.+)$/,
    en: 'Failed to launch DOFUS Touch for Account $1 ($2): $3',
    es: 'Error al iniciar DOFUS Touch para Cuenta $1 ($2): $3',
  },
  {
    pattern: /^Processus scrcpy démarré \(PID: (\d+)\) pour Compte (\d+) \((.+)\) sur (.+)\. Initialisation du flux\.\.\.$/,
    en: 'scrcpy process started (PID: $1) for Account $2 ($3) on $4. Initializing stream...',
    es: 'Proceso scrcpy iniciado (PID: $1) para Cuenta $2 ($3) en $4. Inicializando flujo...',
  },
  {
    pattern: /^Décodage matériel : (.+)$/,
    en: 'Hardware decoding: $1',
    es: 'Decodificación por hardware: $1',
  },
  {
    pattern: /^Rendu graphique : (.+)$/,
    en: 'Graphics renderer: $1',
    es: 'Renderizado gráfico: $1',
  },
  {
    pattern: /^Session terminée pour User (\d+) (.+)\.$/,
    en: 'Session ended for User $1 $2.',
    es: 'Sesión finalizada para User $1 $2.',
  },

  // Account & fleet actions
  {
    pattern: /^Lancement (.+) \((.+)\) sur (.+)\.\.\.$/,
    en: 'Launching $1 ($2) on $3...',
    es: 'Iniciando $1 ($2) en $3...',
  },
  {
    pattern: /^Lancement des comptes prêts \((.+)\) sur (.+)\.\.\.$/,
    en: 'Launching ready accounts ($1) on $2...',
    es: 'Iniciando cuentas listas ($1) en $2...',
  },
  {
    pattern: /^Ouverture (.+) \(F(\d+)\) sur (.+)\.\.\.$/,
    en: 'Opening $1 (F$2) on $3...',
    es: 'Abriendo $1 (F$2) en $3...',
  },
  {
    pattern: /^Lancement déjà en cours pour Compte (\d+) \((.+)\)\.\.\.$/,
    en: 'Launch already in progress for Account $1 ($2)...',
    es: 'Inicio ya en curso para Cuenta $1 ($2)...',
  },
  {
    pattern: /^Compte (\d+) \((.+)\) est déjà actif\. Activation du focus \(F(\d+)\)\.\.\.$/,
    en: 'Account $1 ($2) is already active. Focusing window (F$3)...',
    es: 'Cuenta $1 ($2) ya está activa. Enfocando ventana (F$3)...',
  },
  {
    pattern: /^Dofus Touch relancé pour Compte (\d+) \((.+)\)(.*) !$/,
    en: 'DOFUS Touch relaunched for Account $1 ($2)$3!',
    es: 'DOFUS Touch relanzado para Cuenta $1 ($2)$3.',
  },
  {
    pattern: /^Relance Dofus Touch pour Compte (\d+) \((.+)\): (.+)$/,
    en: 'Relaunch DOFUS Touch for Account $1 ($2): $3',
    es: 'Relanzar DOFUS Touch para Cuenta $1 ($2): $3',
  },
  {
    pattern: /^Échec lancement (.+) : (.+)$/,
    en: 'Failed to launch $1: $2',
    es: 'Error al iniciar $1: $2',
  },
  {
    pattern: /^Relance de (.+)\.\.\.$/,
    en: 'Relaunching $1...',
    es: 'Relanzando $1...',
  },
  {
    pattern: /^(.+) relancé en jeu\.$/,
    en: '$1 relaunched in game.',
    es: '$1 relanzado en el juego.',
  },
  {
    pattern: /^(.+) relancé en jeu \((.+)\)\.$/,
    en: '$1 relaunched in game ($2).',
    es: '$1 relanzado en el juego ($2).',
  },
  {
    pattern: /^Échec relance (.+) : (.+)$/,
    en: 'Failed to relaunch $1: $2',
    es: 'Error al relanzar $1: $2',
  },
  {
    pattern: /^Aucun appareil connecté pour relancer (.+)\.$/,
    en: 'No connected device to relaunch $1.',
    es: 'Ningún dispositivo conectado para relanzar $1.',
  },
  {
    pattern: /^Aucun compte actif à relancer\.$/,
    en: 'No active account to relaunch.',
    es: 'Ninguna cuenta activa para relanzar.',
  },
  {
    pattern: /^(.+) fermé\.$/,
    en: '$1 closed.',
    es: '$1 cerrado.',
  },
  {
    pattern: /^Toutes les sessions ont été arrêtées proprement\.$/,
    en: 'All sessions were stopped cleanly.',
    es: 'Todas las sesiones se detuvieron correctamente.',
  },
  {
    pattern: /^Tous les comptes et sessions ont été fermés\.$/,
    en: 'All accounts and sessions have been closed.',
    es: 'Todas las cuentas y sesiones se han cerrado.',
  },
  {
    pattern: /^Flotte complète relancée\.$/,
    en: 'Full fleet relaunched.',
    es: 'Flota completa relanzada.',
  },

  // Teams
  {
    pattern: /^Aucun appareil connecté pour lancer l'équipe\.$/,
    en: 'No connected device to launch the team.',
    es: 'Ningún dispositivo conectado para iniciar el equipo.',
  },
  {
    pattern: /^Équipe introuvable : (.+)$/,
    en: 'Team not found: $1',
    es: 'Equipo no encontrado: $1',
  },
  {
    pattern: /^L'équipe '(.+)' ne contient aucun compte\.$/,
    en: "Team '$1' contains no accounts.",
    es: "El equipo '$1' no contiene cuentas.",
  },
  {
    pattern: /^Lancement de '(.+)' \((\d+) comptes, (.+)\)\.\.\.$/,
    en: "Launching '$1' ($2 accounts, $3)...",
    es: "Iniciando '$1' ($2 cuentas, $3)...",
  },
  {
    pattern: /^Appareil (.+) indisponible pour (.+)\.$/,
    en: 'Device $1 unavailable for $2.',
    es: 'Dispositivo $1 no disponible para $2.',
  },
  {
    pattern: /^Équipe '(.+)' lancée\.$/,
    en: "Team '$1' launched.",
    es: "Equipo '$1' iniciado.",
  },
  {
    pattern: /^Équipe '(.+)' arrêtée\.$/,
    en: "Team '$1' stopped.",
    es: "Equipo '$1' detenido.",
  },
  {
    pattern: /^Équipe '(.+)' relancée\.$/,
    en: "Team '$1' relaunched.",
    es: "Equipo '$1' relanzado.",
  },
  {
    pattern: /^Équipe enregistrée\.$/,
    en: 'Team saved.',
    es: 'Equipo guardado.',
  },
  {
    pattern: /^Équipe supprimée\.$/,
    en: 'Team deleted.',
    es: 'Equipo eliminado.',
  },
  // Workspace, video codec, presets, shortcuts, layout
  {
    pattern: /^Codec vidéo réglé sur (.+)\.$/,
    en: 'Video codec set to $1.',
    es: 'Códec de vídeo establecido en $1.',
  },
  {
    pattern: /^Profil de fluidité appliqué : (.+)$/,
    en: 'Fluidity profile applied: $1',
    es: 'Perfil de fluidez aplicado: $1',
  },
  {
    pattern: /^Format d'affichage réglé : (.+)\.$/,
    en: 'Display aspect ratio set: $1.',
    es: 'Formato de pantalla ajustado: $1.',
  },
  {
    pattern: /^Cadrage configuré : (.+)\.$/,
    en: 'Framing configured: $1.',
    es: 'Encuadre configurado: $1.',
  },
  {
    pattern: /^Touche de défilement : \[(.+)\] \(Shift\+\[(.+)\] pour reculer\)\.$/,
    en: 'Cycle hotkey: [$1] (Shift+[$2] to cycle back).',
    es: 'Tecla de cambio: [$1] (Shift+[$2] para retroceder).',
  },
  {
    pattern: /^Raccourci Compte (\d+) : \[(.+)\]\.$/,
    en: 'Account $1 shortcut: [$2].',
    es: 'Atajo Cuenta $1: [$2].',
  },
  {
    pattern: /^Éco arrière-plan : (.+)\.$/,
    format: (m, lang) => {
      const state = translateStateWord(m[1], lang);
      return lang === 'en' ? `Background Eco: ${state}.` : `Eco en segundo plano: ${state}.`;
    },
  },
  {
    pattern: /^Mémorisation des positions : (.+)\.$/,
    format: (m, lang) => {
      const state = translateStateWord(m[1], lang);
      return lang === 'en' ? `Remember window layout: ${state}.` : `Recordar posiciones: ${state}.`;
    },
  },
  {
    pattern: /^Clavier PC direct \(UHID\) : (.+)\.$/,
    format: (m, lang) => {
      const state = translateStateWord(m[1], lang);
      return lang === 'en' ? `Direct PC keyboard (UHID): ${state}.` : `Teclado PC directo (UHID): ${state}.`;
    },
  },
  {
    pattern: /^Ordre des fenêtres mis à jour : (.+)$/,
    en: 'Window order updated: $1',
    es: 'Orden de ventanas actualizado: $1',
  },
  {
    pattern: /^Nom personnalisé enregistré : (.+)$/,
    en: 'Custom name saved: $1',
    es: 'Nombre personalizado guardado: $1',
  },
  {
    pattern: /^Mode Mini-Fenêtre \(PiP\) activé\.$/,
    en: 'Mini-Window (PiP) mode enabled.',
    es: 'Modo Mini-Ventana (PiP) activado.',
  },
  {
    pattern: /^Mode Mini-Fenêtre \(PiP\) désactivé\.$/,
    en: 'Mini-Window (PiP) mode disabled.',
    es: 'Modo Mini-Ventana (PiP) desactivado.',
  },
  {
    pattern: /^Mode PiP indisponible : (.+)$/,
    en: 'PiP mode unavailable: $1',
    es: 'Modo PiP no disponible: $1',
  },
  {
    pattern: /^Aucune fenêtre de jeu active à agencer\.$/,
    en: 'No active game window to tile.',
    es: 'Ninguna ventana de juego activa para organizar.',
  },
  {
    pattern: /^(\d+) fenêtre\(s\) agencée\(s\) \((.+)\)\.$/,
    en: '$1 window(s) tiled ($2).',
    es: '$1 ventana(s) organizada(s) ($2).',
  },
  {
    pattern: /^Positions et tailles des fenêtres réinitialisées\.$/,
    en: 'Window positions and sizes reset.',
    es: 'Posiciones y tamaños de ventanas restablecidos.',
  },
  {
    pattern: /^Réinitialisation positions : (.+)$/,
    en: 'Reset positions: $1',
    es: 'Restablecer posiciones: $1',
  },
  {
    pattern: /^Almanax chargé depuis le cache hors-ligne\.$/,
    en: 'Almanax loaded from offline cache.',
    es: 'Almanax cargado desde la caché sin conexión.',
  },
  {
    pattern: /^Synchronisation Almanax impossible : (.+)$/,
    en: 'Almanax sync failed: $1',
    es: 'Error al sincronizar Almanax: $1',
  },
  {
    pattern: /^Saisissez un nom de preset valide\.$/,
    en: 'Enter a valid preset name.',
    es: 'Introduce un nombre de perfil válido.',
  },
  {
    pattern: /^Preset '(.+)' enregistré\.$/,
    en: "Preset '$1' saved.",
    es: "Perfil '$1' guardado.",
  },
  {
    pattern: /^Preset '(.+)' supprimé\.$/,
    en: "Preset '$1' deleted.",
    es: "Perfil '$1' eliminado.",
  },
  {
    pattern: /^Configuration appliquée à tous les appareils\.$/,
    en: 'Configuration applied to all devices.',
    es: 'Configuración aplicada a todos los dispositivos.',
  },
  {
    pattern: /^Configuration exportée : (.+)$/,
    en: 'Configuration exported: $1',
    es: 'Configuración exportada: $1',
  },
  {
    pattern: /^Échec export configuration : (.+)$/,
    en: 'Configuration export failed: $1',
    es: 'Error al exportar configuración: $1',
  },
  {
    pattern: /^Impossible de lire le fichier de configuration\.$/,
    en: 'Unable to read configuration file.',
    es: 'No se pudo leer el archivo de configuración.',
  },
  {
    pattern: /^Fichier JSON invalide\.$/,
    en: 'Invalid JSON file.',
    es: 'Archivo JSON no válido.',
  },
  {
    pattern: /^Configuration importée depuis (.+)\.$/,
    en: 'Configuration imported from $1.',
    es: 'Configuración importada desde $1.',
  },
  {
    pattern: /^Ouverture du lien externe : (.+)$/,
    en: 'Opening external link: $1',
    es: 'Abriendo enlace externo: $1',
  },
  {
    pattern: /^Lien externe non autorisé : '(.+)'$/,
    en: "Unauthorized external link: '$1'",
    es: "Enlace externo no autorizado: '$1'",
  },
  {
    pattern: /^Action non reconnue : '(.+)'$/,
    en: "Unrecognized action: '$1'",
    es: "Acción no reconocida: '$1'",
  },
  {
    pattern: /^Erreur parsing IPC: (.+)$/,
    en: 'IPC parsing error: $1',
    es: 'Error al analizar IPC: $1',
  },
];
