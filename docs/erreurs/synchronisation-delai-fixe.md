# Synchronisation instable à cause d'un délai fixe

- **Symptôme** : Vocal, musique ou « Regarder ensemble » se désynchronisent sur un appareil lent.
- **Cause** : Un `setTimeout` supposé assez long.
- **À faire** : Passer par des états et des évènements. Un test attend une condition, jamais une durée.
