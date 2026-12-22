# Guide Complet A à Z : Maîtriser chaque fonction et option de DTSync

Ce manuel détaille **chaque écran, chaque onglet, chaque bouton et chaque réglage** de **DTSync** pour jouer à **DOFUS Touch** en multi-comptes sur PC depuis vos vrais appareils Android (USB et Wi-Fi).

> **Compatibilité :** PC **Windows 10 / 11 (64-bit)** + smartphone ou tablette **Android uniquement** *(les iPhone / iPad sous iOS ne sont pas compatibles avec ADB et `scrcpy`)*.

> Conformité Fair-Play : consultez [CGU Ankama & Conformité Technique](CGU_ANKAMA_ET_CONFORMITE.md). DTSync n'exécute aucun émulateur, aucun bot et aucune macro : **1 clic = 1 action humaine sur 1 compte**.

---

## Table des matières

1. [Vue générale des 5 zones de l'interface](#1-vue-générale-des-5-zones-de-linterface)
2. [Barre supérieure : boutons d'accès rapide et personnalisation](#2-barre-supérieure--boutons-daccès-rapide-et-personnalisation)
3. [Bandeau de télémétrie matérielle en direct](#3-bandeau-de-télémétrie-matérielle-en-direct)
4. [Configuration initiale USB (Guide USB & Test Live)](#4-configuration-initiale-usb-guide-usb--test-live)
5. [Connexion sans fil Wi-Fi (QR Code, Câble USB, Code 6 chiffres & Scanner LAN)](#5-connexion-sans-fil-wi-fi)
6. [Multi-Comptes 100 % Officiels (Profils Natifs Android & Multi-Appareils)](#6-multi-comptes-100--officiels-profils-natifs-android--multi-appareils)
7. [Colonne de gauche : gestion complète des appareils et comptes](#7-colonne-de-gauche--gestion-des-appareils-et-comptes)
8. [Colonne centrale : Équipes (Teams), agencement et barre Média](#8-colonne-centrale--équipes-teams-lancement-et-barre-média)
9. [Colonne de droite : ciblage d'appareil et profils personnalisés](#9-colonne-de-droite--ciblage-et-profils-personnalisés)
10. [Onglet 1 : Qualité (Codec H.264/H.265/AV1 & Fluidité FPS)](#10-onglet-qualité--codec-vidéo-et-profils-de-fluidité)
11. [Onglet 2 : Format (Résolution, Angle caméra, Mémorisation & Disposition)](#11-onglet-format--résolution-angle-de-caméra-et-fenêtres)
12. [Onglet 3 : Système (Capture, Orientation, Énergie, Audio, Diagnostic & Raccourcis)](#12-onglet-système--capture-orientation-énergie-audio-diagnostic-et-raccourcis)
13. [Onglet 4 : Almanax (Jour J, Prévisions 7j/30j & Team xN)](#13-onglet-almanax--offrandes-prévisions-7j30j-et-team-xn)
14. [Onglet 5 : Tâches (Planificateur journalier d'équipe)](#14-onglet-tâches--planificateur-journalier-déquipe)
15. [Pied de page : Journal d'activité interactif](#15-pied-de-page--journal-dactivité-interactif)
16. [Raccourcis clavier, souris gamer & FAQ dépannage](#16-raccourcis-clavier-souris-et-dépannage)

---

## 1. Vue générale des 5 zones de l'interface

![Dashboard Principal DTSync](images/01-dashboard-principal.png)

L'interface se divise en **5 blocs permanents** :
1. **En-tête + bandeau télémétrie (en haut)** : boutons système rapides (`100% CGU`, `Guide USB`, `Connecter via Wi-Fi`, `Dalle OFF` si actif, `Santé`, `Mini-HUD`, `?`, menu `Soutien`, 12 thèmes, langue) et capteurs matériels live.
2. **Colonne Appareils (à gauche)** : gestion individuelle de chaque téléphone/tablette branché, de ses comptes (`F1` à `F8`), des appareils Wi-Fi mémorisés et navigation `← Précédente` / `Suivante →`.
3. **Zone Équipe active (au centre)** : sélection et composition des groupes de jeu, filtres USB/Wi-Fi, boutons d'agencement, bouton principal **Lancer Tous les Comptes** et barre de capture d'écran/vidéo.
4. **Panneau Réglages & Compagnon (à droite)** : 5 onglets (`Qualité`, `Format`, `Système`, `Almanax`, `Tâches`).
5. **Journal d'activité (en bas)** : bandeau de suivi en direct, dépliable à la souris pour filtrer ou exporter les logs.

---

## 2. Barre supérieure : boutons d'accès rapide et personnalisation

| Élément | Rôle et fonctionnement détaillé |
| :--- | :--- |
| **Logo & Titre `DTSync`** | Identité de l'application (*Multi-Comptes*). |
| **`100% CGU`** | Ouvre la fenêtre **Charte Fair-Play & Conformité Ankama** expliquant le fonctionnement 100 % matériel réel et manuel (`1 clic = 1 action`). |
| **`Guide USB`** | Ouvre l'assistant USB avec **test automatique en temps réel**. Affiche un badge vert **`USB OK`** dès qu'un câble data avec débogage USB autorisé est détecté, ou ambre **`Autoriser`** si la tablette attend votre confirmation RSA à l'écran. |
| **`Connecter via Wi-Fi` / `Wi-Fi connecté`** | Ouvre la modale Wi-Fi complète (`QR Code`, `Câble USB 1 clic`, `Code à 6 chiffres`). Passe au vert (**`Wi-Fi connecté`**) dès qu'un appareil sans fil est actif. |
| **Menu `Soutien` (`Discord` & `Donate`)** | Regroupe le pseudo Discord de l'auteur (`jstastranger`, copié au clic) et le lien PayPal (`seinsi@live.fr`) dans un menu déroulant compact. |
| **`Mini-HUD`** | Réduit la fenêtre principale en mini-barre flottante compacte (`Mini-HUD`) affichant vos comptes ouverts (alias + pastille de classe), `Grille`, `Focus` et `Confort`. |
| **`?` (Raccourcis)** | Ouvre l'aide-mémoire des raccourcis clavier & souris actifs (également accessible par la touche `?` hors saisie). |
| **`vX.Y.Z`** *(si mise à jour)* | Apparaît discrètement uniquement lorsqu'une version plus récente est publiée sur GitHub Releases. |
| **`Dalle OFF`** *(si actif)* | Apparaît lorsque la dalle physique d'un appareil est coupée pour économiser la batterie/OLED ; un clic rallume immédiatement l'écran. |
| **`REC MM:SS`** *(si actif)* | N'apparaît que pendant un enregistrement vidéo `.mkv`. Affiche le chronomètre et stoppe la capture vidéo au clic. |
| **`Santé`** | Lance le **Diagnostic Santé & Matériel** en 1 clic : teste le câble/port USB, la version Android, le niveau de batterie, la température et l'état du serveur ADB. |
| **Menu Thèmes** | Bascule instantanément entre 12 thèmes : *Obsidian* (défaut), *Slate*, *Tactical*, *Nuit Ambre Doux*, *Amakna*, *Bonta*, *Brakmar*, *Pandala*, *Tokyo Night*, *Nord Frost*, *Catppuccin* et *Dracula*. |
| **`FR` / `EN` / `ES`** | Traduit l'interface en Français, Anglais ou Espagnol et mémorise votre choix. |

---

## 3. Bandeau de télémétrie matérielle en direct

Situé juste sous la barre de titre, il surveille en continu l'appareil sélectionné :

* **Nom de l'appareil actif** (ex. `Tablette Pro` + `+1` si d'autres appareils sont connectés).
* **`BAT`** : pourcentage de batterie actuel de l'appareil Android.
* **`TMP`** : température de la batterie en °C (vert/cyan en dessous de `40,5°C`, ambre au-delà pour prévenir toute surchauffe).
* **`CPU` / `GPU` / `RAM`** : charge processeur, charge graphique et mémoire libre disponible sur l'appareil Android.
* **`FPS`** : fréquence d'images **réelle et en direct** mesurée directement depuis la sortie `--print-fps` de `scrcpy` lorsqu'une session de jeu ou le Miroir tourne (`--` au repos). Cette lecture exploite uniquement la sortie console déjà générée localement par `scrcpy` et **n'ajoute aucune charge ni latence**.
* **`NET`** : débit vidéo actuel (ou état `Prêt`), type de liaison (`USB` ou `Wi-Fi`) et codec actif (`H.264`, `H.265` ou `AV1`).
* **`LAT`** : latence de réponse ADB en millisecondes (`ms`).

---

## 4. Configuration initiale USB (`Guide USB` & Test Live)

![Guide Débogage USB et Test Live](images/02-guide-usb-test.png)

### Étapes pas à pas sur Android
1. Ouvrez **Paramètres > À propos de l'appareil** (ou *À propos du téléphone*).
2. Appuyez **7 fois de suite sur Numéro de version** (ou *Version MIUI / HyperOS* sur Xiaomi) jusqu'au message confirmant l'activation des options développeur.
3. Revenez dans **Paramètres > Options pour les développeurs** et activez **Débogage USB**.
   * *Cas particulier Xiaomi / POCO / Redmi :* activez aussi **Débogage USB (Paramètres de sécurité)** dans la même page pour autoriser les clics clavier/souris et les profils.
4. Branchez un **câble USB avec fils de données** (évitez les câbles de charge simple) sur votre PC.
5. Déverrouillez votre tablette/téléphone et acceptez la fenêtre système **« Toujours autoriser depuis cet ordinateur »**.

### Options dans la fenêtre `Guide USB`
* **Bandeau de diagnostic live** : affiche en vert `Débogage USB activé et prêt` ou vous indique la cause exacte (`Autorisation RSA en attente`, `Câble hors-ligne`, `Non détecté`).
* **`Tester USB`** : relance immédiatement la détection.
* **`Voir tuto USB` / `Configurer un autre appareil (Tutoriel)`** : déplie les instructions détaillées par constructeur (**Samsung**, **Xiaomi**, **Google Pixel / Android Pur**, **Honor / Huawei**).
* **`Passer en Wi-Fi`** : raccourci direct vers l'onglet USB -> Wi-Fi sans fil.

---

## 5. Connexion sans fil Wi-Fi

Cliquez sur **`Connecter via Wi-Fi`** dans la barre supérieure :

![Connexion Wi-Fi QR Code et Appareils mémorisés](images/03-wifi-qr-et-usb.png)

### Méthode 1 : `1. QR Code (Le plus facile)` (Android 11+, sans câble)
1. Vérifiez que le PC et l'appareil Android sont sur le **même réseau Wi-Fi**.
2. Sur Android : **Paramètres > Options pour les développeurs > Débogage sans fil** (touchez le texte du menu pour l'ouvrir).
3. Touchez **« Associer l'appareil avec un code QR »** et scannez le QR Code affiché dans DTSync : l'appairage et la connexion s'effectuent automatiquement.
4. **`Régénérer QR`** : crée un nouveau code temporaire si le précédent a expiré (`120 s`).

### Méthode 2 : `2. Câble USB (1 clic)` + Scanner LAN
Recommandé sous Android 9/10 ou sur les box Wi-Fi qui filtrent le trafic mDNS :
1. Branchez le câble USB (le bandeau affiche `Débogage USB activé`).
2. Cliquez sur **`Activer le Wi-Fi maintenant (puis débrancher)`** : DTSync ouvre le port `5555` (`adb tcpip 5555`) et connecte l'IP locale de votre appareil.
3. Dès la confirmation verte, **débranchez votre câble USB**.
4. **Scanner réseau (`Scanner le réseau` / `IP USB`)** : balaye votre réseau local (mDNS et port `5555`) pour retrouver et remplir en 1 clic l'IP d'un appareil déjà actif en Wi-Fi (`Remplir IP` ou `Connecter`).
5. **`Couper le Wi-Fi`** *(affiché lorsqu'une session Wi-Fi est active)* : déconnecte proprement la liaison sans fil ADB.

### Méthode 3 : `3. Code à 6 chiffres`
Si l'appareil photo ne parvient pas à lire le QR Code :
1. Sur Android dans **Débogage sans fil**, touchez **« Associer l'appareil avec un code d'association »**.
2. Saisissez l'**Adresse IP**, le **Port d'appairage** et le **Code à 6 chiffres** dans DTSync.
3. Cliquez sur **`Appairer & Connecter`** *(ou **`Connexion Directe`** si votre appareil est déjà appairé et écoute sur le port ADB saisi)*.

### Section `Autres appareils enregistrés`
Liste vos appareils déjà appairés en Wi-Fi (dédoublonnés automatiquement même si l'IP DHCP change) avec deux actions :
* **`Connecter`** : rétablit la liaison Wi-Fi en 1 clic.
* **`Oublier`** : supprime définitivement l'entrée de la mémoire et coupe sa connexion Wi-Fi.

---

## 6. Multi-Comptes 100 % Officiels (Profils Natifs Android & Multi-Appareils)

Cliquez sur **`Guide`** (colonne de gauche) ou **`Guide comptes`** (au centre) pour ouvrir le **guide interactif en 5 onglets** directement dans DTSync :

![Guide Multi-Comptes 100 % Officiel](images/04-multi-comptes-oauth.png)

### Principe 100 % officiel : zéro modification d'APK

DTSync lance **exclusivement l'application officielle Google Play Store (`com.ankama.dofustouch`)**, intacte et sans aucune modification binaire ni re-signature. Chaque compte tourne dans son propre **profil Android rattaché** (visible simultanément avec le profil principal sur un affichage virtuel `scrcpy` dédié). Votre `Compte 1` principal (`User 0`) est strictement protégé en lecture seule.

Un appareil Android permet en général **2 à 3 comptes officiels** en parallèle selon sa marque (Profil Principal + Island / Profil Pro + Clone intégré / Dual App ou Dossier Sécurisé). Pour **4 comptes et plus**, il suffit de brancher un **2e téléphone ou tablette Android** (USB ou Wi-Fi).

> **Important (Second Espace) :** N'utilisez pas le *Second Espace* complet (utilisateur Android indépendant) : il remplace l'écran entier au lieu de s'ouvrir côte à côte avec votre compte principal.

---

### Étape 1 : Compte 1 sur le Profil Principal (`User 0`)

1. Installez **DOFUS Touch** depuis le **Google Play Store** sur votre appareil Android.
2. Connectez l'appareil en USB ou Wi-Fi à DTSync : votre `Compte 1` apparaît automatiquement comme **`Prêt`**.

---

### Étape 2 : Compte 2 avec Island / Profil Pro (recommandé sur toutes les marques)

**Island** (ou **Shelter**) active le **Profil Professionnel** natif d'Android : c'est la méthode la plus universelle et la plus fiable pour ajouter un 2e compte officiel Play Store.

1. Installez **Island** gratuitement depuis le **Google Play Store** sur votre appareil Android.
2. Ouvrez Island et acceptez la création du **Profil Professionnel (Work Profile)** Android natif.
3. Dans Island (onglet **Mainland**), sélectionnez **Google Play Store** (ou directement **DOFUS Touch** s'il est déjà installé) puis appuyez sur l'icône **Cloner dans Island**.
4. Ouvrez le **Play Store du Profil Pro** (icône avec une petite mallette) si nécessaire pour finaliser ou mettre à jour l'application officielle DOFUS Touch.
5. Revenez sur DTSync et cliquez sur **`Actualiser`** : le Profil Pro (souvent `User 10` ou `User 11`) est détecté automatiquement et prêt à être lancé côte à côte avec le Compte 1.

---

### Étape 3 : Compte 3 avec le Clone intégré / Dual App constructeur

De nombreux constructeurs Android intègrent nativement un **profil clone rattaché** qui peut cohabiter avec le Profil Principal et Island / Profil Pro (soit **3 comptes 100 % officiels** sur un même appareil) :

* **Xiaomi / Redmi / POCO (MIUI / HyperOS)** : *Paramètres > Applications > Applications clonées (Dual Apps)* > activez **DOFUS Touch**. *(Pensez aussi à activer « Débogage USB (Paramètres de sécurité) » dans les options développeur.)*
* **OnePlus / OPPO / Realme (OxygenOS / ColorOS)** : *Paramètres > Applications > Cloneur d'applications (App Cloner)* > activez **DOFUS Touch**.
* **Honor / Huawei (MagicOS)** : *Paramètres > Applications > App Twin (Application jumelle)* > activez **DOFUS Touch** *(si proposé par votre version système)*.
* **Samsung (One UI)** : si votre modèle propose un profil clone rattaché ou le *Dossier Sécurisé* (voir ci-dessous), DTSync détecte automatiquement chaque profil officiel installé.

Après activation, cliquez simplement sur **`Actualiser`** dans DTSync : le nouveau profil apparaît aussitôt dans la liste des comptes.

---

### Option Samsung : Dossier Sécurisé (`User 150`)

Sur les téléphones et tablettes **Samsung Galaxy** équipés de **Knox**, le **Dossier Sécurisé** crée un profil isolé natif (`User 150`) capable d'héberger une installation officielle Play Store de DOFUS Touch :

1. Ouvrez **Paramètres > Sécurité et confidentialité > Autres paramètres de sécurité > Dossier Sécurisé** et terminez sa configuration.
2. Dans le Dossier Sécurisé, ouvrez le **Play Store** interne et installez **DOFUS Touch** officiellement.
3. **Déverrouillage après redémarrage obligatoire :** à chaque redémarrage de votre appareil Samsung, vous devez **ouvrir et déverrouiller le Dossier Sécurisé une première fois** sur la tablette/téléphone afin qu'Android déchiffre le profil `User 150` et le rende accessible via ADB.
4. **Note importante sur Knox (`FLAG_SECURE`) :** selon la version de One UI et la politique de sécurité Knox de votre appareil, Android peut protéger l'affichage vidéo du Dossier Sécurisé par `FLAG_SECURE` (provoquant un écran noir dans `scrcpy`). Si votre appareil Samsung bloque la capture vidéo du Dossier Sécurisé, privilégiez **Island / Profil Pro** pour votre 2e compte.

---

### Étape 4 : Jouer à 4 comptes et plus (2e appareil Android)

Comme Android limite les profils rattachés à **un profil de chaque type par appareil** (typiquement 2 à 3 comptes officiels sur un même téléphone ou tablette), la solution la plus propre et la plus fluide pour jouer à **4, 6 ou 8 comptes officiels** consiste à brancher un **2e appareil Android** (ancien téléphone ou seconde tablette) :

1. Activez le **Débogage USB** sur le 2e appareil et connectez-le en **USB** ou en **Wi-Fi** dans DTSync.
2. Tous les comptes officiels des deux appareils s'affichent dans le même tableau de bord, partagent vos **Équipes (Teams)**, votre disposition **Grille / Focus**, vos raccourcis **`F1`-`F8`** et vos boutons latéraux de souris.
3. Bonus matériel : répartir 4 comptes sur 2 appareils réduit nettement la chauffe batterie et stabilise les **60 FPS** en donjon.

---

## 7. Colonne de gauche : gestion des appareils et comptes

### Barre d'outils supérieure
* **Compteur `X/Y`** : nombre de comptes prêts sur le nombre total d'emplacements disponibles.
* **`Guide`** : ouvre le guide Multi-Comptes.
* **`Auto : ON / OFF`** : active ou désactive la reconnexion automatique au démarrage pour les appareils Wi-Fi mémorisés.
* **`Actualiser`** : force une re-détection immédiate des appareils et comptes via ADB.
* **`Déco Tout`** : ferme toutes les sessions ouvertes et déconnecte les appareils actifs sans supprimer les favoris.

### Carte d'appareil connecté (ex. `Tablette Pro`)
* **En-tête** : voyant d'état (vert = actif, ambre = en pause), nom cliquable pour renommer avec icône crayon, bouton **Supprimer (icône corbeille)** et flèche **Réduire/Déplier (`▾` / `▸`)**.
  * *Que fait le bouton corbeille de l'appareil ?* Ouvre une confirmation `#remove-device-modal` : ferme ses fenêtres ouvertes, coupe son Wi-Fi ADB si actif, efface son entrée dans `Appareils Wi-Fi mémorisés`, supprime son nom personnalisé et nettoie ses références dans les équipes. *(Si un câble USB reste branché, l'appareil reste masqué jusqu'au débranchement/rebranchement du câble.)*
* **Ligne santé** : type de lien (`USB 3.0`, `USB 2.0`, `Wi-Fi ADB` ou `En pause`), batterie `%`, température `°C` et latence `ms`.
* **Boutons d'action de l'appareil** :
  * **`Lancer tous`** : ouvre simultanément tous les comptes prêts de cet appareil.
  * **`Grille 1-Clic`** : lance tous les comptes prêts de l'appareil puis range leurs fenêtres en grille.
  * **`Miroir`** : affiche l'écran Android principal de cet appareil sur PC (passe au rouge quand actif).
  * **`Auto`** : active/désactive l'auto-connexion Wi-Fi spécifiquement pour cet appareil.
  * **`Déco` / `Réactiver`** : met l'appareil en pause ou coupe son Wi-Fi temporairement sans l'effacer.

### Cartes comptes (profils Android officiels détectés)
* **Badge raccourci (`F1` à `F8`)** : montre la touche de focus assignée à l'emplacement.
* **Nom cliquable + crayon** : renommez chaque compte avec le pseudo de votre personnage (mémorisé automatiquement).
* **Glisser-déposer & flèches `↑` / `↓`** : réordonnez vos comptes par glisser-déposer ou directement au clavier/clic via les flèches `↑` / `↓` selon votre **ordre d'initiative** en combat !
* **Pastille & Sélecteur 15 classes** : cliquez sur le badge de classe à côté du nom d'un compte pour ouvrir le sélecteur rapide des **15 classes DOFUS Touch** (affiché ensuite dans la barre latérale, l'équipe active et les Tâches du jour).
* **Boutons selon l'état** :
  * *Si `Prêt`* : **`▶ Lancer`**.
  * *Si `En jeu`* : **`Afficher`** (ramène la fenêtre au premier plan), **icône appareil photo** (capture PNG de ce slot), **icône rechargement** (relance proprement le compte), **icône stop** (ferme ce compte).
  * *Si `À installer` / `Non installé`* : **`Play Store`** (ouvre la fiche officielle Google Play Store dans le profil) ou **`Guide`** pour configurer un profil Android officiel additionnel.

### Bas de colonne
* **`Appareils Wi-Fi mémorisés`** : affiche les tablettes enregistrées avec leur nom, leur `IP:Port`, un bouton **`Connecter`** et un bouton **corbeille** pour les oublier.
* **`← Précédente` / `Suivante →`** : fait défiler les fenêtres de jeu ouvertes dans l'ordre d'initiative.

---

## 8. Colonne centrale : Équipes (Teams), lancement et barre Média

### En-tête `Équipe active` & Presets
* **`Flotte Complète`** : regroupe automatiquement tous les comptes prêts de tous les appareils connectés.
* **`+ Nouvelle Team`** : ouvre le créateur d'équipe personnalisée (nom, icône, sélection individuelle des comptes sur un ou plusieurs appareils USB/Wi-Fi).
* **Mémo rapide de Team** : note libre enregistrée automatiquement pour chaque équipe (Zaap, donjon, rappel d'équipement).
* **`Modifier` / `Supprimer`** *(sur une Team personnalisée)* : ajuste ou supprime le preset de groupe sans toucher aux applications sur Android.
* **`Guide comptes`** : raccourci vers le guide interactif Multi-Comptes (5 onglets) pour configurer vos profils Android officiels.

### Barre de filtre & agencement rapide
* **`Tous les appareils (N)`** ou **boutons par appareil** : filtre les cartes affichées au centre sans déconnecter le reste.
* **`Grille`** : aligne toutes les fenêtres ouvertes en mosaïque sans chevauchement sur l'écran Windows.
* **`Focus`** : place le compte actif en grand à **72 %** de la largeur et empile les comptes secondaires en vignettes sur le côté.

### Checklist des comptes
Chaque ligne permet de cocher/décrocher rapidement un compte de la Team active, affiche sa touche `F1`-`F4`, son type de profil, son état (`Prêt`, `En jeu`, `À activer`) et un bouton individuel **`Lancer` / `Afficher`**, ainsi qu'un bouton **`Miroir`** par appareil.

### Panneau d'action principal (en bas au centre)
* **`▶ Lancer Tous les Comptes`** *(ou nom de la Team active)* : lance tous les comptes cochés sur des ports `scrcpy` locaux isolés.
* **`Relancer Team`** : redémarre tous les comptes de la Team active.
* **`Fermer Team`** : ferme toutes les fenêtres de la Team active.
* **`Miroir`** : active/coupe le miroir de l'appareil ciblé.
* **Barre Média** :
  * **`Capture`** : prend une capture d'écran PNG sans bordure Windows (au premier clic, demande le dossier de sauvegarde et le mémorise).
  * **`Enregistrer` / `Arrêter`** : enregistre une vidéo `.mkv` de l'écran Android.
  * **Bouton Dossier (`...\Captures`)** : ouvre le dossier de sauvegarde directement dans l'Explorateur Windows.
  * **`Changer dossier`** : sélectionne un nouveau dossier de destination.

---

## 9. Colonne de droite : ciblage et profils personnalisés

En haut de la colonne de droite se trouvent deux contrôles transversaux :
* **Appareil ciblé + case `Tous`** : quand **`Tous`** est coché, vos réglages vidéo (`Qualité`, `Format`, `Angle caméra`) s'appliquent à tous vos appareils en même temps ; décochez pour régler un appareil individuellement (utile si vous combinez une tablette 2K en USB et une tablette d'appoint en Wi-Fi 720p).
* **`Profils : Choisir...` + `Sauver` + `Appliquer`** *(+ supprimer)* : enregistrez vos propres combinaisons (`Codec + Fluidité + Format`) sous un nom personnalisé (ex. *Donjon 4 Comptes*) pour les recharger en un clic.

---

## 10. Onglet Qualité : Codec vidéo et profils de fluidité

Visible par défaut à droite sur [01-dashboard-principal.png](images/01-dashboard-principal.png) :

### Codec Vidéo & Profil auto USB / Wi-Fi
* **`Profil auto USB / Wi-Fi`** *(option recommandée)* : sélectionne automatiquement **H.264** en filaire USB et **H.265 + IDR 1s** sur Wi-Fi.
* **`H.264 (AVC) - Latence Zéro (Recommandé)`** : décodage matériel le plus rapide et universel sur PC/tablette. Recommandé en PvP ou combats rapides.
* **`H.265 (HEVC) - Haute Compression`** : réduit fortement le débit Wi-Fi/USB à qualité égale (utile si votre Wi-Fi est chargé ou avec 4+ comptes, requiert un GPU compatible).
* **`AV1`** : compression maximale sur les appareils Android et GPU PC compatibles (repli automatique sur H.264 si l'encodeur matériel manque).

### Profils de Fluidité
* **`Mode Éco`** : `30 FPS` (`3` à `6 Mbps`), chauffe minimale, autonomie maximale.
* **`Équilibré`** : `45 FPS` (`4` à `8 Mbps`), très fluide pour du PvM détendu.
* **`Performance`** : `60 FPS` (`6` à `12 Mbps`), fluidité parfaite sans latence.
* **`120 FPS`** : `120 FPS` (`8` à `16 Mbps`), exploitant les écrans PC 120Hz/144Hz et tablettes hautes performances.

---

## 11. Onglet Format : Résolution, Angle de caméra et Fenêtres

![Onglet Format, Angle d'affichage et Disposition](images/05-onglet-format-raccourcis.png)

### Format & Résolution
* **`Tablette 2K`** (`2960x1848 net`) : finesse d'affichage maximale (recommandé sur grand moniteur 1440p/4K).
* **`Tablette 1080p`** : Full HD 16:9 / 16:10 équilibré.
* **`Format 900p`** : idéal en multi-comptes (4 à 8 comptes) pour alléger le GPU de la tablette.
* **`Compact 720p`** : mode ultra-léger pour PC modeste ou Wi-Fi lent.

### Angle d'Affichage En Jeu
* **`Éloigné` (*Grand angle*)** : ajuste la fenêtre et le ratio d'aspect virtuel pour maximiser le champ de vision et supprimer les bandes noires inutiles.
* **`Standard` (*Équilibré*)** : ratio naturel équilibré.
* **`Rapproché` (*Gros plan*)** : remplit la fenêtre au maximum.

### Disposition des fenêtres
* **`Mémoriser taille & position`** : sauvegarde en continu l'emplacement exact de chaque fenêtre de jeu Windows (par appareil et compte) et le restaure automatiquement à l'ouverture suivante.
* **`Agrandir automatiquement`** : maximise ou ajuste automatiquement la fenêtre à l'écran lors de son ouverture.
* **`Grille auto au lancement`** : range automatiquement les fenêtres en grille dès qu'un lancement multi-comptes ou d'équipe est terminé.
* **`Grille`** / **`Focus`** : réorganise immédiatement toutes les fenêtres ouvertes selon le mode choisi.
* **`Réinit.`** : remet à zéro toutes les positions et tailles mémorisées.
* **`Bordures actives Win11`** : sous Windows 11, entoure d'une bordure colorée la fenêtre active selon sa classe (sans effet sur Windows 10).
* **`Miroir Pro & Contrôles`** : verrouille l'orientation du mode Miroir (`@90°`, `@180°`, `@270°`), recadre une zone (`W:H:X:Y`) et active la manette **UHID**.

---

## 12. Onglet Système : Capture, Orientation, Énergie, Audio, Diagnostic et Raccourcis

![Onglet Système, Capture Vidéo et Réglages](images/06-onglet-systeme-capture.png)

### Capture & Vidéo
* Raccourcis directs **`Choisir dossier`**, **`Ouvrir`**, **`Capture PNG`**, **`Copier PNG`** (`Ctrl+Shift+S`), **`PiP`** (`Ctrl+Shift+P`) et **`Enregistrer`** (`.mkv`).

### Écran & Orientation
* **`Rotation automatique`** *(interrupteur)* : active ou verrouille la rotation automatique Android.
* **`Paysage (16:9)`** / **`Portrait (9:16)`** : force immédiatement l'orientation souhaitée.

### Énergie, Protection & Audio
* **`Confort Session`** *(1 clic)* : active simultanément l'extinction d'écran (`Alt+O`), la **Limite Charge 80%** et l'**Éco arrière-plan** pour optimiser une longue session.
* **`Éteindre dalle tablette (Alt+O)`** : coupe l'écran physique de la tablette tout en continuant d'afficher et contrôler vos comptes sur PC. Évite le burn-in AMOLED/LCD et divise la chauffe et la consommation batterie.
* **`Limite Charge 80%`** *(Samsung)* : plafonne la charge à 80 % lorsque l'appareil est branché sur câble USB ou chargeur secteur *(sans effet en Wi-Fi sur batterie ; le vrai bypass matériel CPU « Pause USB PD » Samsung requiert en plus un chargeur rapide USB-PD PPS)*.
* **`Clavier physique UHID`** : transmet vos touches PC nativement en tant que clavier matériel Android (`--keyboard=uhid`), évitant que le clavier tactile virtuel n'apparaisse à l'écran en jeu.
* **`Éco arrière-plan`** : réduit l'effort graphique/CPU sur les fenêtres inactives.
* **`Réduire dans le Systray`** : lorsque cette option est active, fermer la fenêtre (`X`) réduit DTSync près de l'horloge Windows (clic droit sur l'icône pour restaurer, basculer le Mini-HUD ou quitter).
* **`Protéger le jeu si scrcpy ferme`** : en multi-comptes, empêche Android de fermer la session virtuelle si une fenêtre `scrcpy` est fermée par erreur (`--no-vd-destroy-content`).
* **`Couper le son tablette`** : coupe le volume local sur la tablette.
* **`Focus Audio Intelligent`** : transfère l'audio Android vers le PC et baisse automatiquement le volume Windows des fenêtres inactives (`12 %` ou `Muet`) pour n'entendre que le compte actif (option **Dupliquer son sur tablette** disponible en mode Miroir).
* **`Miroir Appareil`** : ouvre/ferme le miroir complet de l'appareil principal.
* **`Bouton Power`** : simule un appui court sur le bouton d'alimentation Android (`Allumer / Veille`).

### Diagnostic & Sauvegarde
* **`Diagnostic 1-clic`** : lance l'analyse matérielle complète.
* **`Tuto Débogage USB`** : rouvre l'assistant USB.
* **`Vider le Cache`** : nettoie le cache temporaire applicatif.
* **`Redétecter USB`** : relance le scan des périphériques USB/souris connectés.
* **`Exporter Config` / `Importer Config`** : sauvegarde ou restaure toutes vos préférences (Teams, raccourcis, positions, profils) dans un fichier `.json`.

### Accès Direct Comptes (Raccourcis clavier)
* **`Défilement Comptes`** (par défaut **`²`** pour suivant, **`Shift+²`** pour précédent) : cliquez sur le bouton pour définir n'importe quelle autre touche (`Échap` pour annuler).
* **`C1` .. `C8`** (par défaut **`F1`** à **`F8`**) : cliquez sur une case pour réassigner le raccourci direct d'un emplacement sur une ou plusieurs tablettes.

---

## 13. Onglet Almanax : Offrandes, prévisions 7j/30j et Team xN

![Onglet Almanax Jour J et Prévisions 7 Jours](images/07-onglet-almanax.png)

* **Basculer `1 Perso` / `Team xN`** : ajuste automatiquement les quantités affichées selon le nombre de comptes de votre Team active (`x1` ou `Team xN`) pour acheter vos ressources d'avance en HDV sans calcul mental.
* **Vue `7j` / `30j` + Filtres** : affichez de **7 à 30 jours** d'avance avec recherche textuelle et filtres par bonus (`XP+`, `Craft+`, `Drop+`, `Éco+`) ou métier.
* **Bouton `Copier 7j` / `Copier 30j` & `✓ Fait`** : copie en 1 clic la liste de courses de la plage active (`7` ou `30` jours) dans votre presse-papiers et valide l'Almanax pour toute votre équipe dans l'onglet Tâches.
* **Offrande d'aujourd'hui + prévisions** : icône officielle, nom du Méryde, ressource + quantité et bonus du jour.
* **Fiche détaillée au clic** : cliquez sur n'importe quel jour pour lire le nom exact de la quête, la description complète du bonus et l'histoire du Méryde.
* **`Ouvrir volet`** : ouvre le grand panneau latéral coulissant Almanax.
* **`Actualiser`** : force le rafraîchissement des données.

---

## 14. Onglet Tâches : Planificateur journalier d'équipe

![Onglet Tâches Quotidiennes et Journal d'activité](images/08-onglet-taches-et-journal.png)

* **Grille équipe `C1`..`CN`** : affiche une colonne par compte prêt (avec le pseudo personnalisé en infobulle au survol).
* **Tâches incluses par défaut** : **Almanax**, **Dopeuls**, **Kolizéum / Quêtes Journa**.
* **Personnalisation libre** : ajoutez vos propres quêtes/donjons du jour via le champ en bas, supprimez les tâches ajoutées, ou cliquez sur **`Réinitialiser`**.
* **Remise à zéro quotidienne** : toutes les coches se réinitialisent automatiquement à chaque nouveau jour calendaire.

---

## 15. Pied de page : Journal d'activité interactif

Visible tout en bas sur [08-onglet-taches-et-journal.png](images/08-onglet-taches-et-journal.png) :

* **Barre réduite** : affiche toujours en direct le dernier événement lisible en français.
* **Tiroir dépliable & redimensionnable** : cliquez sur la barre pour ouvrir/fermer le journal complet et tirez la poignée supérieure pour ajuster sa hauteur.
* **Filtres** : **`Tous`**, **`Système`**, **`Jeu`** *(dont les tags `INITIATIVE`)*, **`Alertes`**.
* **Recherche `Filtrer...`** : filtre instantané par mot-clé.
* **`Technique`** : affiche ou masque les événements internes détaillés (traces ADB et système).
* **`Copier` / `.log`** : copie les logs dans le presse-papiers ou exporte un fichier `.log`.
* **`Vider`** : efface l'affichage courant.

---

## 16. Raccourcis clavier, souris et dépannage

### Raccourcis principaux
| Touche / Action | Effet |
| :--- | :--- |
| **`F1` à `F8`** *(personnalisable)* | Met le focus instantanément sur le Compte 1 à 8 |
| **`²` / `Shift+²`** *(personnalisable)* | Passe à la fenêtre de jeu suivante / précédente |
| **Boutons latéraux Souris (4 / 5)** | Passe au compte précédent / suivant lorsque les fenêtres sont actives |
| **`Alt+O`** | Coupe/gère la dalle écran physique de la tablette (selon mode `scrcpy`) |

### Questions fréquentes
* **Le PC ne détecte pas la tablette en USB :** ouvrez **`Guide USB`**. Si le statut indique *Autoriser*, déverrouillez votre tablette et acceptez l'empreinte RSA. Si le statut indique *Non détecté*, testez un autre câble USB certifié transfert de données.
* **L'écran Miroir ou un compte secondaire reste noir :** sur Samsung, vérifiez si le jeu est dans le *Dossier Sécurisé* (Knox peut appliquer `FLAG_SECURE` et bloquer la capture vidéo, ou demander un déverrouillage après redémarrage). Privilégiez le profil professionnel (**Island / Profil Pro**) ou le **Clone intégré / Dual App** constructeur.
* **`FPS --` reste affiché :** normal tant qu'aucune fenêtre de jeu ou Miroir ne diffuse d'image vidéo active.
* **Des touches (`Ctrl`, `Alt`, `Shift`) semblent rester coincées après un Alt+Tab :** un simple appui sur la touche concernée ou un clic dans la fenêtre cible resynchronise immédiatement l'état clavier (DTSync n'injecte jamais de frappe clavier synthétique lors des basculements).
