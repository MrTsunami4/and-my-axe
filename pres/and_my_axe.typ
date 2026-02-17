#import "@preview/diatypst:0.8.0": *

#show: slides.with(
  title: "and_my_axe",
  subtitle: "Rust API Project Overview",
  ratio: 16 / 9,
  layout: "small",
  authors: "Pierre Berthe",
  title-color: rgb("#1875d8"),
  toc: false,
)


== Vue d'ensemble

*and_my_axe* est une application Rust organisée en un seul crate (workspace léger) destinée à fournir une API rapide et
robuste.

- Langage : *Rust*
- Entrée principale : logique métier dans `src/` (controllers, routes, db, models)
- Objectifs : code sûr, tests automatisés, bonnes pratiques de packaging


== Structure du projet

```
Cargo.toml
src/
    controllers.rs
    db.rs
    main.rs
    models.rs
    routes.rs
test_api.sh
```

*Séparation claire* : `controllers` pour la logique d'API, `models` pour les structures, `db` pour la persistance,
`routes` pour le routage, `main` pour l'initialisation.


== Détails des modules

- `controllers.rs` — points d'entrée des endpoints et orchestration
- `routes.rs` — déclaration des routes et middlewares
- `models.rs` — types utilisateurs/entités, sérialisation (`serde`)
- `db.rs` — accès aux données (connexion, migrations, DAO)
- `main.rs` — configuration, démarrage du serveur


== Utilisation & développement

*Commandes usuelles :*

```bash
# build
cargo build  --release

# lint
cargo clippy
```

*Script utile* : `./test_api.sh` pour exécuter des tests d'intégration simples.


== Déploiement & performance

- Build release optimisé
- Utilisation de `tokio` pour la gestion asynchrone
- Utilisation de `axum` pour le framework web, rapide et léger
- Base de données SQLite pour la simplicité
- Surveillance via `tracing` pour le logging


== Points d'attention

- Gestion des erreurs : promener des types `Result` riches
- Sécurité : validation des entrées et des limites
- Concurrence : éviter les blocages dans handlers
- Migrations DB : planifiées via scripts/migrations


== Exemple d'appel (usage local)

```bash
# démarrer en local
cargo run --bin and_my_axe

# tester endpoint
./test_api.sh
```
