# Charte Fair-Play & Conformité Technique aux CGU d'Ankama (DOFUS Touch)

> **Avis important de transparence :** **DTSync** est un outil communautaire indépendant et open source. Il n'est **ni affilié à, ni sponsorisé par, ni officiellement approuvé ou certifié par Ankama Games**. Ce document explique factuellement ce que fait le logiciel au niveau technique et comment son architecture respecte les principes de fair-play des Conditions Générales d'Utilisation (CGU) de DOFUS Touch.

---

## 1. Principe fondamental : 100 % matériel réel, zéro émulation

Contrairement aux émulateurs Android sur PC (BlueStacks, LDPlayer, Nox, MuMu, etc.) qui virtualisent Android sur x86 et simulent un appareil mobile :

* **Le jeu tourne physiquement sur votre smartphone ou tablette Android réelle** (ARM natif).
* DTSync n'exécute aucune machine virtuelle et n'émule aucun système Android sur votre ordinateur.
* Votre ordinateur sert uniquement d'**écran déporté à faible latence** et de **clavier/souris physique** pour votre appareil Android, via les outils standards **Google ADB** et **scrcpy**.

---

## 2. Règle d'or : 1 clic = 1 action sur 1 compte

DTSync sert uniquement à afficher vos écrans Android sur PC et à passer rapidement d'une fenêtre à l'autre :

| Principe Fair-Play | Fonctionnement dans DTSync |
| :--- | :--- |
| **Jeu 100 % manuel** | Aucun bot, aucune macro, aucune action automatique : vous jouez chaque personnage vous-même. |
| **Un seul compte contrôlé à la fois** | Chaque clic souris ou touche clavier n'agit que sur la **seule fenêtre active au premier plan**, jamais sur plusieurs comptes en même temps. |
| **Aucun émulateur** | Le jeu tourne directement sur votre vrai smartphone ou tablette Android, pas sur un PC virtuel. |
| **Application & connexion officielles** | Sur profil principal et profils rattachés Android natifs (Professionnel / Island / Shelter / Dual App), le jeu s'exécute depuis l'application officielle Play Store intacte, sans aucune modification binaire ni lecture d'identifiants. L'outil optionnel de préparation locale d'emplacement isolé reste hors connexion serveur et ne doit pas être confondu avec une automatisation. |

---

## 3. Fonctionnement de la bascule clavier / souris (`F1`-`F8` & Cycle)

DTSync propose uniquement des **raccourcis de changement de fenêtre Windows** (par défaut `F1` à `F8` ou la touche `²` pour passer à la fenêtre suivante, ainsi que les boutons latéraux de souris lorsque les fenêtres de jeu sont actives) :

* L'écoute d'entrée (`SetWindowsHookExW` en mode léger) surveille exclusivement les raccourcis configurés (`F1`-`F8`, `²`, boutons latéraux souris) lorsque le tableau de bord DTSync ou une fenêtre de jeu ouverte est active au premier plan, afin de basculer le focus Windows entre vos comptes. Aucune frappe n'est enregistrée, modifiée ou dupliquée sur plusieurs comptes, et tous les autres événements sont immédiatement relayés intacts via `CallNextHookEx`.
* Lorsque la fenêtre de Miroir complet de la tablette (`Miroir Appareil`) est au premier plan ou sous le curseur, les touches et boutons latéraux traversent directement vers Android sans interception.
* Une fois le focus posé sur le Compte 2, vous jouez manuellement ce personnage exactement comme lorsque vous faites `Alt+Tab` entre deux fenêtres Windows.
* La protection `Anti-Modifier Lock` libère simplement d'éventuelles touches `Ctrl`/`Alt`/`Shift` restées bloquées lors d'un changement rapide de fenêtre, sans jamais générer d'actions de jeu.

---

## 4. Architecture multi-comptes Android légitime

Pour afficher plusieurs comptes côte à côte sur un même moniteur PC depuis votre tablette ou téléphone :

1. **Profils rattachés Android natifs (recommandé, zéro altération) & isolation locale optionnelle** : DTSync privilégie le compte principal officiel (`User 0`) et les profils attachés natifs d'Android (profil professionnel *Island* / *Shelter*, Dual App constructeur), qui exécutent l'APK officiel du Play Store sans aucune modification. Un utilitaire optionnel de préparation locale d'emplacement isolé existe également à titre de repli pour les appareils dépourvus de profils multiples natifs : il ajuste localement l'identifiant d'application et signe l'APK localement (ce qui modifie la signature locale du paquet et peut relever des règles d'intégrité client des CGU : privilégiez les profils natifs dès que votre appareil les propose). Évitez le Second Espace complet qui masque les autres fenêtres.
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
