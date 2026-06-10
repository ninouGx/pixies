# Pixies 🧚

Correcteur de textes instantané pour Wayland, propulsé par Gemini.

Sélectionne un texte n'importe où (webmail, document, messagerie), presse ton
raccourci, et une fenêtre flottante t'explique chaque faute — sans jamais
réécrire ton style. La version corrigée est copiée automatiquement : ta
sélection étant encore active, un simple `Ctrl+V` remplace le texte.

## Fonctionnement

1. Sélectionne ton texte (la sélection primaire Wayland suffit, pas besoin de copier)
2. Lance `pixies` (idéalement via un raccourci global, voir plus bas)
3. La fenêtre liste chaque faute : `« original » → « correction »` + explication pédagogique
4. La version corrigée est déjà dans ton presse-papier → `Ctrl+V`

Les explications suivent la langue du texte : français pour un texte français,
anglais pour un texte anglais, et français pour toute autre langue.

## Prérequis

- Wayland avec `wl-clipboard` (`wl-paste` / `wl-copy`)
- Une clé API Gemini **gratuite** : <https://aistudio.google.com/apikey>
  (le palier gratuit suffit largement pour un usage quotidien)

## Installation

```sh
cargo install --path .
```

Le binaire est installé dans `~/.cargo/bin/pixies`.

## Configuration

Crée `~/.config/pixies/config.toml` :

```toml
api_key = "ta-clé-api"
# Optionnel, par défaut : gemini-flash-latest
# model = "gemini-flash-latest"
```

## Raccourci global (KDE)

Configuration du système → Raccourcis → Raccourcis personnalisés → Ajouter
une commande : `~/.cargo/bin/pixies`, puis assigne par exemple `Meta+G`.

Optionnel : pour garder la fenêtre au premier plan, ajoute une règle de
fenêtre KWin sur la classe `pixies` avec « Conserver au-dessus des autres ».

## Notes Wayland

- Fenêtre native Wayland (pas de XWayland)
- Le presse-papier passe par `wl-clipboard` (protocole `data-control` de
  KWin) : aucune boîte de dialogue de permission
- Pas d'injection de saisie : le collage reste un `Ctrl+V` de ta main,
  zéro friction de portail xdg
- `wl-copy` continue de servir le presse-papier après la fermeture de la
  fenêtre : le texte corrigé reste collable
