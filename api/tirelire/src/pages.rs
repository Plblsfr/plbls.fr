use axum::{
    extract::State,
    http::{HeaderValue, header},
    response::{IntoResponse, Response},
};

use crate::etat::AppState;

const STYLE: &str = "body{font:16px/1.6 'Instrument Sans',system-ui,sans-serif;max-width:42rem;margin:0 auto;padding:24px 16px;color:#16130f;background:#f7f3ee}
.marque{display:inline-block;padding:4px 12px;border-radius:999px;background:#f6c6d6;color:#16130f;font-weight:700}
h1{font-family:'Bricolage Grotesque',system-ui,sans-serif;font-size:1.6rem;line-height:1.25}h2{font-family:'Bricolage Grotesque',system-ui,sans-serif;font-size:1.15rem;margin-top:2rem}a{color:#a3304f}
@media (prefers-color-scheme:dark){body{color:#f1ece6;background:#131110}.marque{background:#5e2b40;color:#f1ece6}a{color:#f5aec4}}";

pub const MISE_A_JOUR: &str = "25 décembre 2026";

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
        "<!doctype html><html lang=\"fr\"><head><meta charset=\"utf-8\"><meta name=\"viewport\" content=\"width=device-width,initial-scale=1\"><title>{titre}</title><style>{STYLE}</style></head><body><p class=\"marque\">Plbls</p><h1>{titre}</h1><p><small>Mise à jour : {MISE_A_JOUR}</small></p>{corps}</body></html>"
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
        "<p>Tirelire est le service de suivi des dépenses de Plbls (plbls.fr), un ensemble de services privés réservés aux personnes invitées. Cette page dit quelles données Tirelire garde, surtout quand tu relies ton compte bancaire par Enable Banking.</p>
<h2>Responsable et contact</h2>
<p>Le responsable du traitement est l'administrateur de plbls.fr. Pour toute question ou demande sur tes données : {c}.</p>
<h2>Données traitées</h2>
<ul>
<li>Ton identifiant de compte Plbls, qui sépare tes données de celles des autres.</li>
<li>Pour chaque compte bancaire relié ou importé : IBAN, BIC, nom du compte, titulaire et numéro de compte quand ils sont fournis.</li>
<li>Les opérations : dates, montant, sens (débit ou crédit), libellé et informations de paiement, nom de la contrepartie, code de catégorie du commerçant quand la banque le fournit.</li>
<li>Ce que tu en fais dans Tirelire : catégories, corrections, réglage des périodes.</li>
<li>Quand ta banque est reliée : la banque choisie, l'identifiant de session fourni par Enable Banking, sa date de fin et la date de la dernière mise à jour.</li>
</ul>
<p>Tirelire ne reçoit jamais ton mot de passe de banque : tu te connectes chez ta banque, par l'intermédiaire d'Enable Banking. Tirelire ne demande qu'un accès en lecture (soldes et opérations) et ne peut faire aucun paiement.</p>
<h2>Finalité et base légale</h2>
<p>Ces données servent uniquement à te montrer où part ton argent : répartition par catégorie, évolution, paiements réguliers. Le traitement repose sur ton accord, donné en reliant ta banque, et que tu peux retirer à tout moment.</p>
<h2>Destinataires</h2>
<ul>
<li><strong>Enable Banking Oy</strong> (Finlande), prestataire agréé de services d'information sur les comptes, qui fait le lien avec ta banque.</li>
<li><strong>L'API Recherche d'entreprises</strong> de l'État, qui reçoit seulement le nom et la commune d'un commerçant inconnu pour retrouver son activité, sans montant, date, compte ni identité.</li>
</ul>
<p>Tes données ne sont ni vendues, ni partagées avec d'autres personnes, ni utilisées pour de la publicité. Elles sont hébergées sur le serveur de plbls.fr.</p>
<h2>Durée de conservation</h2>
<p>L'accès à ta banque dure au plus 180 jours, selon la banque, puis doit être renouvelé. Les opérations restent dans Tirelire tant que tu gardes ton compte Plbls ou jusqu'à ce que tu demandes leur suppression. Délier ta banque dans Tirelire ferme la session chez Enable Banking et arrête toute lecture.</p>
<h2>Tes droits</h2>
<p>Tu peux accéder à tes données, les faire corriger ou effacer, en limiter le traitement, t'y opposer et retirer ton accord en écrivant à {c}. Tu peux aussi saisir la CNIL (<a href=\"https://www.cnil.fr\">cnil.fr</a>).</p>"
    )
}

pub fn conditions_html(adresse: Option<&str>) -> String {
    let c = contact(adresse);
    format!(
        "<p>Ces conditions s'appliquent à Tirelire, le service de suivi des dépenses de Plbls (plbls.fr).</p>
<h2>Accès</h2>
<p>Tirelire est un service privé et gratuit, réservé aux personnes à qui l'administrateur de plbls.fr a ouvert un compte et donné l'accès à Tirelire. Cet accès peut être retiré à tout moment.</p>
<h2>Liaison bancaire</h2>
<p>En reliant ta banque, tu autorises Tirelire à lire, par l'intermédiaire d'Enable Banking, les soldes et les opérations des comptes que tu choisis chez ta banque. Tu dois être titulaire de ces comptes ou autorisé à y accéder. L'accès est en lecture seule : Tirelire ne peut faire aucun paiement. Tu peux délier ta banque à tout moment dans Tirelire, ou retirer ton accord auprès de ta banque.</p>
<h2>Ce que fait le service</h2>
<p>Tirelire range tes opérations par catégorie et en tire des totaux, des comparaisons et tes paiements réguliers. Le classement est automatique et peut se tromper : les chiffres sont indicatifs et ne remplacent ni tes relevés officiels ni un conseil financier.</p>
<h2>Disponibilité</h2>
<p>Le service est fourni tel quel, sans garantie de disponibilité. La lecture de tes opérations dépend d'Enable Banking et de ta banque, qui peuvent limiter le nombre de lectures par jour ou couper l'accès.</p>
<h2>Données personnelles</h2>
<p>Le traitement de tes données est décrit dans la <a href=\"privacy\">politique de confidentialité</a>.</p>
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
