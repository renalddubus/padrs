# Plan : clone Rust de dustyPad pour Windows

Dec 8, 2026 · @Renald

## Objectif et périmètre

On construit **Padrs** (nom de travail) : un serveur Rust pour Windows 10 et 11 qui transforme un iPad 2 sous iOS 9.3.5 en macropad et en tableau de widgets, sur le même principe que [dustyPad](https://dustypad.com/fr/), qui n'existe aujourd'hui que pour macOS (une version Windows est annoncée « bientôt », avec liste d'attente).

- **Repris :** le fonctionnement de dustyPad. La tablette n'a besoin que de Safari, tout passe par le Wi-Fi local, l'appairage se fait par code à 6 chiffres, sans compte, sans cloud et sans télémétrie. On garde aussi les mêmes familles d'actions et de widgets, les pages et les thèmes.
- **Pas repris :** le nom, le logo, les icônes et le visuel des thèmes de dustyPad. Les thèmes de Padrs sont dessinés de zéro, et les icônes viennent d'une bibliothèque libre.
- **Pas de version Pro :** comme c'est un projet personnel, toutes les fonctionnalités sont incluses, sans licence ni période d'essai.
- **Cible client :** d'abord le Safari de l'iPad 2. Tout ce qui marche dessus marchera aussi sur une tablette Android ou un navigateur récent.

## Inventaire des fonctionnalités et équivalents Windows

Presque tout ce que fait dustyPad a un équivalent direct sous Windows. Trois fonctions reposent sur des API non documentées : la sortie audio, le mode Concentration et la batterie des accessoires Bluetooth. La difficulté est estimée de 1 (facile) à 3 (délicat).

| Fonctionnalité | Comment le faire sous Windows | Difficulté |
| --- | --- | --- |
| Lecture/pause, suivant, précédent | Touches multimédia simulées avec `SendInput` | 1 |
| Volume +/−, curseur de volume | Core Audio, `IAudioEndpointVolume` sur la sortie par défaut | 1 |
| Couper le micro, curseur du niveau micro | `IAudioEndpointVolume` sur l'entrée par défaut | 1 |
| Ouvrir une appli, un fichier ou une URL | `ShellExecuteW` (crate `open`) | 1 |
| Mode sombre | Clés `AppsUseLightTheme` et `SystemUsesLightTheme` dans le registre, puis diffusion de `WM_SETTINGCHANGE` | 1 |
| Empêcher la mise en veille | `SetThreadExecutionState` | 1 |
| Verrouiller la session | `LockWorkStation` | 1 |
| Capture d'écran | Raccourci Win+Maj+S, ou capture directe avec le crate `xcap` | 1 |
| N'importe quel raccourci clavier, saisie de texte | `SendInput` (crate `enigo`) | 1 |
| Macros (l'équivalent des Raccourcis Apple) | Lancer une commande, un script PowerShell ou un flux Power Automate | 2 |
| Bibliothèque de raccourcis Zoom, Meet, Teams, Slack… | Préréglages de combinaisons de touches, stockés en JSON | 1 |
| Changer de sortie audio | Interface COM `IPolicyConfig`, non documentée | 3 |
| Mode Concentration (Ne pas déranger) | Pas d'API publique : à étudier | 3 |
| Éteindre, redémarrer, mettre en veille | `InitiateShutdownW`, `SetSuspendState` | 1 |
| Éteindre l'écran | `WM_SYSCOMMAND` avec `SC_MONITORPOWER` | 1 |
| Horloge, horloge mondiale, minuteur, Pomodoro | Calculés côté tablette, sans serveur | 1 |
| Météo | API Open-Meteo, gratuite et sans clé | 1 |
| Lecture en cours, position du morceau, lecteur de musique | WinRT `GlobalSystemMediaTransportControlsSessionManager` : titre, artiste, pochette, position, saut | 2 |
| VU-mètre | `IAudioMeterInformation::GetPeakValue` | 2 |
| Stats système : processeur, réseau | Crate `sysinfo` | 1 |
| Batterie des accessoires (écouteurs Bluetooth) | Propriétés Bluetooth via WinRT ou SetupAPI, selon l'appareil | 3 |
| Diaporama photo | Le serveur sert les images d'un dossier choisi | 1 |
| Pages, dossiers imbriqués, barre de retour | Arbre de pages dans la configuration, navigation côté client | 1 |
| Thèmes (2 de base + thème personnalisé) | Une feuille CSS par thème, couleurs du thème perso dans la configuration | 1 |
| Icônes, emoji, icônes des applis, images perso | Bibliothèque libre (Tabler Icons, licence MIT), emoji natifs d'iOS, extraction de l'icône des `.exe` en PNG, images envoyées par l'utilisateur | 2 |
| Appairage par code à 6 chiffres | Voir la section Sécurité | 2 |

## Architecture

Un seul exécutable, `padrs.exe`, fait tout le travail côté PC ; la tablette ne fait qu'afficher une page web et envoyer des appuis.

&#91;embedded content: architecture · tablette, serveur et modules Windows\]

Le moteur d'actions et la configuration restent sur le PC, hors de portée de la tablette. Seule la météo sort sur Internet, vers Open-Meteo.

## Crates Rust

Le cœur tient en quatre crates : `tokio` et `axum` pour le serveur, `windows` pour toutes les API système, `tray-icon` pour l'icône de la zone de notification. Les autres couvrent des besoins précis.

| Besoin | Crate | Remarque |
| --- | --- | --- |
| Runtime asynchrone | `tokio` |  |
| Serveur HTTP et WebSocket | `axum` (fonction `ws`) | Le WebSocket standard est géré par Safari depuis iOS 6 |
| Fichiers du client intégrés au `.exe` | `rust-embed` | Un seul exécutable à distribuer |
| API Windows (Win32 et WinRT) | `windows` | Audio, médias, alimentation, registre, écran |
| Icône de la zone de notification | `tray-icon` | Boucle de messages Win32 sur le fil principal. Un clic sur l'icône ouvre la fenêtre du menu ci-dessous ; `muda` ne sert qu'au menu natif de secours (« Quitter ») |
| Fenêtre du menu (code, QR, appareils, options) | `tao`, `wry` | Fenêtre sans bordure ancrée au-dessus de l'icône, qui affiche une page HTML (WebView2) fidèle à l'aperçu. Les menus natifs ne peuvent pas dessiner le code, la barre de décompte ni le QR code. Repli : `egui` |
| Annonce `padrs.local` sur le réseau | `mdns-sd` | Voir les risques |
| Clavier simulé | `enigo` | Ou `SendInput` en direct via `windows` |
| Stats système | `sysinfo` |  |
| Capture d'écran | `xcap` |  |
| Ouvrir appli ou URL | `open` |  |
| Météo | `reqwest` (avec `rustls`) | Vers Open-Meteo |
| Configuration | `serde`, `serde_json`, `directories` | Fichier dans `%APPDATA%\Padrs` |
| Conversion d'icônes et d'images | `image` | Icônes `.exe` en PNG, miniatures du diaporama |
| QR code de connexion | `qrcode` | Affiché dans le menu, au cas où `padrs.local` ne résout pas |
| Démarrage avec Windows | `auto-launch` | Option du menu |
| Une seule instance | `single-instance` |  |
| Journaux | `tracing`, `tracing-appender` |  |
| Installateur | `cargo-wix` (MSI) | Ou un simple `.exe` portable |

## Contraintes du client sur iOS 9

Le client doit être écrit pour le Safari d'iOS 9.3 : du JavaScript ES5, du HTTP simple et une page légère. Tout le reste en découle.

- **JavaScript ES5 uniquement :** pas de fonctions fléchées, de classes, de `let`, de gabarits de chaînes ni de modules. Le plus simple est d'écrire en TypeScript compilé vers ES5, en un seul fichier.
- **Pas de `fetch` :** les quelques appels HTTP passent par `XMLHttpRequest`. Le reste passe par le WebSocket.
- **CSS prudent :** Flexbox oui, CSS Grid non. Animations limitées à `transform` et `opacity` pour rester fluide.
- **Réactivité au toucher :** déclencher les boutons sur `touchstart` et `touchend` plutôt que sur `click`, pour éviter tout délai.
- **Plein écran :** la balise `apple-mobile-web-app-capable` permet d'ajouter la page à l'écran d'accueil et de l'ouvrir sans la barre de Safari.
- **Mémoire (512 Mo) :** pages légères, icônes en SVG ou en petits PNG, photos du diaporama redimensionnées par le serveur avant l'envoi.
- **Reconnexion automatique :** iOS coupe le WebSocket quand l'écran se met en veille. Le client se reconnecte seul et redemande l'état complet.
- **Veille de l'iPad :** une page web ne peut pas empêcher la veille. On règle Verrouillage automatique sur Jamais et on laisse l'iPad branché.
- **HTTP sans chiffrement :** sur le réseau local, c'est le choix réaliste, car un certificat auto-signé est pénible à faire accepter sur iOS 9. L'appairage limite qui peut envoyer des actions.

## Sécurité et appairage

La règle de base : la tablette envoie seulement l'identifiant d'un bouton, jamais une commande. Le serveur n'exécute que les actions écrites dans sa propre configuration. Même un appareil appairé à tort ne peut donc pas lancer une commande arbitraire.

1. Le serveur affiche un code à 6 chiffres dans le menu de la zone de notification. Le code sert une seule fois et change toutes les 5 minutes.
2. La tablette envoie ce code par le WebSocket. Si le code est bon, le serveur crée un jeton aléatoire de 32 octets et le renvoie.
3. La tablette garde ce jeton dans `localStorage` et le présente en premier message à chaque connexion. Sans jeton valide, seul l'appairage est accepté.
4. Le serveur stocke uniquement une empreinte SHA-256 du jeton, avec un nom d'appareil. Le menu permet de voir et de révoquer chaque appareil.

Protections en plus :

- 5 essais de code par minute au maximum, puis blocage de l'adresse IP pendant 5 minutes.
- Le serveur n'écoute que sur les interfaces du réseau privé. La règle du pare-feu Windows est limitée au profil Privé.
- L'éditeur de configuration n'est accessible que depuis le PC lui-même (`127.0.0.1`), jamais depuis la tablette.
- Limite connue : en HTTP simple, quelqu'un qui écoute le Wi-Fi peut lire le jeton. C'est acceptable sur un réseau domestique, pas sur un Wi-Fi public.

## Structure du projet et configuration

Le projet est un workspace Cargo. Tout ce qui touche à Windows est isolé dans un seul crate, ce qui permettra plus tard d'ajouter Linux ou macOS sans toucher au reste.

```
padrs/
  Cargo.toml            workspace
  crates/
    padrs-core/         modèle de config, types d'actions et de widgets, protocole
    padrs-win/          actions et sources de widgets Windows (crate windows)
    padrs-server/       axum, WebSocket, appairage, mDNS, fichiers du client
    padrs-app/          main.rs, zone de notification, démarrage auto -> padrs.exe
  client/               TypeScript compilé en ES5, index.html, thèmes CSS, icônes
  editor/               éditeur de config pour navigateur récent, servi sur 127.0.0.1
```

La configuration est un fichier JSON dans `%APPDATA%\Padrs\config.json`. Une page contient une grille de cases ; chaque case est un bouton, un dossier ou un widget.

```json
{
  "theme": "points",
  "grid": { "cols": 5, "rows": 3 },
  "pages": {
    "home": {
      "name": "Accueil",
      "cells": [
        { "pos": [0, 0], "type": "button", "icon": "tabler:player-play",
          "action": { "kind": "media", "key": "play_pause" } },
        { "pos": [1, 0], "type": "button", "icon": "tabler:microphone-off",
          "action": { "kind": "mic_mute_toggle" } },
        { "pos": [2, 0], "type": "folder", "icon": "tabler:video", "page": "visio" },
        { "pos": [3, 0], "size": [2, 1], "type": "widget", "widget": "now_playing" },
        { "pos": [0, 1], "type": "button", "label": "Terminal",
          "action": { "kind": "keys", "combo": "ctrl+alt+t" } }
      ]
    },
    "visio": { "name": "Visio", "parent": "home", "cells": [] }
  }
}
```

Le protocole WebSocket échange des messages JSON courts :

- tablette vers PC : `auth`, `pair`, `press` (identifiant de case), `slider` (case + valeur), `get_state` ;
- PC vers tablette : `config` (pages et thème), `state` (valeurs des widgets), `toast` (retour d'action, erreur).

Le serveur ne pousse les valeurs d'un widget que s'il est affiché sur la page ouverte. Ça économise le processeur du PC et la batterie de l'iPad.

## Feuille de route

Le MVP s'arrête à l'étape 3 : à ce stade, l'iPad 2 est un macropad utilisable et sûr. Les étapes 4 à 7 mènent à la parité avec dustyPad. Chaque étape a un critère de fin vérifiable sur l'iPad 2.

1. **Squelette.** Workspace Cargo, serveur `axum` qui sert le client et ouvre le WebSocket, icône dans la zone de notification avec « Quitter », lecture de `config.json`.
   - Fini quand l'iPad 2 affiche la grille décrite dans la config.
2. **Actions de base.** Touches multimédia, volume, micro, ouverture d'applis et d'URL, raccourcis clavier, saisie de texte, verrouillage, anti-veille, mode sombre, capture d'écran.
   - Fini quand chaque bouton agit sur le PC en moins de 100 ms.
3. **Appairage et découverte.** Code à 6 chiffres, jetons, révocation, annonce `padrs.local`, QR code, règle de pare-feu, fenêtre du menu de la zone de notification conforme à l'aperçu.
   - Fini quand un appareil non appairé ne peut déclencher aucune action.
4. **Widgets en direct.** Curseurs de volume et de micro, lecture en cours avec position, horloges, minuteur, Pomodoro, météo, stats système.
   - Fini quand le titre en cours change sur l'iPad en moins d'une seconde.
5. **Pages, thèmes, icônes, éditeur.** Dossiers imbriqués et barre de retour, 2 thèmes plus le thème personnalisé, icônes Tabler, icônes des `.exe`, images perso, éditeur de configuration local.
   - Fini quand on peut tout régler sans ouvrir le JSON à la main.
6. **Parité.** Changement de sortie audio, VU-mètre, diaporama, lecteur de musique, préréglages Zoom, Meet, Teams et Slack, alimentation, écran éteint, scripts, batterie Bluetooth, mode Concentration si possible.
   - Fini quand chaque fonction de l'inventaire est codée ou marquée impossible, avec la raison.
7. **Finition.** Installateur MSI, démarrage avec Windows, journaux, tests sur iPad 2, tablette Android et navigateur récent.
   - Fini quand une installation neuve fonctionne en moins de 2 minutes.

## Risques et questions ouvertes

Le risque principal est la découverte réseau. Windows a déjà son propre service mDNS sur le port 5353, et `padrs.local` peut ne pas répondre. Le QR code avec l'adresse IP sert de solution de repli dès l'étape 3.

| Risque | Conséquence | Parade |
| --- | --- | --- |
| Conflit mDNS avec Windows | `padrs.local` introuvable depuis l'iPad | Essayer l'API système `DnsServiceRegister` ; sinon QR code et adresse IP |
| `IPolicyConfig` non documentée | Le changement de sortie audio casse après une mise à jour de Windows | Code isolé ; repli : ouvrir les paramètres Son |
| Pas d'API pour Ne pas déranger | Mode Concentration impossible à piloter | Repli : ouvrir la page des paramètres de notifications |
| Batterie Bluetooth selon l'appareil | Widget vide pour certains écouteurs | Masquer le widget si la valeur est absente |
| Lecteurs sans session média Windows | « Lecture en cours » vide pour ces applis | Spotify et les navigateurs fonctionnent ; documenter les autres |
| Fenêtres lancées en administrateur | Les raccourcis simulés n'y arrivent pas | Option « lancer Padrs en administrateur » |
| Antivirus et SmartScreen | Un `.exe` non signé qui simule le clavier peut être bloqué | Compiler soi-même ; signature du code en option |
| WebView2 absent ou ancien (fenêtre du menu) | Le menu de la zone de notification ne s'affiche pas | WebView2 est préinstallé sur Windows 11 et sur les Windows 10 à jour ; sinon, menu natif `muda` de secours, ou installateur d'exécution WebView2 |
| Lenteurs ou bugs de Safari 9 | Interface saccadée sur l'iPad 2 | Tester sur le vrai iPad dès l'étape 1 |

Questions ouvertes :

- [ ] Taille de grille par défaut : dustyPad ne la précise pas. Proposition : 5 colonnes × 3 lignes en paysage, réglable.
- [ ] Nom définitif du projet, à la place de « Padrs ».
- [ ] Licence si le projet est publié : MIT ou GPL-3.0.

## État d'avancement

Les 7 étapes de la feuille de route sont codées. Vérifié : tests unitaires (`cargo test --workspace`), tests de bout en bout (`tests/e2e.mjs`, `tests/actions.mjs`), tenue en charge (`tests/stress.mjs`, plus de 2 000 connexions sans erreur), éditeur piloté dans un navigateur, menu de la zone de notification dans WebView2.

Non vérifié : un vrai iPad 2, la résolution `padrs.local` depuis un autre appareil, une vraie session média pour « Lecture en cours ».

Écarts avec le plan initial :

- Client en JavaScript ES5 sans étape de compilation, au lieu de TypeScript.
- Pas de MSI (WiX absent) : archive `dist\padrs-win64.zip` avec `install.ps1` et `uninstall.ps1`.
- Capture d'écran en GDI, enregistrée dans `Images\Padrs`. Arrêt et redémarrage via `shutdown.exe`. Batterie Bluetooth via PowerShell. Mode Concentration : ouverture des paramètres de notifications.
- mDNS annoncé en IPv4 seulement, car l'IPv6 ralentissait la résolution.

Questions encore ouvertes : nom définitif et licence (MIT provisoire dans `LICENSE`).
