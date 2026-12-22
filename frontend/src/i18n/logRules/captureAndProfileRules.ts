import type { LogRule } from '../logTranslator';

export const CAPTURE_AND_PROFILE_RULES: readonly LogRule[] = [
  // Captures & clipboard
  {
    pattern: /^Capture PNG copiée dans le presse-papiers? \(Ctrl\+Shift\+S\) !$/,
    en: 'PNG screenshot copied to clipboard (Ctrl+Shift+S)!',
    es: 'Captura PNG copiada al portapapeles (Ctrl+Shift+S).',
  },
  {
    pattern: /^Capture copiée dans le presse-papiers? \(Ctrl\+V\)\.$/,
    en: 'Screenshot copied to clipboard (Ctrl+V).',
    es: 'Captura copiada al portapapeles (Ctrl+V).',
  },
  {
    pattern: /^Capture presse-papiers? impossible : (.+)$/,
    en: 'Clipboard screenshot failed: $1',
    es: 'No se pudo copiar la captura al portapapeles: $1',
  },
  {
    pattern: /^Dossier de sauvegarde enregistré : (.+)$/,
    en: 'Save folder updated: $1',
    es: 'Carpeta de guardado actualizada: $1',
  },
  {
    pattern: /^Impossible de choisir le dossier : (.+)$/,
    en: 'Unable to select folder: $1',
    es: 'No se pudo elegir la carpeta: $1',
  },
  {
    pattern: /^Capture d'écran enregistrée : (.+)$/,
    en: 'Screenshot saved: $1',
    es: 'Captura de pantalla guardada: $1',
  },
  {
    pattern: /^Capture annulée \(aucun dossier sélectionné\)\.$/,
    en: 'Screenshot cancelled (no folder selected).',
    es: 'Captura cancelada (ninguna carpeta seleccionada).',
  },
  {
    pattern: /^Capture impossible : (.+)$/,
    en: 'Screenshot failed: $1',
    es: 'Error de captura: $1',
  },
  {
    pattern: /^Vidéo enregistrée : (.+)$/,
    en: 'Video saved: $1',
    es: 'Vídeo guardado: $1',
  },
  {
    pattern: /^Connectez un appareil avant de démarrer un enregistrement\.$/,
    en: 'Connect a device before starting a recording.',
    es: 'Conecta un dispositivo antes de iniciar la grabación.',
  },
  {
    pattern: /^Enregistrement vidéo démarré : (.+)$/,
    en: 'Video recording started: $1',
    es: 'Grabación de vídeo iniciada: $1',
  },
  {
    pattern: /^Enregistrement annulée? \(aucun dossier sélectionné\)\.$/,
    en: 'Recording cancelled (no folder selected).',
    es: 'Grabación cancelada (ninguna carpeta seleccionada).',
  },
  {
    pattern: /^Impossible d'enregistrer l'écran : (.+)$/,
    en: 'Unable to record screen: $1',
    es: 'No se pudo grabar la pantalla: $1',
  },
  // Native Android profiles & Play Store
  {
    pattern: /^Aucun appareil connecté pour configurer le compte\.$/,
    en: 'No connected device to configure account.',
    es: 'Ningún dispositivo conectado para configurar la cuenta.',
  },
  {
    pattern: /^Activation de Dofus Touch sur le profil (\d+)\.\.\.$/,
    en: 'Enabling DOFUS Touch on profile $1...',
    es: 'Activando DOFUS Touch en el perfil $1...',
  },
  {
    pattern: /^Activation de l'APK officiel sur le profil (\d+)\.\.\.$/,
    en: 'Activating official APK on profile $1...',
    es: 'Activando el APK oficial en el perfil $1...',
  },
  {
    pattern: /^DOFUS Touch officiel activé sur le profil (\d+)\.$/,
    en: 'Official DOFUS Touch enabled on profile $1.',
    es: 'DOFUS Touch oficial activado en el perfil $1.',
  },
  {
    pattern: /^Échec activation profil (\d+) : (.+)$/,
    en: 'Failed to enable profile $1: $2',
    es: 'Error al activar perfil $1: $2',
  },
  {
    pattern: /^Compte (\d+) prêt : (.+)$/,
    en: 'Account $1 ready: $2',
    es: 'Cuenta $1 lista: $2',
  },
  {
    pattern: /^Identifiant de package Android invalide\.$/,
    en: 'Invalid Android package identifier.',
    es: 'Identificador de paquete Android no válido.',
  },
  {
    pattern: /^Ouverture de Google Play Store sur l'appareil\.$/,
    en: 'Opening Google Play Store on device.',
    es: 'Abriendo Google Play Store en el dispositivo.',
  },
  {
    pattern: /^Réactivation automatique au branchement : (.+)$/,
    en: 'Automatic reactivation on plug-in: $1',
    es: 'Reactivación automática al conectar: $1',
  },
];
