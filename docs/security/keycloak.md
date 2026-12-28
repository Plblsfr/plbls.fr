# Configuration Keycloak

Un client par type d'application, tous dans le même realm, et un scope commun qui ajoute l'audience `plbls-api` que le gateway exige.

| Client | Type | Redirect URIs | Notes |
| --- | --- | --- | --- |
| `plbls-gateway` | Confidentiel | `https://api.plbls.fr/security/auth/callback` | Standard flow, PKCE S256, post-logout `https://plbls.fr/*` et `https://*.plbls.fr/*` |
| `plbls-mobile` | Public | `fr.plbls.app:/oauth2redirect` | PKCE S256 obligatoire |
| `plbls-desktop` | Public | `http://127.0.0.1/*` | Loopback, port dynamique (RFC 8252) |
| `plbls-extension` | Public | `https://<extension-id>.chromiumapp.org/` | PKCE S256, une entrée par navigateur |
| `plbls-virage` | Public | `fr.plbls.virage:/callback` | PKCE S256, appli [Virage](../virage/README.md) |


## À faire

- [ ] Créer le client scope `plbls-api` avec un mapper *Audience* (included custom audience `plbls-api`, ajouté à l'access token), et l'ajouter en *Default* à tous ces clients.
- [ ] Activer *Revoke Refresh Token* (rotation) dans les réglages du realm, avec *Refresh Token Max Reuse* à 1 ([pourquoi](#réponse-perdue)).
- [ ] Access token à 5 min ; SSO Session Idle selon le confort voulu (le gateway cale le TTL Redis sur `refresh_expires_in`). *SSO Session Max* coupe la session même utilisée tous les jours : 10 h par défaut, trop court pour une appli de téléphone.
- [ ] Pour chaque client public : *Proof Key for Code Exchange Code Challenge Method* = `S256`, *Direct access grants* désactivé.
- [ ] Thème de login Keycloak aux couleurs de plbls.fr (optionnel, indépendant du gateway).

## Réponse perdue

Chaque renouvellement remplace le refresh token. Si la réponse se perd (tunnel, zone sans réseau), l'appli n'a que l'ancien, déjà utilisé : à *Refresh Token Max Reuse* 0, Keycloak refuse et la session est perdue.
À 1, l'appli peut réessayer une fois avec le même token. Deux réponses perdues de suite sur le même token déconnectent encore.

Le réglage vaut pour toutes les applis du realm. En échange, un refresh token volé juste après son usage peut encore servir une fois, tant que le suivant n'a pas servi. Un token plus ancien reste refusé.

## Inscription

Realm : `registrationAllowed`, `registrationEmailAsUsername`, `verifyEmail`, `resetPasswordAllowed`, `bruteForceProtected`, et un `smtpServer` (en dev : Mailpit, boîte web sur http://localhost:8025). En production le SMTP est à configurer à la main dans le realm : sans lui, les nouveaux inscrits ne peuvent pas valider leur e-mail. Point d'entrée côté gateway : `GET /auth/register`.

## Mot de passe, adresse e-mail, double authentification et clés d'accès

Faits depuis plbls.fr (Paramètres › Compte) par les routes `/auth/account` du gateway. À régler une fois sur le client `plbls-gateway` :

1. *Settings* › *Capability config* : cocher *Direct access grants* (vérification du mot de passe actuel).
2. *Service accounts roles* › *Assign role* : `realm-management` › `manage-users`, en plus de `view-users` et `view-clients`.
3. Keycloak 26.8.2 ou plus : *Client scopes* › *Add client scope* : `kc-admin-api` en *Default*. Sans lui, l'API d'administration répond 401 au gateway, et **toutes les connexions** échouent, pas seulement ces routes.

L'envoi du code passe par le SMTP du gateway (`GATEWAY__SMTP__URL`, secret ; expéditeur `GATEWAY__SMTP__FROM`, `plbls.fr <no-reply@plbls.fr>` par défaut), séparé de celui du realm. Sans lui, l'adresse ne se change pas.

La double authentification n'a rien d'autre à régler : le flux *browser* de Keycloak demande le code dès qu'un compte en a une.

Les codes de secours sont refusés à la connexion tant que le flux ne les accepte pas : *Authentication* › *Flows* › le flux marqué *Browser flow* › *Recovery Authentication Code Form* à *Alternative*, comme *OTP Form* (dupliquer d'abord le flux s'il est intégré ; `configure-recovery-code-login.sh` de `plbls.fr-infra` le fait, mais remplace le flux navigateur en place). Keycloak les demande dans l'ordre, par leur numéro. Sans téléphone ni code de secours, un compte se débloque dans la console : *Users* › *Credentials* › supprimer la ligne *otp*.

Pour les clés d'accès, *Authentication* › *Policies* › *Webauthn Passwordless Policy* : *Relying party ID* à `plbls.fr` et *Enable passkeys* coché. La valeur doit être celle de `GATEWAY__PASSKEYS__RP_ID` (`plbls.env`) : sinon une clé s'ajoute, mais la page de connexion la refuse. Variable vide : clés d'accès absentes de plbls.fr.

Une clé est liée pour toujours à son *Relying party ID* : **les clés déjà créées sur `auth.plbls.fr` ne marchent plus** après ce changement et sont à recréer. Un navigateur n'accepte `plbls.fr` que sur `plbls.fr` et ses sous-domaines : les apps passent donc par le système.

- **Windows** : `webauthn.dll` (Windows Hello, clé USB, téléphone).
- **Android** : Credential Manager, donc aussi les gestionnaires de mots de passe à partir d'Android 14. Android vérifie que le site reconnaît l'app par `https://plbls.fr/.well-known/assetlinks.json` (`web/estompe/public/.well-known/`), et le gateway compare la même empreinte de certificat, `GATEWAY__PASSKEYS__ANDROID_CERT` (`plbls.env`). Les deux sont à changer ensemble si la clé de signature de l'APK change.
- **Mac** : pas d'ajout (il faut un compte développeur Apple payant) ; les clés s'y voient et s'y retirent.

## Rôles

Rôles realm **et** rôles par client (`resource_access`) : décision prise, à gérer dans le gateway.

## URL publique et URL interne

Le gateway parle à Keycloak de deux façons :

| Usage | URL | Variable |
| --- | --- | --- |
| Navigateur (login, logout) et `iss` des tokens | publique, ex. `https://auth.plbls.fr/realms/plbls` | `GATEWAY__OIDC__ISSUER` |
| Gateway → Keycloak (discovery, token, JWKS, révocation) | interne, ex. `http://keycloak:8080/realms/plbls` | `GATEWAY__OIDC__INTERNAL_ISSUER` |

Côté Keycloak, `KC_HOSTNAME` doit valoir l'URL publique : l'`issuer` renvoyé par la discovery est alors identique, même quand on l'interroge par l'adresse interne (le gateway refuse de démarrer le login sinon, avec un message explicite). Derrière un reverse proxy ou Cloudflare, ajouter `KC_PROXY_HEADERS=xforwarded` et `KC_HTTP_ENABLED=true`. Le gateway et Keycloak doivent partager un réseau Docker. `INTERNAL_ISSUER` vide : tout passe par l'URL publique.

## Évènements

Le gateway relève chaque 30 secondes les évènements du realm (`api/security/src/connexions.rs`) et les écrit dans ses journaux, que lit [Sentinelle](../sentinelle/README.md).
Il faut :

- Realm settings › Events › User events settings : « Save events » actif, avec au moins `LOGIN`, `LOGIN_ERROR`, `REGISTER`, `UPDATE_PASSWORD`, `UPDATE_EMAIL`, `UPDATE_TOTP`,
  `REMOVE_TOTP`, `UPDATE_CREDENTIAL`, `REMOVE_CREDENTIAL`, `RESET_PASSWORD`, `USER_DISABLED_BY_TEMPORARY_LOCKOUT` et `USER_DISABLED_BY_PERMANENT_LOCKOUT` ; une expiration d'un jour suffit ;
- le rôle `view-events` de `realm-management` au compte de service du client du gateway (Clients › `plbls-gateway` › Service accounts roles).

Sans l'un ou l'autre, rien n'est relevé et la connexion marche toujours ; un droit absent est signalé une fois dans les journaux de `security`. La position du dernier
évènement lu est dans Redis (`connexions:dernier`) ; si Redis est vidé, le relevé repart de l'instant présent.
