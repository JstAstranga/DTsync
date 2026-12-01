import type { LangCode } from '../types/dtsync';

type ReplacerFn = (match: RegExpMatchArray, lang: Exclude<LangCode, 'fr'>) => string;

interface LogRule {
  pattern: RegExp;
  en?: string;
  es?: string;
  format?: ReplacerFn;
}

const LOG_PREFIX_RE =
  /^(?:\[(?:SUCCESS|INFO|WARN|ERROR|ACTION|DISCONNECT|TEAM|SCRCPY|AFFICHAGE|OAUTH|QR-CODE|AUTO-CONNECT|INITIATIVE|CODEC-AUTO|CLONAGE|DTSync|mirror-err|scrcpy-err|mirror|scrcpy)\]\s*)+(?:ERROR:\s*)?/i;

export function formatLogForBeginner(text: string): string {
  return text.replace(LOG_PREFIX_RE, '').trim();
}

function translateStateWord(raw: string, lang: 'en' | 'es'): string {
  const low = raw.trim().toLowerCase();
  if (low === 'activé' || low === 'activée') return lang === 'en' ? 'Enabled' : 'Activado';
  if (low === 'désactivé' || low === 'désactivée') return lang === 'en' ? 'Disabled' : 'Desactivado';
  if (low === 'coupé' || low === 'muet') return lang === 'en' ? 'muted' : 'silenciado';
  if (low === 'rétabli' || low === 'activé (son)') return lang === 'en' ? 'unmuted' : 'reactivado';
  if (low === 'normal') return 'Normal';
  return raw;
}

const TEMPLATE_ARG_RE = /\$(\d+)/g;

const LOG_RULES: readonly LogRule[] = [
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

  // Devices, USB, Wi-Fi, QR, ADB
  {
    pattern: /^Interface USB ADB détectée sous Windows : relance automatique du serveur ADB\.\.\.$/,
    en: 'Windows ADB USB interface detected: restarting ADB server automatically...',
    es: 'Interfaz USB ADB detectada en Windows: reiniciando el servidor ADB...',
  },
  {
    pattern: /^Interface USB ADB détectée : actualisation du serveur ADB\.\.\.$/,
    en: 'ADB USB interface detected: refreshing ADB server...',
    es: 'Interfaz USB ADB detectada: actualizando servidor ADB...',
  },
  {
    pattern: /^Relance ADB et détection des périphériques USB \/ souris\.\.\.$/,
    en: 'Restarting ADB and scanning USB devices / mouse...',
    es: 'Reiniciando ADB y detectando dispositivos USB / ratón...',
  },
  {
    pattern: /^Appareils et comptes synchronisés\.$/,
    en: 'Devices and accounts synchronized.',
    es: 'Dispositivos y cuentas sincronizados.',
  },
  {
    pattern: /^Appareil (.+) en état 'offline' : reconnexion ADB automatique\.\.\.$/,
    en: "Device $1 is 'offline': reconnecting ADB automatically...",
    es: "Dispositivo $1 'offline': reconexión ADB automática...",
  },
  {
    pattern: /^Appareil (.+) détecté hors ligne \(offline\) : tentative de reconnexion ADB\.\.\.$/,
    en: 'Device $1 detected offline: attempting ADB reconnection...',
    es: 'Dispositivo $1 detectado sin conexión (offline): intentando reconexión ADB...',
  },
  {
    pattern: /^Appareil (.+) hors-ligne : rebranchez le câble USB\.$/,
    en: 'Device $1 offline: replug the USB cable.',
    es: 'Dispositivo $1 sin conexión: vuelve a conectar el cable USB.',
  },
  {
    pattern: /^Appareil (.+) détecté mais non autorisé : déverrouillez l'écran et acceptez « Autoriser le débogage USB »\.$/,
    en: 'Device $1 detected but unauthorized: unlock the screen and accept "Allow USB debugging".',
    es: 'Dispositivo $1 detectado sin autorización: desbloquea la pantalla y acepta "Permitir depuración USB".',
  },
  {
    pattern: /^Appareil déconnecté\. En attente de reconnexion USB \/ Wi-Fi\.\.\.$/,
    en: 'Device disconnected. Waiting for USB / Wi-Fi reconnection...',
    es: 'Dispositivo desconectado. Esperando reconexión USB / Wi-Fi...',
  },
  {
    pattern: /^(.+) connecté : (.+) \((.+) - (.+)\)$/,
    en: '$1 connected: $2 ($3 - $4)',
    es: '$1 conectado: $2 ($3 - $4)',
  },
  {
    pattern: /^(.+) détecté : (.+) \((.+)\)\.$/,
    en: '$1 detected: $2 ($3).',
    es: '$1 detectado: $2 ($3).',
  },
  {
    pattern: /^Aucun appareil détecté via USB ou Wi-Fi\.$/,
    en: 'No device detected via USB or Wi-Fi.',
    es: 'Ningún dispositivo detectado por USB o Wi-Fi.',
  },
  {
    pattern: /^Température élevée sur (.+) \((.+)°C\) : activez le mode Éco \/ Confort Session ou éteignez la dalle\.$/,
    en: 'High temperature on $1 ($2°C): enable Eco / Session Comfort mode or turn off the screen.',
    es: 'Temperatura alta en $1 ($2°C): activa el modo Eco / Confort Sesión o apaga la pantalla.',
  },
  {
    pattern: /^Reconnexion Wi-Fi automatique : (.+)$/,
    en: 'Automatic Wi-Fi reconnection: $1',
    es: 'Reconexión Wi-Fi automática: $1',
  },
  {
    pattern: /^Tous les appareils ont été déconnectés\.$/,
    en: 'All devices have been disconnected.',
    es: 'Todos los dispositivos se han desconectado.',
  },
  {
    pattern: /^Appareil (.+) déconnecté\.$/,
    en: 'Device $1 disconnected.',
    es: 'Dispositivo $1 desconectado.',
  },
  {
    pattern: /^Appareil (.+) réactivé\.$/,
    en: 'Device $1 reactivated.',
    es: 'Dispositivo $1 reactivado.',
  },
  {
    pattern: /^Appareil (.+) supprimé de DTSync\.$/,
    en: 'Device $1 removed from DTSync.',
    es: 'Dispositivo $1 eliminado de DTSync.',
  },
  {
    pattern: /^Appareil (.+) retiré\.$/,
    en: 'Device $1 removed.',
    es: 'Dispositivo $1 retirado.',
  },
  {
    pattern: /^Appareil renommé : (.+)$/,
    en: 'Device renamed: $1',
    es: 'Dispositivo renombrado: $1',
  },
  {
    pattern: /^Wi-Fi déconnecté \((.+)\)\.$/,
    en: 'Wi-Fi disconnected ($1).',
    es: 'Wi-Fi desconectado ($1).',
  },
  {
    pattern: /^Échec déconnexion Wi-Fi : (.+)$/,
    en: 'Wi-Fi disconnect failed: $1',
    es: 'Error al desconectar Wi-Fi: $1',
  },
  {
    pattern: /^Wi-Fi actif sur (.+) : vous pouvez débrancher le câble USB\.$/,
    en: 'Wi-Fi active on $1: you can unplug the USB cable.',
    es: 'Wi-Fi activo en $1: ya puedes desconectar el cable USB.',
  },
  {
    pattern: /^Échec activation Wi-Fi : (.+)$/,
    en: 'Failed to enable Wi-Fi: $1',
    es: 'Error al activar Wi-Fi: $1',
  },
  {
    pattern: /^Reconnecté en Wi-Fi à (.+)\.$/,
    en: 'Reconnected over Wi-Fi to $1.',
    es: 'Reconectado por Wi-Fi a $1.',
  },
  {
    pattern: /^Connecté en Wi-Fi à (.+)\.$/,
    en: 'Connected over Wi-Fi to $1.',
    es: 'Conectado por Wi-Fi a $1.',
  },
  {
    pattern: /^Connexion Wi-Fi échouée \((.+)\) : (.+)$/,
    en: 'Wi-Fi connection failed ($1): $2',
    es: 'Conexión Wi-Fi fallida ($1): $2',
  },
  {
    pattern: /^Recherche des appareils sur le réseau Wi-Fi local\.\.\.$/,
    en: 'Scanning local Wi-Fi network for devices...',
    es: 'Buscando dispositivos en la red Wi-Fi local...',
  },
  {
    pattern: /^Scan Wi-Fi terminé : (\d+) appareil\(s\) détecté\(s\) \((\d+) prêt\(s\)\)\.$/,
    en: 'Wi-Fi scan complete: $1 device(s) detected ($2 ready).',
    es: 'Escaneo Wi-Fi completado: $1 dispositivo(s) detectado(s) ($2 listo(s)).',
  },
  {
    pattern: /^Saisissez une adresse IPv4 et un port valides \(ex\. (.+)\)\.$/,
    en: 'Enter a valid IPv4 address and port (e.g. $1).',
    es: 'Introduce una dirección IPv4 y un puerto válidos (ej. $1).',
  },
  {
    pattern: /^Saisissez une adresse IPv4 valide\.$/,
    en: 'Enter a valid IPv4 address.',
    es: 'Introduce una dirección IPv4 válida.',
  },
  {
    pattern: /^Port ou code d'appairage invalide\.$/,
    en: 'Invalid pairing port or code.',
    es: 'Puerto o código de emparejamiento no válido.',
  },
  {
    pattern: /^Appairé et connecté en Wi-Fi à (.+)\.$/,
    en: 'Paired and connected via Wi-Fi to $1.',
    es: 'Emparejado y conectado por Wi-Fi a $1.',
  },
  {
    pattern: /^Appairé mais port de connexion introuvable\. Vérifiez que le débogage sans fil reste activé\.$/,
    en: 'Paired, but connection port not found. Make sure Wireless Debugging remains enabled.',
    es: 'Emparejado, pero no se encontró el puerto de conexión. Comprueba que la depuración inalámbrica siga activa.',
  },
  {
    pattern: /^Échec appairage Wi-Fi : (.+)$/,
    en: 'Wi-Fi pairing failed: $1',
    es: 'Error al emparejar Wi-Fi: $1',
  },
  {
    pattern: /^Session d'appairage ouverte \(Service : (.+), Code : (.+)\)\.$/,
    en: 'Pairing session opened (Service: $1, Code: $2).',
    es: 'Sesión de emparejamiento abierta (Servicio: $1, Código: $2).',
  },
  {
    pattern: /^Appairage QR réussi, mais connexion Wi-Fi à (.+) impossible : (.+)$/,
    en: 'QR pairing succeeded, but Wi-Fi connection to $1 failed: $2',
    es: 'Emparejamiento QR exitoso, pero no se pudo conectar por Wi-Fi a $1: $2',
  },
  {
    pattern: /^Adresse IP invalide pour reconnexion Wi-Fi : '(.+)'$/,
    en: "Invalid IP address for Wi-Fi reconnection: '$1'",
    es: "Dirección IP no válida para reconexión Wi-Fi: '$1'",
  },
  {
    pattern: /^Reconnexion (.+) impossible : (.+)$/,
    en: 'Reconnection to $1 failed: $2',
    es: 'Error al reconectar con $1: $2',
  },

  // Mirror & hardware controls
  {
    pattern: /^Miroir arrêté pour (.+)\.$/,
    en: 'Mirror stopped for $1.',
    es: 'Espejo detenido para $1.',
  },
  {
    pattern: /^Erreur lancement miroir (.+) : (.+)$/,
    en: 'Mirror launch error ($1): $2',
    es: 'Error al iniciar espejo ($1): $2',
  },
  {
    pattern: /^Miroir arrêté, écran physique restauré\.$/,
    en: 'Mirror stopped, physical screen restored.',
    es: 'Espejo detenido, pantalla física restaurada.',
  },
  {
    pattern: /^Coupure du flux miroir \((.+)\) \(Code: (.+)\)\. Auto-reconnexion dans (\d+) ms\.\.\.$/,
    en: 'Mirror stream interrupted ($1) (Code: $2). Auto-reconnecting in $3 ms...',
    es: 'Corte del flujo espejo ($1) (Código: $2). Reconexión automática en $3 ms...',
  },
  {
    pattern: /^Reconnexion automatique du miroir \((.+)\)\.\.\.$/,
    en: 'Auto-reconnecting mirror ($1)...',
    es: 'Reconectando espejo automáticamente ($1)...',
  },
  {
    pattern: /^Échec reconnexion miroir \((.+)\) : (.+)$/,
    en: 'Mirror reconnect failed ($1): $2',
    es: 'Error al reconectar espejo ($1): $2',
  },
  {
    pattern: /^Miroir \((.+)\) arrêté après (\d+) tentatives échouées \(Code: (.+)\)\. Écran physique restauré\.$/,
    en: 'Mirror ($1) stopped after $2 failed attempts (Code: $3). Physical screen restored.',
    es: 'Espejo ($1) detenido tras $2 intentos fallidos (Código: $3). Pantalla física restaurada.',
  },
  {
    pattern: /^Miroir \((.+)\) terminé \(Code: (.+)\)\. Écran physique restauré\.$/,
    en: 'Mirror ($1) ended (Code: $2). Physical screen restored.',
    es: 'Espejo ($1) finalizado (Código: $2). Pantalla física restaurada.',
  },
  {
    pattern: /^Miroir \((.+)\) terminé: (.+)\. Écran physique restauré\.$/,
    en: 'Mirror ($1) ended: $2. Physical screen restored.',
    es: 'Espejo ($1) finalizado: $2. Pantalla física restaurada.',
  },
  {
    pattern: /^Tablette verrouillée : l'écran reste allumé\. Dès votre code\/schéma saisi, l'écran s'éteindra automatiquement\.$/,
    en: 'Tablet locked: screen stays on. Once unlocked, the screen will turn off automatically.',
    es: 'Tableta bloqueada: la pantalla sigue encendida. Al desbloquearla, se apagará automáticamente.',
  },
  {
    pattern: /^Code\/schéma validé ! Écran physique éteint automatiquement \(Miroir actif sur PC\)\.$/,
    en: 'Unlocked! Physical screen turned off automatically (Mirror active on PC).',
    es: 'Desbloqueado. Pantalla física apagada automáticamente (Espejo activo en PC).',
  },
  {
    pattern: /^Aucun appareil connecté pour régler la protection batterie\.$/,
    en: 'No connected device to configure battery protection.',
    es: 'Ningún dispositivo conectado para ajustar la protección de batería.',
  },
  {
    pattern: /^Réglage batterie impossible \((.+)\) : (.+)$/,
    en: 'Unable to adjust battery setting ($1): $2',
    es: 'No se pudo ajustar la batería ($1): $2',
  },
  {
    pattern: /^Aucun appareil connecté pour la liste blanche batterie\.$/,
    en: 'No connected device for Android battery whitelist.',
    es: 'Ningún dispositivo conectado para la lista blanca de batería.',
  },
  {
    pattern: /^Liste blanche batterie Android \(Doze\) activée pour (\d+) paquet\(s\) sur (.+)\.$/,
    en: 'Android battery whitelist (Doze) enabled for $1 package(s) on $2.',
    es: 'Lista blanca de batería Android (Doze) activada para $1 paquete(s) en $2.',
  },
  {
    pattern: /^Liste blanche batterie Android \(Doze\) désactivée pour (\d+) paquet\(s\) sur (.+)\.$/,
    en: 'Android battery whitelist (Doze) disabled for $1 package(s) on $2.',
    es: 'Lista blanca de batería Android (Doze) desactivada para $1 paquete(s) en $2.',
  },
  {
    pattern: /^Liste blanche batterie impossible sur (.+) : (.+)$/,
    en: 'Battery whitelist failed on $1: $2',
    es: 'Error en lista blanca de batería en $1: $2',
  },
  {
    pattern: /^Aucun appareil connecté pour vider le cache\.$/,
    en: 'No connected device to clear cache.',
    es: 'Ningún dispositivo conectado para limpiar la caché.',
  },
  {
    pattern: /^Nettoyage du cache en cours\.\.\.$/,
    en: 'Clearing cache...',
    es: 'Limpiando caché...',
  },
  {
    pattern: /^Cache vidé : (.+) Mo libérés\.$/,
    en: 'Cache cleared: $1 MB freed.',
    es: 'Caché vaciada: $1 MB liberados.',
  },
  {
    pattern: /^Échec nettoyage cache : (.+)$/,
    en: 'Cache clear failed: $1',
    es: 'Error al limpiar caché: $1',
  },
  {
    pattern: /^Aucun appareil connecté pour contrôler l'écran\.$/,
    en: 'No connected device to control screen.',
    es: 'Ningún dispositivo conectado para controlar la pantalla.',
  },
  {
    pattern: /^Contrôle écran impossible \((.+)\) : (.+)$/,
    en: 'Screen control failed ($1): $2',
    es: 'Control de pantalla fallido ($1): $2',
  },
  {
    pattern: /^Bouton Power \((.+)\) : (.+)$/,
    en: 'Power button ($1): $2',
    es: 'Botón Power ($1): $2',
  },
  {
    pattern: /^Signal Power envoyé à (.+)\.$/,
    en: 'Power signal sent to $1.',
    es: 'Señal Power enviada a $1.',
  },
  {
    pattern: /^Contrôle son \((.+)\) : (.+)$/,
    en: 'Audio control ($1): $2',
    es: 'Control de sonido ($1): $2',
  },
  {
    pattern: /^Son de (.+) (coupé|rétabli|activé|désactivé|muet|normal)\.$/i,
    format: (m, lang) => {
      const state = translateStateWord(m[2], lang);
      return lang === 'en' ? `Audio on ${m[1]} ${state}.` : `Sonido de ${m[1]} ${state}.`;
    },
  },
  {
    pattern: /^Rotation automatique \((.+)\) : (.+)\.$/,
    format: (m, lang) => {
      const state = translateStateWord(m[2], lang);
      return lang === 'en' ? `Auto-rotation (${m[1]}): ${state}.` : `Rotación automática (${m[1]}): ${state}.`;
    },
  },
  {
    pattern: /^Orientation \((.+)\) réglée : (.+)\.$/,
    en: 'Orientation ($1) set: $2.',
    es: 'Orientación ($1) ajustada: $2.',
  },

  // Captures & clipboard
  {
    pattern: /^Capture PNG copiée dans le presse-papier \(Ctrl\+Shift\+S\) !$/,
    en: 'PNG screenshot copied to clipboard (Ctrl+Shift+S)!',
    es: 'Captura PNG copiada al portapapeles (Ctrl+Shift+S).',
  },
  {
    pattern: /^Capture copiée dans le presse-papiers \(Ctrl\+V\)\.$/,
    en: 'Screenshot copied to clipboard (Ctrl+V).',
    es: 'Captura copiada al portapapeles (Ctrl+V).',
  },
  {
    pattern: /^Capture presse-papier impossible : (.+)$/,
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

const LOG_TRANSLATION_CACHE = new Map<string, string>();
const LOG_CACHE_LIMIT = 500;

export function translateLogMessage(
  raw: string,
  lang: LangCode,
  technicalMode = false,
): string {
  if (technicalMode) {
    return raw;
  }
  const cacheKey = `${lang}:${raw}`;
  const cached = LOG_TRANSLATION_CACHE.get(cacheKey);
  if (cached !== undefined) {
    return cached;
  }

  const clean = formatLogForBeginner(raw);
  let translated = clean;
  if (lang !== 'fr') {
    const target: 'en' | 'es' = lang === 'es' ? 'es' : 'en';
    for (let i = 0; i < LOG_RULES.length; i += 1) {
      const rule = LOG_RULES[i];
      const match = clean.match(rule.pattern);
      if (!match) continue;
      if (rule.format) {
        translated = rule.format(match, target);
        break;
      }
      const template = target === 'es' ? rule.es : rule.en;
      if (!template) {
        translated = clean;
        break;
      }
      translated = template.replace(TEMPLATE_ARG_RE, (_, idx) => match[Number(idx)] ?? '');
      break;
    }
  }

  if (LOG_TRANSLATION_CACHE.size >= LOG_CACHE_LIMIT) {
    const oldestKey = LOG_TRANSLATION_CACHE.keys().next().value;
    if (oldestKey !== undefined) {
      LOG_TRANSLATION_CACHE.delete(oldestKey);
    }
  }
  LOG_TRANSLATION_CACHE.set(cacheKey, translated);
  return translated;
}
