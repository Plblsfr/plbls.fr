# Appli Android de Tanière

Coque autour de l'interface web, pour l'ouvrir avec l'empreinte. L'interface vient du serveur : elle se met à jour sans toucher à l'appli. Android 11 ou plus. Code : [`apps/taniere/android`](../../apps/taniere/android).

**Le téléphone doit avoir Tailscale, connecté dans le même profil (personnel ou professionnel) que l'appli.** Sinon, l'appli dit ce qui manque et propose de l'ouvrir ou de l'installer.

## Empreinte

```mermaid
sequenceDiagram
  participant A as Appli
  participant P as Page de Tanière
  participant S as Serveur
  Note over A,S: Première fois : connexion Plbls, puis mot de passe et code A2F
  P->>A: créer une clé
  A->>S: clé publique, par la page
  Note over A,S: Ensuite, à chaque ouverture
  P->>S: fermer le verrou, demander un défi
  P->>A: signer le défi
  A->>A: empreinte, ou code du téléphone
  A->>S: signature, par la page
  S->>P: verrou ouvert
```

- La clé reste dans la puce de sécurité du téléphone et ne sert qu'après l'empreinte. Sans empreinte enregistrée, Android demande le code du téléphone. Sans verrouillage d'écran, il reste le mot de passe et le code A2F.
- L'empreinte est redemandée au lancement, après `TANIERE_APPLI_VERROU_SECONDES` hors de l'appli, et quand le [verrou](README.md#verrou) se ferme.
- Seule la page de `TANIERE_URL` parle à la clé. Les adresses de connexion restent dans l'appli, toutes les autres s'ouvrent dans le navigateur.
- Une clé d'accès (passkey) sert à la connexion et au verrou si la WebView du téléphone le permet et si l'appli est déclarée ([réglages](../security/keycloak.md#compte-depuis-plblsfr)). Sinon : mot de passe et code A2F.
- Téléphone perdu : Réglages › Téléphones › Retirer.

| Sujet | Fichiers |
|---|---|
| Page, absence du serveur, retour au premier plan | `Ecran.kt`, `Absence.kt` |
| Adresses gardées dans l'appli | `Adresses.kt` |
| Clé et empreinte | `Cle.kt`, `Pont.kt` ; `web/taniere/src/lib/appli.ts`, `api/taniere/src/appareils.rs` |

## Compiler

JDK 17 au moins, `ANDROID_HOME`, SDK `platforms;android-37.0` et `build-tools;36.0.0`. Les adresses viennent de [`plbls.env`](../../plbls.env) à la compilation, ou de l'environnement. La version de debug accepte le HTTP simple.

```sh
cd apps/taniere/android
./gradlew lint testDebugUnitTest assembleDebug
```

## Signer et livrer

À faire une fois, puis sauvegarder la clé : sans elle, une appli déjà installée ne peut plus être mise à jour.

```sh
keytool -genkeypair -keystore taniere.jks -storetype PKCS12 -alias taniere -keyalg RSA -keysize 4096 -validity 10000
```

Dans GitHub, environnement `livraison` : `TANIERE_KEYSTORE_B64` (`base64 -w0 taniere.jks`) et `TANIERE_KEYSTORE_PASSWORD`. Sans eux, la livraison échoue.

La CI joint `Taniere.apk` et `Taniere.aab` (Play Store) à la release. Ouvrir l'APK sur le téléphone pour installer ou mettre à jour.
