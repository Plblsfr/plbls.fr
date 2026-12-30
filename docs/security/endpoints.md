# Endpoints

Comptes : voir aussi les [règles de sécurité](security.md#changer-son-compte).

| Méthode | Chemin | Auth | Rôle |
| --- | --- | --- | --- |
| GET | `/auth/login?redirect=` | — | Démarre le flow BFF, redirige vers Keycloak |
| GET | `/auth/register?redirect=` | — | Idem sur la page d'inscription Keycloak ; même callback, session ouverte après inscription |
| GET | `/auth/callback` | — | Retour Keycloak, crée la session et pose le cookie |
| POST | `/auth/logout?redirect=` | Cookie + `Origin` autorisé | Révoque le refresh token, supprime la session, déconnexion Keycloak (RP-initiated) ; sans cookie (session déjà finie), redirige simplement vers `redirect` |
| GET | `/auth/me` | Cookie ou Bearer | Identité courante en JSON (id, nom, email, rôles, client) |
| GET | `/auth/session` | Cookie ou Bearer | `204` si connecté, `401` sinon (sondage léger pour les fronts) |
| GET | `/auth/account` | Cookie ou Bearer | Compte lu dans Keycloak : `{email, email_editable, password_length: {min, max}, otp, recent_login, recovery_codes, passkeys}` (`email_editable` : SMTP configuré ; `password_length` : `GATEWAY_MOT_DE_PASSE_MIN` et `GATEWAY_MOT_DE_PASSE_MAX` ; `otp` : double authentification active ; `recent_login` : connexion de moins de 10 minutes ; `recovery_codes` : nombre de codes de secours restants, ou `null` ; `passkeys` : `{rp_id, user_id, keys: [{id, credential_id, name, created_at}]}`, ou `null` sans `GATEWAY__PASSKEYS__RP_ID`) |
| POST | `/auth/account/password` | Cookie + `Origin` autorisé, ou Bearer | `{current_password, new_password, otp?}` : change le mot de passe et ferme les autres sessions, `{other_sessions_closed}` |
| POST | `/auth/account/email` | Cookie + `Origin` autorisé, ou Bearer | `{current_password, email, otp?}` : envoie un code à 6 chiffres à la nouvelle adresse (`204`) ; rien ne change encore |
| POST | `/auth/account/email/confirm` | Cookie + `Origin` autorisé, ou Bearer | `{code}` : enregistre la nouvelle adresse, `{email}` |
| POST | `/auth/account/otp` | Cookie + `Origin` autorisé, ou Bearer | `{current_password}` : prépare la double authentification, `{uri, secret}` (QR code et clé à saisir) ; rien n'est encore activé |
| POST | `/auth/account/otp/confirm` | Cookie + `Origin` autorisé, ou Bearer | `{code}` : active la double authentification et crée les codes de secours, `{recovery_codes}` |
| POST | `/auth/account/otp/remove` | Cookie + `Origin` autorisé, ou Bearer | `{current_password, otp}`, ou `{}` après une connexion de moins de 10 minutes : la retire, codes de secours compris (`204`) |
| POST | `/auth/account/recovery-codes` | Cookie + `Origin` autorisé, ou Bearer | `{current_password, otp}` : remplace les codes de secours, `{recovery_codes}` (12 codes, montrés une seule fois) |
| POST | `/auth/account/passkey` | Cookie + `Origin` autorisé, ou Bearer | `{current_password, otp?}` : options de création WebAuthn (`PublicKeyCredentialCreationOptionsJSON`) |
| POST | `/auth/account/passkey/confirm` | Cookie + `Origin` autorisé, ou Bearer | `{name, client_data, attestation_object}` (base64url) : enregistre la clé d'accès (`204`) |
| POST | `/auth/account/passkey/remove` | Cookie + `Origin` autorisé, ou Bearer | `{current_password, otp?, id}` : retire la clé d'accès (`204`) |
| GET | `/healthz` | — | Liveness |
| GET | `/readyz` | — | Readiness : Redis joignable |
| GET | `/internal/users?email=&first=&max=` | Bearer statique (`GATEWAY_INTERNE_TOKEN`) | Interne : comptes dont l'e-mail commence par `email` (insensible à la casse ; vide = tous les comptes, seulement avec `GATEWAY__INTERNAL__LIST_ALL=true`), paginé (`max` 20 par défaut, plafonné par `GATEWAY__INTERNAL__MAX_PAGE_SIZE`, 100 par défaut). Réponse `{users:[{id,email,name}], first, max, next}`, `email` à `null` pour un compte sans e-mail (liste complète seulement) ; `next` = `first` de la page suivante, `null` si dernière. `404` si le token est vide |
| GET | `/internal/users/{id}/roles` | Bearer statique (`GATEWAY_INTERNE_TOKEN`) | Interne : rôles du realm du compte à cet instant, composites et groupes compris : `{roles:["user","administrateur"], second_factor}` (`second_factor` : un second facteur ou une clé d'accès est enregistré). `404` : compte inconnu ou désactivé, ou token vide. Sert à Tanière et à aegis pour vérifier qu'une personne est encore administratrice |
| POST | `/internal/users/{id}/proof/challenge` | Bearer statique (`GATEWAY_INTERNE_TOKEN`) | Interne, appelée par Tanière : `{passkey, otp}`. `passkey` : défi à usage unique de 10 minutes (`PublicKeyCredentialRequestOptionsJSON`), ou `null` sans clé d'accès ; `otp` : double authentification active |
| POST | `/internal/users/{id}/proof` | Bearer statique (`GATEWAY_INTERNE_TOKEN`) | Interne, appelée par Tanière : vérifie que la personne est bien là (`204`), avec `{id, client_data, authenticator_data, signature}` (base64url) ou `{current_password, otp}`. Le mot de passe seul est refusé. `403` `passkey_refused`, `wrong_password`, `otp_required`, `410` `passkey_expired`, `429` `too_many_attempts` |
| PUT, DELETE | `/internal/users/{id}/suspension` | Bearer statique (`GATEWAY_INTERNE_TOKEN`) | Interne, appelée par aegis : suspend le compte (désactivé dans Keycloak, sessions fermées, jetons déjà émis refusés par le gateway) ou le rétablit (`204`). `404` : compte inconnu, ou token vide ; `502` : Keycloak ne répond pas |
| * | `/api/{prefix}/...` | Selon la route | Proxy vers le micro-service avec en-têtes d'identité |

## Erreurs de `/auth/account`

`{error, message}`, `message` étant affichable tel quel. `403` `wrong_password`, `login_too_old` (jamais 401, réservé à une session finie), `400` `password_too_short`, `password_too_long`, `password_refused`, `email_invalid`, `email_unchanged`, `email_refused`, `code_wrong`, `name_invalid`, `passkey_refused`, `409` `email_taken`, `otp_active`, `otp_inactive`, `name_taken`, `410` `code_expired`, `otp_expired`, `passkey_expired`, `429 too_many_attempts`, `502 email_not_sent`, `502` ou `503` `unavailable`, `503` `email_disabled`, `passkeys_disabled`.

## Réponse de `GET /auth/me`

`200`, `Content-Type: application/json`, `Cache-Control: no-store`. Même format avec un cookie de session ou un Bearer.

```json
{
  "id": "6f1c2a9e-0b1d-4c53-9a77-2d0e5b1f8a10",
  "name": "demo",
  "email": "demo@plbls.fr",
  "roles": ["user", "plbls-mobile:scanner"],
  "client": "plbls-mobile"
}
```

| Champ | Type | Source (jeton Keycloak) |
| --- | --- | --- |
| `id` | string | `sub` (UUID Keycloak) |
| `name` | string | `preferred_username` ; `""` si absent |
| `email` | string | `email` ; `""` si absent |
| `roles` | string[] | rôles realm tels quels + rôles client sous la forme `client:role` |
| `client` | string | `azp` (client OIDC qui a obtenu le jeton) ; `""` si absent |

Toujours ces cinq clés, jamais `null`. Sans identité valide : `401`.
