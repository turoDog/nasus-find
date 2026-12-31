# nasus-find

<p align="center">
  <a href="../../README.md">简体中文</a> |
  <a href="README.en.md">English</a> |
  <a href="README.ja.md">日本語</a> |
  <a href="README.ko.md">한국어</a> |
  <a href="README.es.md">Español</a> |
  <a href="README.de.md">Deutsch</a> |
  <a href="README.ru.md">Русский</a> |
  <strong>Français</strong> |
  <a href="README.hi.md">हिन्दी</a>
</p>

Un espace de recherche locale open-source ultra-rapide pour les développeurs Windows et les utilisateurs avancés d'IA (conçu avec Rust + Tauri v2). Pensé comme un point d'entrée local unifié, plus rapide que la recherche Windows et véritablement adapté aux workflows de développement et d'IA.

> État actuel : MVP 2 terminé -- en s'appuyant sur l'index compact en mémoire de 32 octets du MVP 1.5, le service NTFS MFT / USN indépendant en lecture seule, l'aperçu multimédia et l'expérience desktop soignée, cette version ajoute la recherche plein texte dans les longues conversations IA et les dossiers de connaissances via `tantivy 0.27` + tokenisation CJK Bigram sans dictionnaire, un tampon d'écriture éphémère de 15 Mo et des extraits surlignés structurés `fts:`.

## Aperçu

**Thème clair -- Recherche plein texte et aperçu instantané des conversations IA**

![Thème clair -- Recherche plein texte et aperçu des conversations IA](../images/showcase-light.png)

**Thème sombre -- Surlignage de la base de connaissances et rendu Markdown**

![Thème sombre -- Surlignage de la base de connaissances et rendu Markdown](../images/showcase-dark.png)

**Paramètres -- Indexation IA locale en lecture seule, dossiers de connaissances et Frecency**

![Paramètres -- Sessions IA locales et dossiers de connaissances](../images/showcase-settings.png)

## Fonctionnalités clés

- **Moteur d'indexation compact et concurrent** : `CompactNode` de 32 o + `StringArena` UTF-8 contigu + `PinyinPool` clairsemé + pré-filtrage L2 par masque binaire 4 o + recherche Top-K multithread partitionnée. Mesuré à **60.90 Mo** de RAM pour 1,02 million de nœuds synthétiques, avec une latence typique de **1.92--13.31 ms**.
- **Recherche ultra-rapide en double mode (Espace de travail / Disque complet NTFS)** : L'application principale fonctionne toujours sans élévation UAC grâce au scan rapide compatible `.gitignore` et à la surveillance en temps réel. Vous pouvez installer en option le service autonome de 311 Ko `nasus-find-ntfs.exe` (une seule demande UAC explicite) pour débloquer la recherche NTFS sur tout le disque et la synchronisation incrémentale USN toutes les 200 ms via un Named Pipe binaire protégé par SDDL.
- **Adapté au Pinyin et au CamelCase** : Prise en charge native du Pinyin complet / initiales, des abréviations CamelCase, de la syntaxe composite Windows, de la pénalisation automatique de `.gitignore` et des dossiers bruyants, ainsi que du classement persistant Frecency.
- **Sessions IA locales en lecture seule et recherche plein texte (MVP 2)** : Analyseurs strictement en lecture seule pour les historiques locaux Antigravity / Gemini, Codex et Claude Code. Le moteur intégré `tantivy 0.27` + CJK Bigram/Unigram sans dictionnaire permet d'interroger l'intégralité des longues conversations IA et vos dossiers de connaissances configurés (Markdown / notes / code) via `fts:`, `fts:ai:`, `fts:doc:` ou l'onglet plein texte supérieur, avec extraits surlignés et centrage automatique sur le tour correspondant. L'`IndexWriter` de 15 Mo est libéré aussitôt après validation avec synchronisation incrémentale par empreinte, sans jamais indexer le contenu de tout le disque.
- **Aperçu instantané riche et interaction fluide** : Coloration syntaxique du code, bascule Markdown rendu / source, aperçu direct d'images jusqu'à 4 Mo (y compris SVG en bac à sable), exploration triée des dossiers (clic simple pour naviguer / double-clic pour ouvrir), puces de filtres amovibles, historique de recherche et panneau scindé redimensionnable mémorisé.
- **Expérience de bureau Windows complète** : Protection instance unique avec réveil au relancement, masquage automatique à la perte du focus (avec garde-fou pour les boîtes de dialogue natives), détection réelle des IDE (Cursor / VS Code / IntelliJ IDEA, sans flash de console), raccourci global personnalisable et démarrage automatique sans UAC.

## Installation et compilation depuis les sources

**Téléchargement direct (Recommandé)** : Téléchargez la dernière version depuis [GitHub Releases](https://github.com/turoDog/nasus-find/releases) :

- `nasus-find_0.1.0_x64-setup.exe` (installateur NSIS, prêt à l'emploi en mode espace de travail sans UAC)
- `nasus-find_0.1.0_x64_en-US.msi` (paquet standard Windows Installer MSI)
- Pour activer la recherche NTFS sur tout le disque, téléchargez en option `nasus-find-ntfs.exe`, placez-le à côté de l'exécutable principal et cliquez sur « Installer le service disque complet » dans les Paramètres.

**Développement et compilation locale** : Nécessite Windows 10/11, Rust (`rustc` / `cargo`), Visual Studio C++ Build Tools, Node.js (vérifié sur v26+) et WebView2 Runtime (inclus dans Windows 11).

Démarrer en mode développement avec rechargement à chaud (frontend Vite + fenêtre Tauri) :

```powershell
npm.cmd install
npm.cmd run tauri dev
```

Compiler le binaire autonome de release (frontend embarqué, GUI pur) et le service NTFS optionnel :

```powershell
npm.cmd run build
cargo build -p nasus-find --release --features custom-protocol -j 1
cargo build -p nasus-find-ntfs --release -j 1
```

Les binaires sont générés dans `target\release\nasus-find.exe` et `target\release\nasus-find-ntfs.exe`.

Créer les installateurs Windows (NSIS / MSI) :

```powershell
npm.cmd run tauri build
```

## Syntaxe de recherche (filtrage en temps réel sans surcoût mémoire)

- **Recherche plein texte** : `fts:verrou distribué` (longues conversations IA + documents de connaissances avec extraits surlignés), `fts:ai: Redisson` (conversations IA uniquement), `fts:doc: ext:md architecture` (documents de connaissances uniquement), `fts:architecture !obsolète` (exclusion)
- **Booléens et exclusion** : espace pour AND (gère `"expressions entre guillemets"`), `|` pour OR (`makefile | *.rs`), `!` pour NOT (`readme !node_modules`)
- **Jokers et regex** : `*.rs`, `User*Service.java`, `regex:^IMG_\d+`
- **Extensions et catégories** : `ext:rs;ts;tsx`, `noext:`, `kind:code|doc|image|video|audio|archive|config`, `file:` / `folder:` / `p:` / `ai:`
- **Taille et date de modification** : `size:>10mb`, `size:1mb..5mb`, `size:empty`, `dm:today`, `dm:7d`, `dm:2026-12-01..2026-12-30`
- **Portée de chemin Windows et collage intelligent** : `D:\projects\ matcher`, `in:nasus`, `~/Desktop/` ; nettoie automatiquement les chemins collés avec `file:///...`, guillemets ou `:ligne:colonne`

## Raccourcis clavier principaux

- `Alt + Space` (personnalisable avec repli automatique) : Afficher / masquer la fenêtre flottante globalement
- `Ctrl + /` ou `F1` : Ouvrir / fermer l'aide-mémoire de syntaxe et raccourcis (cliquez sur un exemple pour l'insérer)
- `Ctrl + ,` : Ouvrir / fermer les Paramètres ; `F5` / `Ctrl + R` : Réindexer en arrière-plan
- `↑` / `↓` ou `Ctrl + N` / `Ctrl + P` : Naviguer dans les résultats ; `PageUp` / `PageDown` : Défiler par page ; `Ctrl + Tab` : Changer d'onglet de portée
- `Alt + 1` ~ `Alt + 9` : Ouvrir directement les résultats 1--9 ; `Alt + ↑ / ↓` : Parcourir l'historique récent ; `Alt + P` : Afficher / masquer l'aperçu ; `Ctrl + L` : Sélectionner la barre de recherche
- `Enter` : Ouvrir avec l'application par défaut ; `Ctrl + Enter` / `Ctrl + O` : Afficher dans l'Explorateur ; `Ctrl + E` : Ouvrir dans l'IDE préféré ; `Ctrl + T` : Ouvrir un terminal dans le dossier
- `Ctrl + C` : Copier le chemin complet ou la conversation IA ; `Ctrl + Shift + C` : Copier le nom de fichier uniquement ; `Esc` : Revenir étape par étape ou masquer la fenêtre

## Documentation

- [Feuille de route et vérifications](../../ROADMAP.md)
- [Architecture système](../architecture.md)

## Licence

Distribué sous licence [MIT License](../../LICENSE).
