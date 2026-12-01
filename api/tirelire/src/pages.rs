use axum::{
    extract::State,
    http::{HeaderValue, header},
    response::{IntoResponse, Response},
};

use crate::etat::AppState;

const STYLE: &str = "body{font:16px/1.6 system-ui,sans-serif;max-width:42rem;margin:0 auto;padding:24px 16px;color:#1d1d1f;background:#fff}
h1{font-size:1.6rem;line-height:1.25}h2{font-size:1.15rem;margin-top:2rem}a{color:#1a5d3a}
@media (prefers-color-scheme:dark){body{color:#e8e8ea;background:#141416}a{color:#7fd3a5}}";

pub const MISE_A_JOUR: &str = "1er décembre 2026";

fn echapper(texte: &str) -> String {
    texte
        .replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
}

fn contact(adresse: Option<&str>) -> String {
    match adresse {
        Some(a) => {
            let a = echapper(a);
            format!("<a href=\"mailto:{a}\">{a}</a>")
        }
        None => "l'administrateur de plbls.fr".into(),
    }
}

fn page(titre: &str, corps: &str) -> Response {
    let html = format!(
        "<!doctype html><html lang=\"fr\"><head><meta charset=\"utf-8\"><meta name=\"viewport\" content=\"width=device-width,initial-scale=1\"><title>{titre}</title><style>{STYLE}</style></head><body><h1>{titre}</h1><p><small>Mise à jour : {MISE_A_JOUR}</small></p>{corps}</body></html>"
    );
    let mut r = html.into_response();
    let h = r.headers_mut();
    h.insert(
        header::CONTENT_TYPE,
        HeaderValue::from_static("text/html; charset=utf-8"),
    );
    h.insert(
        header::CONTENT_SECURITY_POLICY,
        HeaderValue::from_static("default-src 'none'; style-src 'unsafe-inline'"),
    );
    h.insert(
        header::CACHE_CONTROL,
        HeaderValue::from_static("public, max-age=3600"),
    );
    r
}

pub fn confidentialite_html(adresse: Option<&str>) -> String {
    let c = contact(adresse);
    format!(
        "<p>Tirelire est le service de suivi des dépenses de plbls.fr, un ensemble de services privés réservés aux personnes invitées. Cette page décrit les données que Tirelire traite, en particulier quand une personne relie son compte bancaire par Enable Banking.</p>
<h2>Responsable et contact</h2>
<p>Le responsable du traitement est l'administrateur de plbls.fr. Pour toute question ou demande sur vos données : {c}.</p>
<h2>Données traitées</h2>
<ul>
<li>Votre identifiant de compte plbls.fr, qui sépare vos données de celles des autres personnes.</li>
<li>Pour chaque compte bancaire relié ou importé : IBAN, BIC, nom du compte, titulaire et numéro de compte quand ils sont fournis.</li>
<li>Les opérations : dates, montant, sens (débit ou crédit), libellé et informations de paiement, nom de la contrepartie, code de catégorie du commerçant quand la banque le fournit.</li>
<li>Ce que vous en faites dans Tirelire : catégories, corrections, réglage des périodes.</li>
<li>Pour une liaison bancaire : la banque choisie, l'identifiant de session fourni par Enable Banking, sa date de fin de validité et la date de la dernière synchronisation.</li>
</ul>
<p>Tirelire ne reçoit jamais vos identifiants bancaires : l'authentification a lieu chez votre banque, par l'intermédiaire d'Enable Banking. Tirelire ne demande qu'un accès en lecture (soldes et opérations) et ne peut initier aucun paiement.</p>
<h2>Finalité et base légale</h2>
<p>Ces données servent uniquement à vous montrer où part votre argent : répartition par catégorie, évolution, abonnements détectés. Le traitement repose sur votre consentement, donné en reliant votre banque, et retirable à tout moment.</p>
<h2>Destinataires</h2>
<ul>
<li><strong>Enable Banking Oy</strong> (Finlande), prestataire agréé de services d'information sur les comptes, qui fait le lien avec votre banque.</li>
<li><strong>L'API Recherche d'entreprises</strong> de l'État, qui reçoit seulement le nom et la commune d'un commerçant inconnu pour retrouver son activité, sans montant, date, compte ni identité.</li>
</ul>
<p>Vos données ne sont ni vendues, ni partagées avec d'autres personnes, ni utilisées à des fins publicitaires. Elles sont hébergées sur le serveur de plbls.fr.</p>
<h2>Durée de conservation</h2>
<p>L'accès à votre banque dure au plus 180 jours, selon la banque, puis doit être renouvelé. Les opérations restent dans Tirelire tant que vous gardez votre compte plbls.fr ou jusqu'à ce que vous demandiez leur suppression. Supprimer une liaison dans Tirelire ferme la session chez Enable Banking et arrête toute synchronisation.</p>
<h2>Vos droits</h2>
<p>Vous pouvez accéder à vos données, les faire rectifier ou effacer, en limiter le traitement, vous y opposer et retirer votre consentement en écrivant à {c}. Vous pouvez aussi saisir la CNIL (<a href=\"https://www.cnil.fr\">cnil.fr</a>).</p>"
    )
}

pub fn conditions_html(adresse: Option<&str>) -> String {
    let c = contact(adresse);
    format!(
        "<p>Ces conditions s'appliquent à Tirelire, le service de suivi des dépenses de plbls.fr.</p>
<h2>Accès</h2>
<p>Tirelire est un service privé et gratuit, réservé aux personnes à qui l'administrateur de plbls.fr a ouvert un compte et donné l'accès à Tirelire. Cet accès peut être retiré à tout moment.</p>
<h2>Liaison bancaire</h2>
<p>En reliant votre banque, vous autorisez Tirelire à lire, par l'intermédiaire d'Enable Banking, les soldes et les opérations des comptes que vous choisissez chez votre banque. Vous devez être titulaire de ces comptes ou autorisé à y accéder. L'accès est en lecture seule : Tirelire ne peut initier aucun paiement. Vous pouvez supprimer la liaison à tout moment dans Tirelire, ou retirer votre consentement auprès de votre banque.</p>
<h2>Ce que fait le service</h2>
<p>Tirelire range vos opérations par catégorie et en tire des totaux, des comparaisons et des abonnements détectés. Le classement est automatique et peut se tromper : les chiffres sont indicatifs et ne remplacent ni vos relevés officiels ni un conseil financier.</p>
<h2>Disponibilité</h2>
<p>Le service est fourni tel quel, sans garantie de disponibilité. La synchronisation dépend d'Enable Banking et de votre banque, qui peuvent limiter le nombre de lectures par jour ou interrompre l'accès.</p>
<h2>Données personnelles</h2>
<p>Le traitement de vos données est décrit dans la <a href=\"privacy\">politique de confidentialité</a>.</p>
<h2>Contact</h2>
<p>{c}</p>"
    )
}

pub async fn confidentialite(State(state): State<AppState>) -> Response {
    page(
        "Tirelire : confidentialité",
        &confidentialite_html(state.config().contact.as_deref()),
    )
}

pub async fn conditions(State(state): State<AppState>) -> Response {
    page(
        "Tirelire : conditions d'utilisation",
        &conditions_html(state.config().contact.as_deref()),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn contact_echappe() {
        assert!(confidentialite_html(Some("a@b.fr")).contains("mailto:a@b.fr"));
        assert!(conditions_html(Some("<x>")).contains("&lt;x&gt;"));
        assert!(confidentialite_html(None).contains("l'administrateur de plbls.fr"));
    }
}
