# Vitest : `vi.mock` ne remplace pas le module

- **Symptôme** : Le vrai `toast` ou le vrai `notify` est appelé.
- **Cause** : `test-setup.ts` installe la plateforme web. Tout ce qu'elle importe est chargé avant les `vi.mock` du fichier.
- **À faire** : `plateforme/src` n'importe ni `lib/ui`, ni un module qui l'importe. Un pilote partagé vit dans un module sans dépendance.
