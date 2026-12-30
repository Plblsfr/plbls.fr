package fr.plbls.keycloak;

import java.io.IOException;
import java.net.URI;
import java.net.http.HttpClient;
import java.net.http.HttpRequest;
import java.net.http.HttpResponse;
import java.time.Duration;
import java.util.HashSet;
import java.util.Locale;
import java.util.Set;
import java.util.concurrent.Executors;
import java.util.concurrent.ScheduledExecutorService;
import java.util.concurrent.TimeUnit;
import org.jboss.logging.Logger;
import org.keycloak.Config;
import org.keycloak.models.UserModel;
import org.keycloak.validate.AbstractStringValidator;
import org.keycloak.validate.ValidationContext;
import org.keycloak.validate.ValidationError;
import org.keycloak.validate.ValidatorConfig;

public class DomaineJetableValidator extends AbstractStringValidator {

    public static final String ID = "domaine-jetable";

    private static final Logger LOG = Logger.getLogger(DomaineJetableValidator.class);
    private static final String MESSAGE_DEFAUT = "Les adresses email jetables sont refusées";

    private URI listeUrl;
    private int tailleMin;
    private Duration delaiMax;
    private int rafraichissementMinutes;
    private int reessaiMinutes;
    private volatile Set<String> domaines = Set.of();
    private ScheduledExecutorService planificateur;
    private HttpClient client;

    @Override
    public String getId() {
        return ID;
    }

    @Override
    public void init(Config.Scope config) {
        listeUrl = URI.create(exiger(config, "liste-url"));
        tailleMin = entier(config, "taille-min");
        delaiMax = Duration.ofSeconds(entier(config, "delai-secondes"));
        rafraichissementMinutes = entier(config, "rafraichissement-minutes");
        reessaiMinutes = entier(config, "reessai-minutes");
        client = HttpClient.newBuilder().connectTimeout(delaiMax).build();
        planificateur = Executors.newSingleThreadScheduledExecutor(tache -> {
            Thread fil = new Thread(tache, "domaines-jetables");
            fil.setDaemon(true);
            return fil;
        });
        planificateur.execute(this::rafraichir);
    }

    static String exiger(Config.Scope config, String cle) {
        String valeur = config.get(cle);
        if (valeur == null || valeur.isBlank()) {
            throw new IllegalStateException("spi-validator--" + ID + "--" + cle + " est obligatoire");
        }
        return valeur.trim();
    }

    static int entier(Config.Scope config, String cle) {
        String valeur = exiger(config, cle);
        if (!valeur.matches("[1-9]\\d{0,8}")) {
            throw new IllegalStateException("spi-validator--" + ID + "--" + cle + " doit être un entier positif");
        }
        return Integer.parseInt(valeur);
    }

    @Override
    public void close() {
        if (planificateur != null) {
            planificateur.shutdownNow();
        }
    }

    @Override
    protected void doValidate(String valeur, String inputHint, ValidationContext context, ValidatorConfig config) {
        int arobase = valeur.lastIndexOf('@');
        if (arobase < 0 || inchange(context, valeur)) {
            return;
        }
        String domaine = valeur.substring(arobase + 1).trim().toLowerCase(Locale.ROOT);
        if (correspond(domaines, domaine)) {
            String message = config == null ? MESSAGE_DEFAUT : config.getStringOrDefault("error-message", MESSAGE_DEFAUT);
            context.addError(new ValidationError(ID, inputHint, message));
        }
    }

    static boolean inchange(ValidationContext context, String valeur) {
        return context.getAttributes().get(UserModel.class.getName()) instanceof UserModel utilisateur
                && valeur.equalsIgnoreCase(utilisateur.getEmail());
    }

    private void rafraichir() {
        long delai = rafraichissementMinutes;
        try {
            HttpRequest requete = HttpRequest.newBuilder(listeUrl).timeout(delaiMax).GET().build();
            HttpResponse<String> reponse = client.send(requete, HttpResponse.BodyHandlers.ofString());
            if (reponse.statusCode() != 200) {
                throw new IOException("HTTP " + reponse.statusCode());
            }
            Set<String> nouveaux = parser(reponse.body());
            if (nouveaux.size() < tailleMin) {
                throw new IOException("liste trop courte : " + nouveaux.size() + " domaines");
            }
            domaines = nouveaux;
            LOG.infof("Liste des domaines jetables mise à jour : %d domaines", nouveaux.size());
        } catch (InterruptedException e) {
            Thread.currentThread().interrupt();
            return;
        } catch (Exception e) {
            delai = reessaiMinutes;
            LOG.warnf(e, "Échec de la mise à jour des domaines jetables, ancienne liste conservée (%d domaines)", domaines.size());
        }
        if (!planificateur.isShutdown()) {
            planificateur.schedule(this::rafraichir, delai, TimeUnit.MINUTES);
        }
    }

    static Set<String> parser(String contenu) {
        Set<String> resultat = new HashSet<>();
        for (String ligne : contenu.split("\\R")) {
            String domaine = ligne.trim().toLowerCase(Locale.ROOT);
            if (!domaine.isEmpty() && !domaine.startsWith("#")) {
                resultat.add(domaine);
            }
        }
        return resultat;
    }

    static boolean correspond(Set<String> liste, String domaine) {
        String courant = domaine;
        while (true) {
            if (liste.contains(courant)) {
                return true;
            }
            int point = courant.indexOf('.');
            if (point < 0) {
                return false;
            }
            courant = courant.substring(point + 1);
        }
    }
}
