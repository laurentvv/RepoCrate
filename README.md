# RepoCrate

> Sélectionne les fichiers d'un repo, compte les tokens, copie le tout formaté — prêt à coller dans ton LLM.

Port **100 % Rust** de [PasteMax](https://github.com/kleneway/pastemax) (Electron/React/TypeScript) : même mission — partager son code avec les assistants IA — mais en natif, sans Node ni Chromium.

## Le concept

Un explorateur de fichiers intelligent pour développeurs qui travaillent avec des LLM :

- **Arborescence** : navigation en arbre, checkboxes par fichier/dossier (sélection récursive)
- **Comptage de tokens** : estimation par fichier et totale, avec alerte de dépassement du contexte modèle (Claude, GPT, Gemini, …)
- **Copie formatée** : contenu des fichiers sélectionnés assemblé en un bloc propre, structuré par chemin
- **Exclusions intelligentes** : détection de binaires, patterns type `.gitignore` personnalisables (`node_modules`, `package-lock.json`, …)
- **Watcher** : rafraîchissement automatique de l'arbre sur modification du disque
- **Aperçu** : visualisation du contenu d'un fichier avant sélection
- **Workspaces** : mémorisation des dossiers fréquents
- **Thème** : clair / sombre

## Statut

🚧 Projet neuf — cadrage en cours.

| Étape | État |
|---|---|
| Choix du nom + repo | ✅ |
| Choix du framework GUI (egui pressenti) | ⏳ |
| Cœur : scan arbre + ignore + détection binaires | ⏳ |
| Comptage tokens + limites modèles | ⏳ |
| Copie formatée | ⏳ |
| GUI : arbre, sélection, aperçu | ⏳ |
| Watcher, workspaces, thèmes | ⏳ |

## Référence

Le comportement de référence est lisible dans `D:\GIT_EXT\pastemax` (clone lecture seule) :

- `electron/file-processor.js` — scan, détection binaires, comptage tokens
- `electron/ignore-manager.js` — patterns d'exclusion
- `electron/watcher.js` — surveillance du disque
- `src/` — UI (arbre, sélection, aperçu, modèles)

## Build

```sh
cargo build --release
```

## Licence

MIT
