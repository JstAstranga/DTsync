# Charte Fair-Play & Conformité Technique aux CGU d'Ankama (DOFUS Touch)

> **Avis important de transparence :** **DTSync** est un outil communautaire indépendant et open source. Il n'est **ni affilié à, ni sponsorisé par, ni officiellement approuvé ou certifié par Ankama Games**. Ce document explique factuellement ce que fait le logiciel au niveau technique et comment son architecture respecte les principes de fair-play des Conditions Générales d'Utilisation (CGU) de DOFUS Touch.

---

## 1. Principe fondamental : 100 % matériel réel, zéro émulation

Contrairement aux émulateurs Android sur PC (BlueStacks, LDPlayer, Nox, MuMu, etc.) qui virtualisent Android sur x86 et simulent un appareil mobile :

* **Le jeu tourne physiquement sur votre smartphone ou tablette Android réelle** (ARM natif).
* DTSync n'exécute aucune machine virtuelle et n'émule aucun système Android sur votre ordinateur.
* Votre ordinateur sert uniquement d'**écran déporté à faible latence** et de **clavier/souris physique** pour votre appareil Android, via les outils standards **Google ADB** et **scrcpy**.

---

## 2. Règle d'or respectée par le code : 1 clic = 1 action sur 1 compte

L'architecture de DTSync interdit par conception toute forme de jeu automatisé ou multiplié :

| Pratique interdite par les CGU | Comportement vérifiable dans DTSync |
| :--- | :--- |
| **Bots, macros & scripts** | **Strictement absent.** DTSync n'analyse jamais l'écran (aucun OCR, aucune détection de pixels, aucun bot de combat/récolte/HDV). |
| **Synchronisation / Broadcasting de clics** | **Strictement absent.** Chaque clic souris ou touche clavier n'est envoyé qu'à la **seule fenêtre scrcpy actuellement active au premier plan**. Il n'existe aucune duplication d'entrées vers d'autres comptes. |
| **Injection DLL / Lecture mémoire** | **Strictement absent.** DTSync ne lit pas la mémoire du jeu, ne modifie aucune bibliothèque et n'injecte aucun module dans le processus du jeu. |
| **Interception / Altération réseau** | **Strictement absent.** DTSync ne place aucun proxy devant le trafic vers les serveurs Ankama. Les flux vidéo/input entre le PC et votre tablette passent uniquement par votre câble USB ou votre réseau local via `127.0.0.1` / tunnel ADB. |
| **Contournement des limites serveur** | **Strictement absent.** Chaque compte se connecte avec ses propres identifiants légitimes depuis votre appareil physique réel. |

---

## 3. Fonctionnement de la bascule clavier / souris (F1-F4 & Cycle)

DTSync propose uniquement des **raccourcis de changement de fenêtre Windows** (par défaut `F1` à `F4` ou la touche `²` pour passer à la fenêtre suivante, ainsi que les boutons latéraux de souris lorsque les fenêtres de jeu sont actives) :

* L'enregistrement des raccourcis globaux repose sur l'API Windows standard `RegisterHotKey`, active uniquement pour changer le focus entre vos fenêtres ouvertes (pas de hook clavier global enregistrant votre frappe).
* Une fois le focus posé sur le Compte 2, vous jouez manuellement ce personnage exactement comme lorsque vous faites `Alt+Tab` entre deux fenêtres Windows.
* La protection `Anti-Modifier Lock` libère simplement d'éventuelles touches `Ctrl`/`Alt`/`Shift` restées bloquées lors d'un changement rapide de fenêtre, sans jamais générer d'actions de jeu.

---

## 4. Architecture multi-comptes Android légitime

Pour afficher plusieurs comptes côte à côte sur un même moniteur PC depuis votre tablette ou téléphone :

1. **Profils attachés Android natifs** : DTSync détecte votre compte principal (`User 0`), votre profil professionnel Android (ex. *Island* / *Shelter*) et vos emplacements isolés sur l'appareil physique.
2. **Affichages virtuels isolés (`--new-display`)** : Chaque session ouvre un affichage virtuel Android natif via `scrcpy` sur son propre port local (`127.0.0.1`), sans modifier les fichiers de jeu sur les serveurs.
3. **Écran physique éteint & protection batterie** : L'option d'extinction de dalle (`--turn-screen-off`) et le bridage de charge à 80 % utilisent uniquement les commandes système Android standard pour préserver la batterie et éviter la surchauffe de votre matériel lors des longues sessions.

---

## 5. Respect de la propriété intellectuelle d'Ankama

* **Aucun fichier du jeu n'est redistribué :** le dépôt open source de DTSync ne contient **aucun APK**, aucune ressource graphique extraite de DOFUS Touch, aucune police, ni aucun son appartenant à Ankama Games.
* **Authentification officielle :** lors de la connexion à vos comptes, vous vous identifiez toujours directement sur la page officielle Ankama sur votre appareil Android. DTSync ne voit, ne stocke et ne manipule jamais vos mots de passe ou jetons OAuth.
* **Almanax :** l'onglet Almanax consulte publiquement les informations calendaires pour vous aider à préparer vos offrandes et prévisions à 7 jours sans aucune interaction avec le client de jeu.
* **Captures d'écran & vidéos :** l'outil de capture utilise `adb exec-out screencap` et `scrcpy --record`, enregistrant localement dans le dossier de votre choix sur votre PC.

---

## 6. Bonne conduite du joueur

Même si DTSync est conçu pour offrir une ergonomie saine et strictement manuelle (**1 action = 1 effet**), vous restez seul responsable de votre utilisation du jeu conformément aux Conditions Générales d'Utilisation officielles d'Ankama et au règlement de vos serveurs. N'utilisez jamais de logiciels tiers d'automatisation ou de macros en parallèle.
