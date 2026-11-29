# ADR-0004 — Identité produit Octelis, identifiants internes conservés

- Statut : accepted
- Date : 2026-11-26

## Contexte

Le runtime et le protocole Komet sont désormais vendus dans le dépôt et
l'application desktop ne dépend plus d'un checkout externe. Le nom produit
visible devient Octelis, alors que les crates, paquets et API internes
portent encore `aucteris-*` / `AucterisCore`.

## Décision

1. L'identité visible est Octelis : titre de fenêtre, `app_id`
   `octelis-desktop`, binaire CLI `octelis`, documentation et textes UI.
2. Les identifiants internes (`aucteris-core`, `aucteris-harness`,
   `AucterisCore`, chemins de crates) ne sont pas renommés : le gain est
   nul pour l'utilisateur et le renommage toucherait tous les imports et
   les ADR historiques.
3. Les données utilisateur migrent de `$XDG_DATA_HOME/aucteris` vers
   `$XDG_DATA_HOME/octelis` au premier lancement. La copie est atomique
   (répertoire de staging puis renommage) et l'ancien répertoire n'est
   jamais supprimé : un retour à l'ancienne version reste possible.
4. `KOMET_*` reste accepté comme variable de compatibilité du runtime
   vendu ; le code Aucteris/Octelis n'en ajoute pas de nouvelles.

## Conséquences

- Les scripts qui invoquaient `aucteris` doivent utiliser `octelis`.
- Deux installations (ancienne et nouvelle) peuvent coexister sans
  partager le même état ; la nouvelle copie l'état au premier lancement.
- Les ADR et notices qui citent Komet restent des références de provenance
  MIT, pas des dépendances de build.
