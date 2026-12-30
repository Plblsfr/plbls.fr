# Salon cinéma : « Passer l'intro » désynchronise la séance

- **Symptôme** : Une personne avance seule, les autres restent en arrière.
- **Cause** : Le bouton déplaçait le lecteur local au lieu de la séance.
- **À faire** : Envoyer `command({ action: 'seek' })`, et ne montrer le bouton qu'à qui peut piloter. Les bornes sont en secondes du titre, pas du lecteur.
- **Où** : `WatchTogether.svelte`, `FilmPlayer.svelte`
