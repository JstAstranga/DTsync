import type { LogRule } from '../logTranslator';
import { translateStateWord } from './launchRules';

export const DEVICE_RULES: readonly LogRule[] = [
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
  // RAM flush & Samsung Bypass Charging
  {
    pattern: /^Aucun appareil connecté pour purger la RAM\.$/,
    en: 'No connected device to flush RAM.',
    es: 'Ningún dispositivo conectado para limpiar la RAM.',
  },
  {
    pattern: /^RAM tablette \((.+)\) purgée : (\d+) jeu\(x\) fantôme\(s\) fermé\(s\), \+(\d+) Mo libérés \(libre : (.+) Go\)\.$/,
    en: 'Tablet RAM ($1) flushed: $2 ghost game(s) closed, +$3 MB freed (free: $4 GB).',
    es: 'RAM de tableta ($1) limpiada: $2 juego(s) fantasma cerrado(s), +$3 MB liberados (libre: $4 GB).',
  },
  {
    pattern: /^Bypass Charging Samsung \((.+)\) activé \(0 mA vérifié\)\.$/,
    en: 'Samsung Bypass Charging ($1) enabled (0 mA verified).',
    es: 'Bypass Charging Samsung ($1) activado (0 mA verificado).',
  },
  {
    pattern: /^Bypass Charging Samsung \((.+)\) désactivé\.$/,
    en: 'Samsung Bypass Charging ($1) disabled.',
    es: 'Bypass Charging Samsung ($1) desactivado.',
  },
];
