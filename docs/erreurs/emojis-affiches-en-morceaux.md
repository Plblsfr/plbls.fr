# Emojis affichés en morceaux

- **Symptôme** : Les touches (1️⃣), les drapeaux et les emojis genrés s'affichent en plusieurs signes.
- **Cause** : Chromium retire `U+FE0F` avant de composer le texte, et la police ne connaît que la suite avec ce caractère.
- **À faire** : Pour une nouvelle version de Twemoji (format COLR), copier avec fontTools chaque ligature qui contient `U+FE0F`, sans ce caractère (`GSUB`).
- **Contrôle** : À la main, dans Chromium : chaque emoji de `emoji-data.json` tient en un seul glyphe.
- **Où** : `web/socle/fonts/twemoji.woff2`, `web/socle/styles/emoji.css`
