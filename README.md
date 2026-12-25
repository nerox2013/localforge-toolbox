# ⚒ LocalForge Toolbox (v1.0.0)

**LocalForge Toolbox** est une application de bureau 100 % Rust, ultra-rapide, **100 % locale** (base SQLite embarquée, zéro cloud obligatoire, zéro abonnement) regroupant **10 outils du quotidien** accessibles à la fois via une **interface graphique moderne (`eframe`/`egui`)** et en **ligne de commande (`clap`)**.

---

## Les 10 outils inclus

1. **Trial Guard** — Suivi des essais gratuits et abonnements (coûts mensuels/annuels, alertes visuelles J-7, copie rapide du lien de résiliation).
2. **Extracteur de Recettes « Zéro Blabla »** — Extraction JSON-LD (`@type: Recipe`) + fallback HTML/texte collé, recherche par ingrédient, export Markdown `.md`.
3. **Nettoyeur & Catégoriseur Bancaire (CSV)** — Auto-détection FR/EU (`;`/`,`/`\t`, UTF-8/Windows-1252, virgule décimale, `Montant` ou `Débit`/`Crédit`), moteur de règles personnalisables + règles FR par défaut, export CSV nettoyé.
4. **AI Chat Vault** — Archiveur de conversations IA (collage Markdown ou import JSON ChatGPT/Claude) avec recherche plein texte instantanée **SQLite FTS5**.
5. **Any-Site Price Watcher** — Suivi de prix par URL (sélecteur CSS, métadonnées ou regex `€`/`$`), vérification asynchrone en thread dédié, option de secours « Coller HTML/prix », historique et alertes de baisse.
6. **Planificateur « Anti-Cécité Temporelle »** — Découpage automatique des tâches avec respect des dépendances, tampon incompressible (20 % par défaut) et minuteur Focus intégré.
7. **Carnet d'Entretien Maison / Voiture / Matériel** — Gestion des équipements, journal d'interventions, calcul automatique de la prochaine échéance et coût cumulé.
8. **Tracker de Versions de CV & Candidatures** — Suivi des candidatures et taux de conversion (entretiens/offres) par version de CV.
9. **Mini-CRM Perso & Mémoire Sociale** — Fiches contacts, relances, suivi Dettes/Prêts et notes « Déjà raconté ».
10. **Nettoyeur de Texte & Utilitaires Rapides** — Nettoyage de sauts de ligne PDF, dédoublonnage, extraction d'emails/URLs, Base64, générateur de mots de passe/passphrases FR, presse-papiers et snippets.

---

## Mode Portable vs Version Installée

| Mode | Déclenchement | Emplacement des données (`localforge.db`, `config.json`, `exports/`, `logs/`) |
| :--- | :--- | :--- |
| **Portable** | Présence d'un fichier `portable.flag` (ou `.portable`) à côté de `localforge.exe` | `./data/` à côté de l'exécutable |
| **Installé** | Absence de `portable.flag` (cas de `LocalForge-Setup.exe`) | `%APPDATA%\LocalForge\` (Windows) / `~/.config/LocalForge/` (Linux) |

---

## Utilisation

### Interface Graphique (GUI)
Double-cliquez sur `localforge.exe` (ou lancez `localforge` sans argument).
- Bascule **Sombre / Clair** disponible dans la barre de statut et dans **Paramètres**.
- Génération de **données de démonstration** en un clic depuis le Tableau de bord ou les Paramètres.

### Ligne de commande (CLI)
```bash
localforge --help
localforge info
localforge demo --seed
localforge trials list
localforge trials expiring --days 7
localforge recipe list --ingredient lardons
localforge bank import releve.csv
localforge bank summary
localforge vault list --query rust
localforge prices check
localforge planner schedule --start-hour 9 --buffer 20
localforge maintenance upcoming --days 30
localforge jobs stats
localforge crm debts
localforge text password --length 24
localforge backup --output sauvegarde.db
localforge backup --output sauvegarde.json --json
```

---

## Compilation & Packaging depuis les sources

```bash
# Tests unitaires complets
cargo test --workspace

# Audit qualité
cargo clippy --workspace --all-targets

# Build Windows complet (sous Windows avec PowerShell + Inno Setup)
powershell -ExecutionPolicy Bypass -File .\packaging\build_release.ps1
```
