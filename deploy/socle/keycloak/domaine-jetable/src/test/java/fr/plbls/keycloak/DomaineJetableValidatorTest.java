package fr.plbls.keycloak;

import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertFalse;
import static org.junit.jupiter.api.Assertions.assertThrows;
import static org.junit.jupiter.api.Assertions.assertTrue;

import java.lang.reflect.Proxy;
import java.util.Set;
import org.junit.jupiter.api.Test;
import org.keycloak.Config;
import org.keycloak.models.UserModel;
import org.keycloak.validate.ValidationContext;

class DomaineJetableValidatorTest {

    @Test
    void parserIgnoreCommentairesLignesVidesEtNormaliseLaCasse() {
        Set<String> domaines = DomaineJetableValidator.parser("# titre\n\nOnHeb.com \r\nmailinator.com\n");
        assertEquals(Set.of("onheb.com", "mailinator.com"), domaines);
    }

    @Test
    void correspondDetecteLeDomaineEtSesSousDomaines() {
        Set<String> liste = Set.of("onheb.com");
        assertTrue(DomaineJetableValidator.correspond(liste, "onheb.com"));
        assertTrue(DomaineJetableValidator.correspond(liste, "a.b.onheb.com"));
        assertFalse(DomaineJetableValidator.correspond(liste, "gmail.com"));
        assertFalse(DomaineJetableValidator.correspond(liste, "notonheb.com"));
        assertFalse(DomaineJetableValidator.correspond(liste, "com"));
    }

    @Test
    void inchangeIgnoreLEmailDejaEnregistre() {
        UserModel utilisateur = (UserModel) Proxy.newProxyInstance(
                getClass().getClassLoader(), new Class<?>[] {UserModel.class}, (p, m, a) -> "Ancien@onheb.com");
        ValidationContext sansUtilisateur = new ValidationContext();
        ValidationContext avecUtilisateur = new ValidationContext();
        avecUtilisateur.getAttributes().put(UserModel.class.getName(), utilisateur);
        assertFalse(DomaineJetableValidator.inchange(sansUtilisateur, "ancien@onheb.com"));
        assertTrue(DomaineJetableValidator.inchange(avecUtilisateur, "ancien@onheb.com"));
        assertFalse(DomaineJetableValidator.inchange(avecUtilisateur, "autre@onheb.com"));
    }

    @Test
    void unReglageAbsentOuInvalideEstRefuseEnLeNommant() {
        for (String valeur : new String[] {null, "", "0", "-5", "abc"}) {
            Config.Scope config = (Config.Scope) Proxy.newProxyInstance(
                    getClass().getClassLoader(), new Class<?>[] {Config.Scope.class}, (p, m, a) -> valeur);
            IllegalStateException erreur = assertThrows(
                    IllegalStateException.class, () -> DomaineJetableValidator.entier(config, "taille-min"));
            assertTrue(erreur.getMessage().startsWith("spi-validator--domaine-jetable--taille-min"));
        }
    }
}
