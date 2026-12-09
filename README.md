# Padrs
n**Français** · [English](README.en.md)

Transforme une vieille tablette (iPad 2 sous iOS 9.3.5) en macropad et tableau de widgets pour un PC Windows, dans l'esprit de dustyPad. Le serveur est écrit en Rust ; la tablette n'a besoin que de Safari.

## Installation

1. Décompressez `padrs-win64.zip`, puis lancez :
   ```powershell
   powershell -ExecutionPolicy Bypass -File install.ps1
   ```
   Padrs est copié dans `%LOCALAPPDATA%\Programs\Padrs`, un raccourci est créé dans le menu Démarrer et l'application démarre (icône dans la zone de notification).
2. Cliquez sur l'icône : le menu affiche l'adresse, le QR code et le code d'appairage à 6 chiffres. Vous pouvez y activer « Démarrer avec Windows » et créer la règle de pare-feu (réseau privé, demande les droits d'administrateur).
3. Désinstallation : `uninstall.ps1` (`-SupprimerReglages` supprime aussi `%APPDATA%\Padrs`).

## Appairage de la tablette

1. PC et tablette sur le même réseau local.
2. Dans Safari, ouvrez `http://padrs.local:7341` (ou l'adresse IP affichée dans le menu).
3. Saisissez le code à 6 chiffres. Il est à usage unique et change toutes les 5 minutes.
4. Partager → « Sur l'écran d'accueil » pour l'ouvrir en plein écran. Dans Réglages → Luminosité et affichage, mettez « Verrouillage auto » sur Jamais.

## Éditeur

Menu de la zone de notification → « Éditeur » : éditeur visuel (pages, grille, icônes, préréglages Teams/Zoom/Slack/Meet, réglages). Il n'écoute que sur `127.0.0.1` (port + 1). Les changements sont poussés à la tablette.

## Sécurité

- La tablette n'envoie que des identifiants de cellule ; les actions (raccourcis, scripts, URL) restent côté PC et ne lui sont jamais transmises.
- Jeton de 32 octets, stocké haché (SHA-256) dans `devices.json`. Chaque appareil se révoque depuis le menu.
- Code d'appairage à usage unique, 5 essais par minute et par IP, puis blocage de 5 minutes.
- Le serveur n'accepte que les adresses IP privées (réseau local).

## Limites connues

- Non testé sur un vrai iPad 2 (le client est en ES5 et vérifié dans un navigateur moderne).
- Pas de MSI : archive portable et scripts d'installation.
- Capture d'écran enregistrée dans `Images\Padrs`.
- Le mode « Ne pas déranger » ouvre les paramètres de notifications de Windows.

## Développement

```powershell
cargo test --workspace
cargo run -p padrs-app -- --headless      # serveur sans interface
node tests/e2e.mjs <code>                 # tests de bout en bout (serveur lancé)
powershell -File scripts\package.ps1      # dist\padrs-win64.zip
```

Variables : `PADRS_DIR` change le dossier de données (par défaut `%APPDATA%\Padrs`). Options : `--headless`, `--allow-multiple`, `--show-menu`.

Structure : `crates/padrs-core` (config, appareils, protocole), `padrs-win` (API Windows), `padrs-server` (HTTP/WebSocket, mDNS, éditeur), `padrs-app` (tray et menu WebView2), `client/` (tablette, ES5), `editor/`, `tests/`, `scripts/`.

Icônes : Tabler Icons (MIT), voir `client/icons/LICENSE-tabler.txt`. Licence : MIT.

