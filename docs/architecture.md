# Architecture

## Les dossiers

```
apps/        ce qui se lance
packages/    ce que plusieurs apps partagent
packaging/   l'AppImage
docs/        la documentation
```

| Dossier | Ce que c'est | Technique |
| --- | --- | --- |
| `apps/mnesie/` | La commande `mnesie` : capture, recherche, service local, MCP et synchronisation | Rust |
| `apps/mnesie/scripts/` | Ouvrir une page web et télécharger un fichier, sans atteindre le réseau local | Node, Playwright |
| `apps/desktop/` | `mnesie-desktop`, la fenêtre du PC autour de l'interface | Rust, GTK 4, WebKitGTK 6 |
| `apps/android/` | L'app Android autour de l'interface, et le menu « Partager » | Java, sans dépendance |
| `apps/relay/` | `mnesie-relay`, qui transmet les messages chiffrés | Rust, SQLite |
| `apps/site/` | Le site vitrine. Il reprend la police et la recherche de l'interface | Astro |
| `packages/interface/` | Les écrans, les mêmes sur le PC, Android et le web | JavaScript, CSS, sans build |
| `packages/app-version/` | L'empreinte des écrans, posée dans `sw.js` par le PC et le relais pour que les navigateurs prennent la nouvelle version | Rust |
| `packaging/` | L'AppImage | Nix |

`cargo`, lancé à la racine, compile `mnesie`. `mnesie-desktop` et `mnesie-relay` sont des crates
séparées, avec chacune son `Cargo.lock` : compiler la commande ne demande ni GTK ni SQLite.

## Le trajet d'un contenu

Les chemins en `src/` sont dans `apps/mnesie/`.

1. **Un lien ou un fichier arrive** : par l'app (`src/agent/serve.rs`), un téléphone
   (`src/agent/sync.rs`), Claude Code (`src/agent/mcp.rs`) ou la commande.
2. **Un Job est écrit sur le disque**, puis un processus à part l'exécute. Un arrêt du PC ne perd
   donc rien. Deux Jobs tournent ensemble (`src/agent/admission.rs`).
3. **La Capture** garde l'original et en extrait les textes : `social_capture.rs`,
   `youtube_capture.rs`, `youtube_post.rs`, `instagram_profile.rs` et `web_capture.rs`, dans
   `src/agent/`. Les outils externes (`ffmpeg`, `yt-dlp`, `tesseract`…) sont bornés en durée et en
   disque par `src/resource.rs`, et [enfermés](security/outils-enfermes.md) par `src/confine.rs`. Une
   Capture publiée ne change plus.
4. **La Fiche** est écrite deux fois : tout de suite depuis les textes (`src/local_derive.rs`), puis
   par le modèle distant s'il est configuré (`src/remote_derive.rs`).
5. **L'Entrée** réunit les Captures et les Fiches d'une même Source (`src/agent/entries.rs`). C'est ce
   que montrent l'app et le téléphone.
6. **La recherche** se fait avec Tantivy sur le PC (`src/agent.rs`). `packages/interface/search.js`
   en est une copie en JavaScript, pour chercher PC éteint. Un test compare les deux
   (`packages/interface/test/search.test.mjs`).

Tout est dans `~/.local/share/mnesie`, en fichiers JSON à côté des médias : voir
[les données sur le disque](guide/donnees.md). L'index de recherche se reconstruit depuis ces
fichiers. La configuration est dans `~/.config/mnesie/config.toml`, avec ses réglages décrits dans
`src/config.rs`.

## Du téléphone au PC, et retour

```mermaid
sequenceDiagram
  participant T as Téléphone
  participant R as Relais
  participant P as Ton PC
  participant S as Site du lien
  participant M as Modèle distant, facultatif
  T->>R: Partage, chiffré
  Note over R: Garde l'enveloppe,<br/>sans pouvoir la lire
  P->>R: Demande ses messages
  R->>P: Partage, chiffré
  Note over P: Déchiffre, puis écrit<br/>le partage sur le disque
  P->>R: Bien reçu
  Note over R: Efface l'enveloppe
  P->>S: Télécharge le contenu
  Note over P: Transcription, texte à l'écran,<br/>première Fiche
  P->>R: Fiche et miniature, chiffrées
  R->>T: Fiche et miniature, chiffrées
  opt Un modèle est configuré
    P->>M: Textes et images
    M->>P: Description
    P->>R: Fiche décrite, chiffrée
    R->>T: Fiche décrite, chiffrée
  end
  Note over T: Garde les fiches :<br/>la recherche marche PC éteint
```

Le PC et le téléphone ne se parlent jamais directement, et peuvent être allumés à des heures
différentes : le relais garde les messages en attendant. La clé passe une seule fois de l'un à l'autre,
dans le QR code, et le relais ne la reçoit pas. Sans appareil relié, rien ne passe par lui. Son README
dit [ce qu'il sait](../apps/relay/README.md#ce-que-le-relais-sait) et
[le détail des messages](../apps/relay/README.md#messages).

## Par où commencer

| Pour changer | Lire |
| --- | --- |
| Un écran ou un raccourci | `packages/interface/app.js`, puis le module du même nom que l'écran |
| Ce qui est tiré d'un reel | `src/agent/social_capture.rs`, `src/frames.rs`, `src/transcribe.rs` |
| Ce que le modèle écrit dans une fiche | `src/remote_derive.rs`, `src/detail_derive.rs` |
| L'appel au modèle distant | `src/inference.rs`, puis un fichier par service dans `src/inference/` |
| Le choix de l'IA et sa clé | `src/ai.rs`, `src/agent/own_ai.rs`, `packages/interface/ai-page.js` |
| Le classement des résultats | `ranked_knowledge` dans `src/agent.rs`, et `packages/interface/search.js` |
| Un outil du MCP | `src/agent/mcp.rs`, `src/agent/library.rs` |
| Les Agents connectés et leurs sessions | `src/agent/assistants.rs`, `src/agent/sessions.rs`, `packages/interface/assistants.js` |
| Qui peut appeler l'app du PC | `src/agent/caller.rs`, `guard` dans `src/agent/serve.rs` |
| Le choix du Relais | `src/agent/account.rs`, `src/relay.rs`, `packages/interface/relay-page.js` |
| Le nom et les dates des Appareils reliés | `src/agent/devices.rs`, `src/relay.rs`, `packages/interface/devices.js` |
| Ce que voit un appareil pas encore relié | `packages/interface/pairing.js` |
| La recherche dans l'interface | `packages/interface/finder.js`, `packages/interface/seek.js` pour la boîte du PC |
| Une action rapide sur une fiche | `packages/interface/quick-actions.js` |
| Ce que les écrans partagent | `packages/interface/app-state.js`, `packages/interface/route.js`, `packages/interface/parts.js`, `packages/interface/status.js` |
| La liste, la grille et leurs filtres | `packages/interface/library.js`, `packages/interface/filters.js` |
| L'affichage d'une fiche | `packages/interface/card.js`, `packages/interface/profile.js` pour un profil, `packages/interface/notes.js` pour la note |
| L'ajout d'un lien ou d'un fichier | `packages/interface/sends.js`, `packages/interface/adder.js`, et `packages/interface/share-sheet.js` après un partage |
| Une page des Paramètres | `packages/interface/settings.js`, puis le module de la page |
| Un message entre PC et téléphone | [`apps/relay/README.md`](../apps/relay/README.md), `src/agent/sync.rs`, `packages/interface/phone.js`, `packages/interface/types/messages.d.ts` |
| Un champ d'une fiche ou d'un Envoi | sa structure en Rust dans `src/agent/`, puis `packages/interface/types/library.d.ts` |

`src/agent.rs` est le plus gros fichier, près de 7 000 lignes. Il contient encore ensemble les
arguments de la commande, les Jobs, la capture des fichiers locaux et les deux index. Ses sous-modules,
dans `src/agent/`, ont chacun un seul sujet, dit dans leurs premières lignes pour la plupart.

Le code emploie les mots du [glossaire](../CONTEXT.md). Les choix importants ont leur page dans
[`adr/`](adr/).
