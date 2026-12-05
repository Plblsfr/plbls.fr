use sqlx::PgPool;

pub fn lien_present(contenu: &str, id: &str) -> bool {
    let motif = format!("#/voyages/partage/{}", id.to_lowercase());
    let bas = contenu.to_lowercase();
    bas.match_indices(&motif).any(|(i, _)| {
        bas[i + motif.len()..]
            .chars()
            .next()
            .is_none_or(|c| !(c.is_ascii_hexdigit() || c == '-'))
    })
}

pub async fn auteur_du_partage(
    pool: &PgPool,
    message: i64,
    lecteur: &str,
    voyage: &str,
) -> Result<Option<String>, sqlx::Error> {
    if !estompe_core::salons::voit_message(pool, message, lecteur).await? {
        return Ok(None);
    }
    let ligne: Option<(String, String)> =
        sqlx::query_as("SELECT content, author_id::text FROM messages WHERE id=$1")
            .bind(message)
            .fetch_optional(pool)
            .await?;
    Ok(ligne.and_then(|(contenu, auteur)| lien_present(&contenu, voyage).then_some(auteur)))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lien_exact() {
        let id = "0b5e6c1e-1111-4222-8333-444455556666";
        assert!(lien_present(
            &format!("🚗 Été · 2 jours\nhttps://e.fr/#/voyages/partage/{id}"),
            id
        ));
        assert!(lien_present(
            &format!("x #/voyages/partage/{} y", id.to_uppercase()),
            id
        ));
        assert!(!lien_present(&format!("#/voyages/partage/{id}0"), id));
        assert!(!lien_present("#/voyages/partage/", id));
        assert!(lien_present(&format!("#/voyages/partage/{id}?m=3"), id));
    }
}
