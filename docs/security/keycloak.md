# Réglages de Keycloak

Un seul realm, un client par type d'application.

| Client | Type | Adresse de retour |
|---|---|---|
| `plbls-gateway` | confidentiel | `https://api.plbls.fr/security/auth/callback` ; après déconnexion `https://plbls.fr/*` et `https://*.plbls.fr/*` |
| `plbls-mobile` | public | `fr.plbls.app:/oauth2redirect` |
| `plbls-desktop` | public | `http://127.0.0.1/*` |
| `plbls-extension` | public | `https://<extension-id>.chromiumapp.org/`, une par navigateur |
| `plbls-virage` | public | `fr.plbls.virage:/callback` |

## Image

`ghcr.io/plblsfr/keycloak`, construite depuis [`deploy/socle/keycloak`](../../deploy/socle/keycloak) à chaque livraison qui la touche.

| Fichier | Rôle |
|---|---|
| `Dockerfile` | version de Keycloak, à changer avec `kc.version` de `domaine-jetable/pom.xml` |
| `login/` | thème `plbls-theme` : feuilles, scripts et textes posés sur `keycloak.v2`. Ses couleurs viennent de `web/socle/vendor/plbls-ui` |
| `realm-default.json` | realm d'un serveur vierge, jamais relu ensuite. Les clients et les réglages ci-dessous restent à faire |
| `domaine-jetable/` | refuse les adresses e-mail jetables |
| `keycloak.conf` | base, et liste des domaines jetables : adresse, délais |

**E-mails jetables** : la liste est relue chaque jour ; en cas d'échec, l'ancienne est gardée. Un compte existant n'est pas revérifié. À activer dans Realm settings › User profile › JSON editor, dans `validations` de l'attribut `email` :

```json
"domaine-jetable": { "error-message": "Les adresses email jetables sont refusées" }
```

## Realm et clients

- [ ] Scope `plbls-api` avec un mapper *Audience* `plbls-api`, en *Default* sur tous les clients.
- [ ] Clients publics : PKCE `S256`, *Direct access grants* désactivé.
- [ ] *Revoke Refresh Token* activé, *Refresh Token Max Reuse* à 1 ([pourquoi](#réponse-perdue)).
- [ ] Jeton d'accès de 5 minutes. *SSO Session Max* plus long que 10 h : il coupe la session même utilisée tous les jours.
- [ ] *Localization* : *Internationalization* activé, langue par défaut `fr`. Sinon les textes que le thème ne redéfinit pas s'affichent en anglais.
- [ ] Inscription : `registrationAllowed`, `registrationEmailAsUsername`, `verifyEmail`, `resetPasswordAllowed`, `bruteForceProtected`, et un SMTP. Sans SMTP, personne ne peut valider son adresse.

## Réponse perdue

```mermaid
sequenceDiagram
  participant A as App
  participant K as Keycloak
  A->>K: renouveler avec le jeton 1
  K--xA: jeton 2, réponse perdue
  A->>K: renouveler encore avec le jeton 1
  Note over K: Max Reuse à 0 : refusé, session perdue
  K-->>A: Max Reuse à 1 : accepté
```

Deux pertes de suite déconnectent quand même. En échange, un jeton volé juste après son usage peut servir une fois.

## Compte depuis plbls.fr

Sur le client `plbls-gateway` :

1. *Capability config* : *Direct access grants*, pour vérifier le mot de passe actuel.
2. *Service accounts roles* : `manage-users`, `view-users`, `view-clients` et `view-events` de `realm-management`.
3. Keycloak 26.8.2 ou plus : scope `kc-admin-api` en *Default*. **Sans lui, toutes les connexions échouent.**

| Fonction | Réglage de plus |
|---|---|
| Changer d'adresse | SMTP de la passerelle, `GATEWAY__SMTP__URL` et `GATEWAY__SMTP__FROM`, à part de celui du realm |
| Codes de secours | dans le *Browser flow*, *Recovery Authentication Code Form* à *Alternative* |
| Clés d'accès | *Webauthn Passwordless Policy* : *Enable passkeys*, et *Relying party ID* égal à `GATEWAY__PASSKEYS__RP_ID` |

Sans téléphone ni code de secours, un compte se débloque dans la console : *Users* › *Credentials* › supprimer *otp*.

**Clés d'accès** : une clé est liée pour toujours à son *Relying party ID*. Le changer oblige à toutes les recréer.

| App | Comment |
|---|---|
| Windows | `webauthn.dll` |
| Android | Credential Manager. `assetlinks.json` et la passerelle lisent `GATEWAY__PASSKEYS__ANDROID_CERT`, à changer avec la clé de signature de l'APK |
| Tanière (Android) | la WebView, avec `GATEWAY__PASSKEYS__TANIERE_CERT` dans `assetlinks.json` et la passerelle. Keycloak doit aussi accepter l'app : *Webauthn Passwordless Policy* › *Extra origins*, `android:apk-key-hash:` suivi de l'empreinte en base64url sans `=` |
| Mac | pas d'ajout, seulement voir et retirer (compte développeur Apple payant) |

## Adresse publique et adresse interne

| Usage | Variable |
|---|---|
| Navigateur, et `iss` des jetons | `KEYCLOAK_ISSUER` |
| Passerelle vers Keycloak, par le réseau Docker | `GATEWAY__OIDC__INTERNAL_ISSUER` ; vide : tout passe par l'adresse publique |

`KC_HOSTNAME` doit valoir l'adresse publique, sinon la connexion est refusée. Derrière un proxy : `KC_PROXY_HEADERS=xforwarded` et `KC_HTTP_ENABLED=true`.

## Évènements

La passerelle les relève toutes les 30 secondes et les écrit dans ses journaux, que lit [Sentinelle](../sentinelle/README.md).

Realm settings › Events › « Save events », gardés un jour, avec `LOGIN`, `LOGIN_ERROR`, `REGISTER`, `UPDATE_PASSWORD`, `UPDATE_EMAIL`, `UPDATE_TOTP`, `REMOVE_TOTP`, `UPDATE_CREDENTIAL`, `REMOVE_CREDENTIAL`, `RESET_PASSWORD`, `USER_DISABLED_BY_TEMPORARY_LOCKOUT`, `USER_DISABLED_BY_PERMANENT_LOCKOUT`.

Il faut aussi le rôle `view-events` ci-dessus. Sans eux la connexion marche, mais rien n'est relevé.
