# Erreurs déjà commises

Un fichier par erreur, nommé `<domaine>-<symptôme>.md` : le nom suffit pour la trouver.

```sh
ls docs/erreurs | grep -i lecteur
grep -ril "safari" docs/erreurs
```

Avant de toucher à un domaine, chercher ici. Après avoir corrigé une erreur qui pourrait revenir, ajouter son fichier :

```markdown
# Phrase courte qui dit l'erreur

- **Symptôme** : ce qu'on voit.
- **Cause** : pourquoi.
- **À faire** : la règle à suivre.
- **Contrôle** : le test qui l'attrape, s'il existe.
- **Où** : les fichiers.
```

Une erreur devenue impossible se supprime.
