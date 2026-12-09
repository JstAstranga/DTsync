import type { LogRule } from '../logTranslator';

export const CLONER_RULES: readonly LogRule[] = [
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
  // Cloner & OAuth routing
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
    pattern: /^Échec activation profil (\d+) : (.+)$/,
    en: 'Failed to enable profile $1: $2',
    es: 'Error al activar perfil $1: $2',
  },
  {
    pattern: /^Préparation du Compte (\d+) en cours\.\.\.$/,
    en: 'Preparing Account $1...',
    es: 'Preparando Cuenta $1...',
  },
  {
    pattern: /^Compte (\d+) prêt : (.+)$/,
    en: 'Account $1 ready: $2',
    es: 'Cuenta $1 lista: $2',
  },
  {
    pattern: /^Échec préparation Compte (\d+) : (.+)$/,
    en: 'Account $1 setup failed: $2',
    es: 'Error al preparar Cuenta $1: $2',
  },
  {
    pattern: /^Aucun appareil connecté pour retirer cet emplacement\.$/,
    en: 'No connected device to remove this slot.',
    es: 'Ningún dispositivo conectado para quitar este espacio.',
  },
  {
    pattern: /^Désinstallation du Compte (\d+) sur l'appareil\.\.\.$/,
    en: 'Uninstalling Account $1 from device...',
    es: 'Desinstalando Cuenta $1 del dispositivo...',
  },
  {
    pattern: /^Compte (\d+) désinstallé\.$/,
    en: 'Account $1 uninstalled.',
    es: 'Cuenta $1 desinstalada.',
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
    pattern: /^⚡ Démarrage du clonage natif DTSync pour le Compte (\d+) \(package: (.+)\)\.\.\.$/,
    en: '⚡ Starting native DTSync cloning for Account $1 (package: $2)...',
    es: '⚡ Iniciando clonación nativa DTSync para Cuenta $1 (paquete: $2)...',
  },
  {
    pattern: /^🔄 Nouvelle version détectée sur l'appareil\. Actualisation du package de base\.\.\.$/,
    en: '🔄 New version detected on device. Refreshing base package...',
    es: '🔄 Nueva versión detectada en el dispositivo. Actualizando paquete base...',
  },
  {
    pattern: /^🔍 Inspection des packages originaux DOFUS Touch sur l'appareil\.\.\.$/,
    en: '🔍 Inspecting original DOFUS Touch packages on device...',
    es: '🔍 Inspeccionando paquetes originales de DOFUS Touch en el dispositivo...',
  },
  {
    pattern: /^📦 Étape 1\/4 : Extraction de l'APK officiel \(Compte (\d+)\)\.\.\.$/,
    en: '📦 Step 1/4: Extracting official APK (Account $1)...',
    es: '📦 Paso 1/4: Extrayendo APK oficial (Cuenta $1)...',
  },
  {
    pattern: /^📦 Étape 1\/4 : Extraction de (\d+) composants split DOFUS Touch\.\.\.$/,
    en: '📦 Step 1/4: Extracting $1 DOFUS Touch split components...',
    es: '📦 Paso 1/4: Extrayendo $1 componentes split de DOFUS Touch...',
  },
  {
    pattern: /^📥 Téléchargement composant (\d+\/\d+) \((.+)\)\.\.\.$/,
    en: '📥 Downloading component $1 ($2)...',
    es: '📥 Descargando componente $1 ($2)...',
  },
  {
    pattern: /^⚙️ Fusion intelligente des splits en APK autonome\.\.\.$/,
    en: '⚙️ Merging split APKs into standalone APK...',
    es: '⚙️ Fusionando splits en un APK independiente...',
  },
  {
    pattern: /^✅ APK autonome unifié fusionné avec succès !$/,
    en: '✅ Unified standalone APK merged successfully!',
    es: '✅ APK independiente unificado con éxito.',
  },
  {
    pattern: /^📦 Étape 1\/4 : APK de base prêt dans le cache \(Compte (\d+)\) !$/,
    en: '📦 Step 1/4: Base APK ready in cache (Account $1)!',
    es: '📦 Paso 1/4: APK base listo en caché (Cuenta $1).',
  },
  {
    pattern: /^🧬 Étape 2\/4 : Mutation d'identité \((.+)\) & patch AXML \(Compte (\d+)\)\.\.\.$/,
    en: '🧬 Step 2/4: Identity mutation ($1) & AXML patch (Account $2)...',
    es: '🧬 Paso 2/4: Mutación de identidad ($1) y parche AXML (Cuenta $2)...',
  },
  {
    pattern: /^🔐 Étape 3\/4 : Alignement ZipAlign 4K & Signature RSA-2048 \(Compte (\d+)\)\.\.\.$/,
    en: '🔐 Step 3/4: 4K ZipAlign & RSA-2048 signing (Account $1)...',
    es: '🔐 Paso 3/4: Alineación ZipAlign 4K y firma RSA-2048 (Cuenta $1)...',
  },
  {
    pattern: /^🚀 Étape 4\/4 : Déploiement ADB ultra-rapide sur l'appareil \(Compte (\d+)\)\.\.\.$/,
    en: '🚀 Step 4/4: Fast ADB deployment to device (Account $1)...',
    es: '🚀 Paso 4/4: Despliegue rápido por ADB al dispositivo (Cuenta $1)...',
  },
  {
    pattern: /^Réactivation automatique au branchement : (.+)$/,
    en: 'Automatic reactivation on plug-in: $1',
    es: 'Reactivación automática al conectar: $1',
  },
  {
    pattern: /^Routage automatique activé sur (.+) vers (.+) \(pause temporaire de (.+)\)$/,
    en: 'Automatic routing enabled on $1 to $2 (temporarily pausing $3)',
    es: 'Enrutamiento automático activado en $1 hacia $2 (pausa temporal de $3)',
  },
  {
    pattern: /^Packages DOFUS restaurés sur (.+) après connexion \((.+)\)$/,
    en: 'DOFUS packages restored on $1 after login ($2)',
    es: 'Paquetes de DOFUS restaurados en $1 tras iniciar sesión ($2)',
  },
  {
    pattern: /^(.+) : un autre compte DOFUS est déjà ouvert, sélectionnez votre icône puis « Une seule fois »\.$/,
    en: '$1: another DOFUS account is already open, pick its icon and tap "Just once".',
    es: '$1: otra cuenta de DOFUS ya está abierta, selecciona su icono y pulsa "Solo una vez".',
  },
];
