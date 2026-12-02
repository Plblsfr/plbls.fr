use std::{collections::HashMap, time::Duration};

use bollard::{
    API_DEFAULT_VERSION, Docker,
    auth::DockerCredentials,
    errors::Error,
    models::{
        ContainerCreateBody, ContainerInspectResponse, ContainerStateStatusEnum,
        ContainerStatsResponse, ContainerSummary, ContainerSummaryHealthStatusEnum,
        ContainerSummaryStateEnum, EndpointSettings, HealthConfig, HealthStatusEnum, HostConfig,
        Mount, MountPoint, MountPointTypeEnum, MountTypeEnum, NetworkConnectRequest,
        NetworkCreateRequest, NetworkingConfig, PortBinding, RestartPolicy, RestartPolicyNameEnum,
        VolumeCreateRequest,
    },
    query_parameters::{
        CreateContainerOptionsBuilder, CreateImageOptionsBuilder, DataUsageOptionsBuilder,
        ListContainersOptionsBuilder, ListImagesOptionsBuilder, ListNetworksOptions,
        LogsOptionsBuilder, RemoveContainerOptionsBuilder, RemoveImageOptionsBuilder,
        RemoveVolumeOptionsBuilder, RestartContainerOptionsBuilder, StatsOptionsBuilder,
        StopContainerOptionsBuilder,
    },
};
use futures_util::StreamExt;

use super::{
    Conteneur, DetailConteneur, Environnement, ErreurMoteur, Etat, Flux, FluxJournal, Fut,
    Identifiants, Image, Labels, LigneJournal, Montage, Moteur, PortPublie, Redemarrage, Reseau,
    Resultat, Sante, Sortie, SpecConteneur, SpecEphemere, StatsConteneur, TypeMontage, Volume,
};

pub struct MoteurDocker(Docker);

const DELAI_REQUETE: u64 = 120;
const SONDAGE_EPHEMERE: Duration = Duration::from_secs(2);
const LIGNES_EPHEMERE: &str = "50";

impl MoteurDocker {
    pub fn connecter(socket: &str) -> Result<Self, String> {
        Docker::connect_with_unix(socket, DELAI_REQUETE, API_DEFAULT_VERSION)
            .map(Self)
            .map_err(|e| format!("socket Docker {socket} : {e}"))
    }
}

fn erreur(e: Error) -> ErreurMoteur {
    match e {
        Error::DockerResponseServerError {
            status_code,
            message,
        } => match status_code {
            404 => ErreurMoteur::Introuvable(message),
            409 => ErreurMoteur::Conflit(message),
            400 => ErreurMoteur::Invalide(message),
            _ => ErreurMoteur::Indisponible(format!("HTTP {status_code} : {message}")),
        },
        e => ErreurMoteur::Indisponible(e.to_string()),
    }
}

fn labels(h: Option<HashMap<String, String>>) -> Labels {
    h.unwrap_or_default().into_iter().collect()
}

fn etat_resume(e: Option<ContainerSummaryStateEnum>) -> Etat {
    match e {
        Some(ContainerSummaryStateEnum::CREATED) => Etat::Cree,
        Some(ContainerSummaryStateEnum::RUNNING) => Etat::EnCours,
        Some(ContainerSummaryStateEnum::PAUSED) => Etat::EnPause,
        Some(ContainerSummaryStateEnum::RESTARTING) => Etat::Redemarrage,
        Some(ContainerSummaryStateEnum::EXITED) => Etat::Arrete,
        Some(ContainerSummaryStateEnum::REMOVING) => Etat::Suppression,
        Some(ContainerSummaryStateEnum::DEAD) => Etat::Mort,
        _ => Etat::Inconnu,
    }
}

fn etat_detail(e: Option<ContainerStateStatusEnum>) -> Etat {
    match e {
        Some(ContainerStateStatusEnum::CREATED) => Etat::Cree,
        Some(ContainerStateStatusEnum::RUNNING) => Etat::EnCours,
        Some(ContainerStateStatusEnum::PAUSED) => Etat::EnPause,
        Some(ContainerStateStatusEnum::RESTARTING) => Etat::Redemarrage,
        Some(ContainerStateStatusEnum::EXITED) => Etat::Arrete,
        Some(ContainerStateStatusEnum::REMOVING) => Etat::Suppression,
        Some(ContainerStateStatusEnum::DEAD) => Etat::Mort,
        _ => Etat::Inconnu,
    }
}

fn sante_statut(statut: &str) -> Option<Sante> {
    if statut.contains("(unhealthy)") {
        Some(Sante::Malsaine)
    } else if statut.contains("(healthy)") {
        Some(Sante::Saine)
    } else if statut.contains("(health: starting)") {
        Some(Sante::Demarrage)
    } else {
        None
    }
}

fn montage(m: MountPoint) -> Montage {
    let genre = match m.typ {
        Some(MountPointTypeEnum::VOLUME) => TypeMontage::Volume,
        Some(MountPointTypeEnum::BIND) => TypeMontage::Hote,
        _ => TypeMontage::Autre,
    };
    let source = match genre {
        TypeMontage::Volume => m.name.or(m.source),
        _ => m.source,
    };
    Montage {
        genre,
        source: source.unwrap_or_default(),
        cible: m.destination.unwrap_or_default(),
        lecture_seule: m.rw == Some(false),
    }
}

fn nom_conteneur(n: Option<String>) -> String {
    n.unwrap_or_default().trim_start_matches('/').to_string()
}

fn resume(c: ContainerSummary) -> Conteneur {
    let statut = c.status.unwrap_or_default();
    let sante = match c.health.and_then(|h| h.status) {
        Some(ContainerSummaryHealthStatusEnum::HEALTHY) => Some(Sante::Saine),
        Some(ContainerSummaryHealthStatusEnum::UNHEALTHY) => Some(Sante::Malsaine),
        Some(ContainerSummaryHealthStatusEnum::STARTING) => Some(Sante::Demarrage),
        _ => sante_statut(&statut),
    };
    let mut reseaux: Vec<String> = c
        .network_settings
        .and_then(|n| n.networks)
        .unwrap_or_default()
        .into_keys()
        .collect();
    reseaux.sort();
    Conteneur {
        id: c.id.unwrap_or_default(),
        nom: nom_conteneur(c.names.and_then(|n| n.into_iter().next())),
        image: c.image.unwrap_or_default(),
        etat: etat_resume(c.state),
        statut,
        sante,
        cree: c.created.unwrap_or_default(),
        labels: labels(c.labels),
        reseaux,
        montages: c
            .mounts
            .unwrap_or_default()
            .into_iter()
            .map(montage)
            .collect(),
        ports: c
            .ports
            .unwrap_or_default()
            .into_iter()
            .filter_map(|p| {
                Some(PortPublie {
                    hote: p.public_port?,
                    ip: p.ip.unwrap_or_default(),
                    conteneur: p.private_port,
                    protocole: p.typ.map(|t| t.to_string()).unwrap_or_default(),
                })
            })
            .collect(),
    }
}

fn detail(d: ContainerInspectResponse) -> DetailConteneur {
    let etat = d.state.unwrap_or_default();
    let config = d.config.unwrap_or_default();
    let hote = d.host_config.unwrap_or_default();
    let sante = match etat.health.and_then(|h| h.status) {
        Some(HealthStatusEnum::HEALTHY) => Some(Sante::Saine),
        Some(HealthStatusEnum::UNHEALTHY) => Some(Sante::Malsaine),
        Some(HealthStatusEnum::STARTING) => Some(Sante::Demarrage),
        _ => None,
    };
    let points = d
        .network_settings
        .and_then(|n| n.networks)
        .unwrap_or_default();
    let mut reseaux: Vec<String> = points.keys().cloned().collect();
    reseaux.sort();
    let adresses = points
        .into_iter()
        .filter_map(|(r, p)| Some((r, p.ip_address.filter(|a| !a.is_empty())?)))
        .collect();
    let ports = hote
        .port_bindings
        .unwrap_or_default()
        .into_iter()
        .flat_map(|(cle, liaisons)| {
            let (port, protocole) = cle.split_once('/').unwrap_or((&cle, "tcp"));
            let conteneur: u16 = port.parse().unwrap_or_default();
            let protocole = protocole.to_string();
            liaisons
                .unwrap_or_default()
                .into_iter()
                .filter_map(move |l| {
                    Some(PortPublie {
                        hote: l.host_port?.parse().ok()?,
                        ip: l.host_ip.unwrap_or_default(),
                        conteneur,
                        protocole: protocole.clone(),
                    })
                })
        })
        .collect();
    let horodatage = |t: Option<String>| t.filter(|t| !t.starts_with("0001-"));
    DetailConteneur {
        conteneur: Conteneur {
            id: d.id.unwrap_or_default(),
            nom: nom_conteneur(d.name),
            image: config.image.unwrap_or_default(),
            etat: etat_detail(etat.status),
            statut: etat.status.map(|s| s.to_string()).unwrap_or_default(),
            sante,
            cree: d.created.map(|c| c.unix_timestamp()).unwrap_or_default(),
            labels: labels(config.labels),
            reseaux,
            montages: d
                .mounts
                .unwrap_or_default()
                .into_iter()
                .map(montage)
                .collect(),
            ports,
        },
        commande: config.cmd.unwrap_or_default(),
        demarre_le: horodatage(etat.started_at),
        arrete_le: horodatage(etat.finished_at),
        code_sortie: etat.exit_code,
        redemarrages: d.restart_count.unwrap_or_default(),
        oom: etat.oom_killed.unwrap_or_default(),
        politique_redemarrage: hote
            .restart_policy
            .and_then(|r| r.name)
            .map(|n| n.to_string())
            .unwrap_or_default(),
        adresses,
        env: Environnement(
            config
                .env
                .unwrap_or_default()
                .into_iter()
                .map(|l| match l.split_once('=') {
                    Some((k, v)) => (k.to_string(), v.to_string()),
                    None => (l, String::new()),
                })
                .collect(),
        ),
    }
}

fn stats_de(r: ContainerStatsResponse) -> StatsConteneur {
    let cpu = r.cpu_stats.unwrap_or_default();
    let memoire = r.memory_stats.unwrap_or_default();
    let usage = memoire.usage.unwrap_or_default();
    let detail = memoire.stats.unwrap_or_default();
    let cache = ["total_inactive_file", "inactive_file"]
        .iter()
        .find_map(|k| detail.get(*k).copied())
        .unwrap_or_default();
    let reseaux = r.networks.unwrap_or_default();
    let somme = |f: fn(&bollard::models::ContainerNetworkStats) -> Option<u64>| {
        reseaux.values().filter_map(f).sum::<u64>()
    };
    let bloc = r
        .blkio_stats
        .and_then(|b| b.io_service_bytes_recursive)
        .unwrap_or_default();
    let octets = |op: &str| {
        bloc.iter()
            .filter(|e| e.op.as_deref().is_some_and(|o| o.eq_ignore_ascii_case(op)))
            .filter_map(|e| e.value)
            .sum::<u64>()
    };
    let usage_cpu = cpu.cpu_usage.unwrap_or_default();
    StatsConteneur {
        cpus: cpu.online_cpus.filter(|n| *n > 0).unwrap_or_else(|| {
            usage_cpu
                .percpu_usage
                .as_ref()
                .map_or(1, |v| u32::try_from(v.len()).unwrap_or(1).max(1))
        }),
        cpu_total: usage_cpu.total_usage.unwrap_or_default(),
        cpu_systeme: cpu.system_cpu_usage.unwrap_or_default(),
        memoire: usage,
        memoire_cache: cache,
        memoire_limite: memoire.limit.unwrap_or_default(),
        reseau_rx: somme(|n| n.rx_bytes),
        reseau_tx: somme(|n| n.tx_bytes),
        bloc_lecture: octets("read"),
        bloc_ecriture: octets("write"),
    }
}

fn nanos(d: Duration) -> i64 {
    i64::try_from(d.as_nanos()).unwrap_or(i64::MAX)
}

fn secondes(d: Duration) -> i32 {
    i32::try_from(d.as_secs()).unwrap_or(i32::MAX)
}

fn corps(spec: &SpecConteneur) -> ContainerCreateBody {
    let mut liaisons: HashMap<String, Option<Vec<PortBinding>>> = HashMap::new();
    for p in &spec.ports {
        liaisons
            .entry(format!("{}/{}", p.conteneur, p.protocole))
            .or_insert_with(|| Some(vec![]))
            .get_or_insert_with(Vec::new)
            .push(PortBinding {
                host_ip: Some(p.ip.clone()),
                host_port: Some(p.hote.to_string()),
            });
    }
    let montages = montages(&spec.montages);
    let politique = match spec.redemarrage {
        Redemarrage::Jamais => RestartPolicyNameEnum::NO,
        Redemarrage::Toujours => RestartPolicyNameEnum::ALWAYS,
        Redemarrage::SaufArret => RestartPolicyNameEnum::UNLESS_STOPPED,
        Redemarrage::EnEchec => RestartPolicyNameEnum::ON_FAILURE,
    };
    let reseaux = spec.reseaux.first().map(|r| NetworkingConfig {
        endpoints_config: Some(HashMap::from([(r.clone(), point_terminaison(spec))])),
    });
    ContainerCreateBody {
        image: Some(spec.image.clone()),
        cmd: spec.commande.clone(),
        user: spec.utilisateur.clone(),
        env: Some(spec.env.iter().map(|(k, v)| format!("{k}={v}")).collect()),
        labels: Some(spec.labels.clone().into_iter().collect()),
        exposed_ports: Some(liaisons.keys().cloned().collect()),
        stop_timeout: Some(spec.delai_arret.as_secs().try_into().unwrap_or(i64::MAX)),
        healthcheck: spec.healthcheck.as_ref().map(|h| HealthConfig {
            test: Some(h.test.clone()),
            interval: Some(nanos(h.intervalle)),
            timeout: Some(nanos(h.delai)),
            retries: Some(h.essais.into()),
            start_period: Some(nanos(h.demarrage)),
            start_interval: None,
        }),
        host_config: Some(HostConfig {
            port_bindings: Some(liaisons),
            mounts: Some(montages),
            restart_policy: Some(RestartPolicy {
                name: Some(politique),
                maximum_retry_count: None,
            }),
            network_mode: spec.reseaux.first().cloned(),
            cap_add: (!spec.cap_add.is_empty()).then(|| spec.cap_add.clone()),
            cap_drop: (!spec.cap_drop.is_empty()).then(|| spec.cap_drop.clone()),
            readonly_rootfs: spec.racine_lecture_seule.then_some(true),
            security_opt: spec
                .sans_nouveaux_privileges
                .then(|| vec!["no-new-privileges:true".to_string()]),
            tmpfs: (!spec.tmpfs.is_empty()).then(|| spec.tmpfs.clone().into_iter().collect()),
            ..Default::default()
        }),
        networking_config: reseaux,
        ..Default::default()
    }
}

fn montages(liste: &[Montage]) -> Vec<Mount> {
    liste
        .iter()
        .map(|m| Mount {
            target: Some(m.cible.clone()),
            source: Some(m.source.clone()),
            typ: Some(match m.genre {
                TypeMontage::Hote => MountTypeEnum::BIND,
                _ => MountTypeEnum::VOLUME,
            }),
            read_only: Some(m.lecture_seule),
            ..Default::default()
        })
        .collect()
}

fn corps_ephemere(spec: &SpecEphemere) -> ContainerCreateBody {
    let mut labels = spec.labels.clone();
    labels
        .entry(super::LABEL_EPHEMERE.into())
        .or_insert_with(|| "sauvegarde".into());
    ContainerCreateBody {
        image: Some(spec.image.clone()),
        cmd: Some(spec.commande.clone()),
        env: Some(spec.env.iter().map(|(k, v)| format!("{k}={v}")).collect()),
        labels: Some(labels.into_iter().collect()),
        host_config: Some(HostConfig {
            mounts: Some(montages(&spec.montages)),
            network_mode: Some(spec.reseau.clone().unwrap_or_else(|| "none".into())),
            restart_policy: Some(RestartPolicy {
                name: Some(RestartPolicyNameEnum::NO),
                maximum_retry_count: None,
            }),
            ..Default::default()
        }),
        ..Default::default()
    }
}

impl MoteurDocker {
    async fn image_presente(&self, reference: &str) -> Resultat<bool> {
        match self.0.inspect_image(reference).await {
            Ok(_) => Ok(true),
            Err(Error::DockerResponseServerError {
                status_code: 404, ..
            }) => Ok(false),
            Err(e) => Err(erreur(e)),
        }
    }

    async fn attendre_fin(&self, id: &str, delai: Duration) -> Resultat<i64> {
        let fin = tokio::time::Instant::now() + delai;
        loop {
            let d = self.0.inspect_container(id, None).await.map_err(erreur)?;
            let etat = d.state.unwrap_or_default();
            if matches!(
                etat.status,
                Some(ContainerStateStatusEnum::EXITED | ContainerStateStatusEnum::DEAD)
            ) {
                return Ok(etat.exit_code.unwrap_or(-1));
            }
            if tokio::time::Instant::now() >= fin {
                return Err(ErreurMoteur::Indisponible(format!(
                    "délai de {} s dépassé",
                    delai.as_secs()
                )));
            }
            tokio::time::sleep(SONDAGE_EPHEMERE).await;
        }
    }

    async fn fin_du_journal(&self, id: &str) -> Vec<String> {
        let o = LogsOptionsBuilder::new()
            .stdout(true)
            .stderr(true)
            .tail(LIGNES_EPHEMERE)
            .build();
        let mut flux = self.0.logs(id, Some(o));
        let mut sortie = vec![];
        while let Some(Ok(m)) = flux.next().await {
            lignes(&m.into_bytes(), &mut sortie);
        }
        sortie
    }

    async fn derouler(&self, id: &str, spec: &SpecEphemere) -> Resultat<Sortie> {
        sans_reponse(self.0.start_container(id, None).await)?;
        let code = self.attendre_fin(id, spec.delai).await?;
        Ok(Sortie {
            code,
            journal: self.fin_du_journal(id).await,
        })
    }
}

fn point_terminaison(spec: &SpecConteneur) -> EndpointSettings {
    EndpointSettings {
        aliases: (!spec.alias.is_empty()).then(|| spec.alias.clone()),
        ..Default::default()
    }
}

fn identifiants_docker(i: &Identifiants) -> DockerCredentials {
    DockerCredentials {
        username: Some(i.utilisateur.clone()),
        password: Some(i.jeton.as_str().to_string()),
        serveraddress: Some(i.serveur.clone()),
        ..Default::default()
    }
}

fn sans_reponse<T>(r: Result<T, Error>) -> Resultat<()> {
    r.map(|_| ()).map_err(erreur)
}

fn lignes(sortie: &[u8], dest: &mut Vec<String>) {
    for l in String::from_utf8_lossy(sortie).split('\n') {
        let l = l.trim_end_matches('\r');
        if !l.is_empty() {
            dest.push(l.to_string());
        }
    }
}

fn lignes_suivies(o: bollard::container::LogOutput) -> Vec<Resultat<LigneJournal>> {
    let (flux, octets) = match o {
        bollard::container::LogOutput::StdErr { message } => (Flux::Erreur, message),
        bollard::container::LogOutput::StdOut { message }
        | bollard::container::LogOutput::Console { message } => (Flux::Sortie, message),
        bollard::container::LogOutput::StdIn { .. } => return vec![],
    };
    let mut l = vec![];
    lignes(&octets, &mut l);
    l.iter()
        .filter_map(|l| LigneJournal::horodatee(l, flux))
        .map(Ok)
        .collect()
}

impl Moteur for MoteurDocker {
    fn conteneurs(&self) -> Fut<'_, Vec<Conteneur>> {
        Box::pin(async move {
            let o = ListContainersOptionsBuilder::new().all(true).build();
            let liste = self.0.list_containers(Some(o)).await.map_err(erreur)?;
            Ok(liste.into_iter().map(resume).collect())
        })
    }

    fn inspecter<'a>(&'a self, id: &'a str) -> Fut<'a, DetailConteneur> {
        Box::pin(async move {
            self.0
                .inspect_container(id, None)
                .await
                .map(detail)
                .map_err(erreur)
        })
    }

    fn creer<'a>(&'a self, spec: &'a SpecConteneur) -> Fut<'a, String> {
        Box::pin(async move {
            let o = CreateContainerOptionsBuilder::new().name(&spec.nom).build();
            let r = self
                .0
                .create_container(Some(o), corps(spec))
                .await
                .map_err(erreur)?;
            for reseau in spec.reseaux.iter().skip(1) {
                let connexion = NetworkConnectRequest {
                    container: r.id.clone(),
                    endpoint_config: Some(point_terminaison(spec)),
                };
                if let Err(e) = self.0.connect_network(reseau, connexion).await {
                    self.0
                        .remove_container(
                            &r.id,
                            Some(RemoveContainerOptionsBuilder::new().force(true).build()),
                        )
                        .await
                        .ok();
                    return Err(erreur(e));
                }
            }
            Ok(r.id)
        })
    }

    fn demarrer<'a>(&'a self, id: &'a str) -> Fut<'a, ()> {
        Box::pin(async move { sans_reponse(self.0.start_container(id, None).await) })
    }

    fn arreter<'a>(&'a self, id: &'a str, delai: Duration) -> Fut<'a, ()> {
        Box::pin(async move {
            let o = StopContainerOptionsBuilder::new()
                .t(secondes(delai))
                .build();
            match self.0.stop_container(id, Some(o)).await {
                Err(Error::DockerResponseServerError {
                    status_code: 304, ..
                }) => Ok(()),
                r => sans_reponse(r),
            }
        })
    }

    fn redemarrer<'a>(&'a self, id: &'a str, delai: Duration) -> Fut<'a, ()> {
        Box::pin(async move {
            let o = RestartContainerOptionsBuilder::new()
                .t(secondes(delai))
                .build();
            sans_reponse(self.0.restart_container(id, Some(o)).await)
        })
    }

    fn supprimer<'a>(&'a self, id: &'a str, forcer: bool) -> Fut<'a, ()> {
        Box::pin(async move {
            let o = RemoveContainerOptionsBuilder::new().force(forcer).build();
            sans_reponse(self.0.remove_container(id, Some(o)).await)
        })
    }

    fn tirer<'a>(
        &'a self,
        image: &'a str,
        tag: &'a str,
        auth: Option<&'a Identifiants>,
    ) -> Fut<'a, ()> {
        Box::pin(async move {
            let o = CreateImageOptionsBuilder::new()
                .from_image(image)
                .tag(tag)
                .build();
            let mut flux = self
                .0
                .create_image(Some(o), None, auth.map(identifiants_docker));
            while let Some(etape) = flux.next().await {
                let etape = etape.map_err(erreur)?;
                if let Some(e) = etape.error_detail.and_then(|d| d.message) {
                    return Err(ErreurMoteur::Indisponible(e));
                }
            }
            Ok(())
        })
    }

    fn images(&self) -> Fut<'_, Vec<Image>> {
        Box::pin(async move {
            let o = ListImagesOptionsBuilder::new().build();
            let liste = self.0.list_images(Some(o)).await.map_err(erreur)?;
            Ok(liste
                .into_iter()
                .map(|i| Image {
                    id: i.id,
                    tags: i.repo_tags,
                    taille: i.size,
                    cree: i.created,
                    conteneurs: i.containers,
                    digests: i.repo_digests,
                })
                .collect())
        })
    }

    fn supprimer_image<'a>(&'a self, reference: &'a str) -> Fut<'a, ()> {
        Box::pin(async move {
            let o = RemoveImageOptionsBuilder::new().force(false).build();
            sans_reponse(self.0.remove_image(reference, Some(o), None).await)
        })
    }

    fn creer_volume<'a>(&'a self, nom: &'a str, labels: &'a Labels) -> Fut<'a, Volume> {
        Box::pin(async move {
            let v = self
                .0
                .create_volume(VolumeCreateRequest {
                    name: Some(nom.into()),
                    labels: Some(labels.clone().into_iter().collect()),
                    ..Default::default()
                })
                .await
                .map_err(erreur)?;
            Ok(volume(v, None))
        })
    }

    fn volumes(&self) -> Fut<'_, Vec<Volume>> {
        Box::pin(async move {
            let liste = self
                .0
                .list_volumes(None::<bollard::query_parameters::ListVolumesOptions>)
                .await
                .map_err(erreur)?;
            let o = DataUsageOptionsBuilder::new()
                ._type(vec!["volume".into()])
                .build();
            let tailles: HashMap<String, i64> = match self.0.df(Some(o)).await {
                Ok(u) => u
                    .volumes_disk_usage
                    .and_then(|v| v.items)
                    .unwrap_or_default()
                    .iter()
                    .filter_map(|i| {
                        Some((
                            i["Name"].as_str()?.to_string(),
                            i["UsageData"]["Size"].as_i64()?,
                        ))
                    })
                    .collect(),
                Err(e) => {
                    tracing::warn!("taille des volumes indisponible : {e}");
                    HashMap::new()
                }
            };
            Ok(liste
                .volumes
                .unwrap_or_default()
                .into_iter()
                .map(|v| {
                    let t = tailles.get(&v.name).copied().filter(|t| *t >= 0);
                    volume(v, t)
                })
                .collect())
        })
    }

    fn supprimer_volume<'a>(&'a self, nom: &'a str) -> Fut<'a, ()> {
        Box::pin(async move {
            let filtre = HashMap::from([("volume", vec![nom])]);
            let o = ListContainersOptionsBuilder::new()
                .all(true)
                .filters(&filtre)
                .build();
            let montes = self.0.list_containers(Some(o)).await.map_err(erreur)?;
            if let Some(c) = montes.into_iter().next() {
                return Err(ErreurMoteur::Conflit(format!(
                    "volume {nom} monté par {}",
                    nom_conteneur(c.names.and_then(|n| n.into_iter().next()))
                )));
            }
            let o = RemoveVolumeOptionsBuilder::new().force(false).build();
            sans_reponse(self.0.remove_volume(nom, Some(o)).await)
        })
    }

    fn creer_reseau<'a>(
        &'a self,
        nom: &'a str,
        interne: bool,
        labels: &'a Labels,
    ) -> Fut<'a, Reseau> {
        Box::pin(async move {
            let r = self
                .0
                .create_network(NetworkCreateRequest {
                    name: nom.into(),
                    driver: Some("bridge".into()),
                    internal: Some(interne),
                    labels: Some(labels.clone().into_iter().collect()),
                    ..Default::default()
                })
                .await
                .map_err(erreur)?;
            Ok(Reseau {
                id: r.id,
                nom: nom.into(),
                pilote: "bridge".into(),
                interne,
                labels: labels.clone(),
            })
        })
    }

    fn reseaux(&self) -> Fut<'_, Vec<Reseau>> {
        Box::pin(async move {
            let liste = self
                .0
                .list_networks(None::<ListNetworksOptions>)
                .await
                .map_err(erreur)?;
            Ok(liste
                .into_iter()
                .map(|n| Reseau {
                    id: n.id.unwrap_or_default(),
                    nom: n.name.unwrap_or_default(),
                    pilote: n.driver.unwrap_or_default(),
                    interne: n.internal.unwrap_or_default(),
                    labels: labels(n.labels),
                })
                .collect())
        })
    }

    fn connecter<'a>(&'a self, reseau: &'a str, conteneur: &'a str) -> Fut<'a, ()> {
        Box::pin(async move {
            let connexion = NetworkConnectRequest {
                container: conteneur.into(),
                endpoint_config: None,
            };
            sans_reponse(self.0.connect_network(reseau, connexion).await)
        })
    }

    fn epingler<'a>(&'a self, image: &'a str, tag: &'a str) -> Fut<'a, String> {
        Box::pin(async move {
            let i = self
                .0
                .inspect_image(&super::reference(image, tag))
                .await
                .map_err(erreur)?;
            let prefixe = format!("{image}@");
            i.repo_digests
                .unwrap_or_default()
                .into_iter()
                .find(|d| d.starts_with(&prefixe))
                .or(i.id)
                .ok_or_else(|| ErreurMoteur::Invalide(format!("image {image}:{tag} sans digest")))
        })
    }

    fn journaux<'a>(&'a self, id: &'a str, depuis: i64) -> Fut<'a, Vec<String>> {
        Box::pin(async move {
            let o = LogsOptionsBuilder::new()
                .stdout(true)
                .stderr(true)
                .timestamps(true)
                .since(i32::try_from(depuis).unwrap_or(i32::MAX))
                .build();
            let mut flux = self.0.logs(id, Some(o));
            let mut sortie = vec![];
            while let Some(m) = flux.next().await {
                lignes(&m.map_err(erreur)?.into_bytes(), &mut sortie);
            }
            Ok(sortie)
        })
    }

    fn suivre_journaux<'a>(&'a self, id: &'a str, depuis: i64) -> FluxJournal<'a> {
        let o = LogsOptionsBuilder::new()
            .follow(true)
            .stdout(true)
            .stderr(true)
            .timestamps(true)
            .since(i32::try_from(depuis.max(0)).unwrap_or(i32::MAX))
            .build();
        Box::pin(self.0.logs(id, Some(o)).flat_map(|r| {
            futures_util::stream::iter(match r {
                Ok(o) => lignes_suivies(o),
                Err(e) => vec![Err(erreur(e))],
            })
        }))
    }

    fn executer<'a>(&'a self, spec: &'a SpecEphemere) -> Fut<'a, Sortie> {
        Box::pin(async move {
            if !self.image_presente(&spec.image).await? {
                let (image, tag) = super::decouper_image(&spec.image);
                self.tirer(image, tag, None).await?;
            }
            let o = CreateContainerOptionsBuilder::new().name(&spec.nom).build();
            let id = self
                .0
                .create_container(Some(o), corps_ephemere(spec))
                .await
                .map_err(erreur)?
                .id;
            let r = self.derouler(&id, spec).await;
            let o = RemoveContainerOptionsBuilder::new().force(true).build();
            if let Err(e) = self.0.remove_container(&id, Some(o)).await {
                tracing::warn!("conteneur éphémère {} non supprimé : {e}", spec.nom);
            }
            r
        })
    }

    fn mettre_en_pause<'a>(&'a self, id: &'a str) -> Fut<'a, ()> {
        Box::pin(async move { sans_reponse(self.0.pause_container(id).await) })
    }

    fn reprendre<'a>(&'a self, id: &'a str) -> Fut<'a, ()> {
        Box::pin(async move { sans_reponse(self.0.unpause_container(id).await) })
    }

    fn stats<'a>(&'a self, id: &'a str) -> Fut<'a, StatsConteneur> {
        Box::pin(async move {
            let o = StatsOptionsBuilder::new()
                .stream(false)
                .one_shot(true)
                .build();
            let mut flux = self.0.stats(id, Some(o));
            match flux.next().await {
                Some(r) => Ok(stats_de(r.map_err(erreur)?)),
                None => Err(ErreurMoteur::Indisponible(format!(
                    "statistiques de {id} vides"
                ))),
            }
        })
    }
}

fn volume(v: bollard::models::Volume, taille: Option<i64>) -> Volume {
    Volume {
        taille: taille.or(v.usage_data.map(|u| u.size).filter(|t| *t >= 0)),
        nom: v.name,
        pilote: v.driver,
        point_montage: v.mountpoint,
        labels: v.labels.into_iter().collect(),
        cree: v.created_at.and_then(|c| {
            chrono::DateTime::from_timestamp(c.unix_timestamp(), 0).map(|d| d.to_rfc3339())
        }),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn spec() -> SpecConteneur {
        SpecConteneur {
            nom: "quai-web".into(),
            image: "nginx:1.27".into(),
            commande: Some(vec!["nginx".into(), "-g".into(), "daemon off;".into()]),
            env: vec![("A".into(), "1".into())],
            labels: Labels::from([(super::super::LABEL_SERVICE.into(), "web".into())]),
            montages: vec![Montage {
                genre: TypeMontage::Volume,
                source: "donnees".into(),
                cible: "/data".into(),
                lecture_seule: true,
            }],
            reseaux: vec!["front".into(), "back".into()],
            alias: vec!["web".into()],
            ports: vec![PortPublie {
                ip: "127.0.0.1".into(),
                hote: 8080,
                conteneur: 80,
                protocole: "tcp".into(),
            }],
            healthcheck: Some(super::super::Healthcheck {
                test: vec!["CMD".into(), "true".into()],
                intervalle: Duration::from_secs(10),
                delai: Duration::from_secs(3),
                essais: 3,
                demarrage: Duration::from_secs(5),
            }),
            redemarrage: Redemarrage::SaufArret,
            delai_arret: Duration::from_secs(20),
            utilisateur: None,
            cap_add: vec![],
            cap_drop: vec![],
            sans_nouveaux_privileges: false,
            racine_lecture_seule: false,
            tmpfs: Default::default(),
        }
    }

    #[test]
    fn corps_de_creation() {
        let c = corps(&spec());
        assert_eq!(c.image.as_deref(), Some("nginx:1.27"));
        assert_eq!(c.env, Some(vec!["A=1".to_string()]));
        assert_eq!(c.stop_timeout, Some(20));
        let h = c.host_config.unwrap();
        assert_eq!(h.network_mode.as_deref(), Some("front"));
        let p = h.port_bindings.unwrap();
        let l = p["80/tcp"].as_ref().unwrap();
        assert_eq!(l[0].host_ip.as_deref(), Some("127.0.0.1"));
        assert_eq!(l[0].host_port.as_deref(), Some("8080"));
        let m = &h.mounts.unwrap()[0];
        assert_eq!(m.typ, Some(MountTypeEnum::VOLUME));
        assert_eq!(m.read_only, Some(true));
        assert_eq!(
            h.restart_policy.unwrap().name,
            Some(RestartPolicyNameEnum::UNLESS_STOPPED)
        );
        let hc = c.healthcheck.unwrap();
        assert_eq!(hc.interval, Some(10_000_000_000));
        let r = c.networking_config.unwrap().endpoints_config.unwrap();
        assert_eq!(r.keys().collect::<Vec<_>>(), ["front"]);
        assert_eq!(r["front"].aliases, Some(vec!["web".to_string()]));
        let mut s = spec();
        s.alias = vec!["web".into(), "redis".into()];
        let r = corps(&s)
            .networking_config
            .unwrap()
            .endpoints_config
            .unwrap();
        assert_eq!(
            r["front"].aliases,
            Some(vec!["web".to_string(), "redis".to_string()])
        );
        assert_eq!(c.user, None);
        assert_eq!(
            (h.cap_add, h.cap_drop, h.readonly_rootfs),
            (None, None, None)
        );
        assert_eq!((h.security_opt, h.tmpfs), (None, None));
    }

    #[test]
    fn corps_durci() {
        let mut s = spec();
        s.utilisateur = Some("1000:1000".into());
        s.cap_drop = vec!["ALL".into()];
        s.cap_add = vec!["NET_BIND_SERVICE".into()];
        s.sans_nouveaux_privileges = true;
        s.racine_lecture_seule = true;
        s.tmpfs = [
            ("/tmp".to_string(), "size=64m".to_string()),
            ("/run".to_string(), String::new()),
        ]
        .into();
        for p in [8081, 8082] {
            s.ports.push(PortPublie {
                ip: "0.0.0.0".into(),
                hote: p,
                conteneur: p,
                protocole: "udp".into(),
            });
        }
        let c = corps(&s);
        assert_eq!(c.user.as_deref(), Some("1000:1000"));
        let ports = c.exposed_ports.unwrap();
        assert!(ports.contains(&"8081/udp".to_string()) && ports.contains(&"8082/udp".to_string()));
        let h = c.host_config.unwrap();
        assert_eq!(h.cap_drop, Some(vec!["ALL".to_string()]));
        assert_eq!(h.cap_add, Some(vec!["NET_BIND_SERVICE".to_string()]));
        assert_eq!(h.readonly_rootfs, Some(true));
        assert_eq!(
            h.security_opt,
            Some(vec!["no-new-privileges:true".to_string()])
        );
        let t = h.tmpfs.unwrap();
        assert_eq!(t["/tmp"], "size=64m");
        assert_eq!(t["/run"], "");
        assert_eq!(
            h.port_bindings.unwrap()["8082/udp"].as_ref().unwrap()[0]
                .host_port
                .as_deref(),
            Some("8082")
        );
    }

    #[test]
    fn corps_d_un_conteneur_ephemere() {
        let c = corps_ephemere(&SpecEphemere {
            nom: "quai-sauvegarde-x".into(),
            image: "alpine:3.21".into(),
            commande: vec!["tar".into(), "-cf".into(), "/transit/v.tar".into()],
            env: vec![("PGPASSWORD".into(), "s".into())],
            labels: Labels::new(),
            montages: vec![Montage {
                genre: TypeMontage::Hote,
                source: "/var/lib/quai/sauvegardes/executions/1".into(),
                cible: "/transit".into(),
                lecture_seule: false,
            }],
            reseau: None,
            delai: Duration::from_secs(60),
        });
        assert_eq!(
            c.labels
                .unwrap()
                .get(super::super::LABEL_EPHEMERE)
                .map(String::as_str),
            Some("sauvegarde")
        );
        assert_eq!(c.env, Some(vec!["PGPASSWORD=s".to_string()]));
        let h = c.host_config.unwrap();
        assert_eq!(h.network_mode.as_deref(), Some("none"));
        assert_eq!(h.mounts.unwrap()[0].typ, Some(MountTypeEnum::BIND));
    }

    #[test]
    fn identifiants_passes_a_docker() {
        let c = identifiants_docker(&Identifiants {
            serveur: "ghcr.io".into(),
            utilisateur: "octo".into(),
            jeton: "ghp_x".to_string().into(),
        });
        assert_eq!(c.username.as_deref(), Some("octo"));
        assert_eq!(c.password.as_deref(), Some("ghp_x"));
        assert_eq!(c.serveraddress.as_deref(), Some("ghcr.io"));
        assert!(c.auth.is_none() && c.identitytoken.is_none());
    }

    #[test]
    fn statistiques_d_un_conteneur() {
        let r: ContainerStatsResponse = serde_json::from_value(serde_json::json!({
            "cpu_stats": {"cpu_usage": {"total_usage": 5_000_000_000u64}, "system_cpu_usage": 90_000_000_000u64, "online_cpus": 4},
            "memory_stats": {"usage": 300, "limit": 1000, "stats": {"inactive_file": 100, "anon": 150}},
            "networks": {"eth0": {"rx_bytes": 10, "tx_bytes": 20}, "eth1": {"rx_bytes": 1, "tx_bytes": 2}},
            "blkio_stats": {"io_service_bytes_recursive": [
                {"major": 8, "minor": 0, "op": "read", "value": 4096},
                {"major": 8, "minor": 0, "op": "write", "value": 512},
                {"major": 8, "minor": 16, "op": "Read", "value": 4},
            ]},
        }))
        .unwrap();
        assert_eq!(
            stats_de(r),
            StatsConteneur {
                cpu_total: 5_000_000_000,
                cpu_systeme: 90_000_000_000,
                cpus: 4,
                memoire: 300,
                memoire_cache: 100,
                memoire_limite: 1000,
                reseau_rx: 11,
                reseau_tx: 22,
                bloc_lecture: 4100,
                bloc_ecriture: 512,
            }
        );
        let v1: ContainerStatsResponse = serde_json::from_value(serde_json::json!({
            "cpu_stats": {"cpu_usage": {"total_usage": 1, "percpu_usage": [1, 0]}, "system_cpu_usage": 2},
            "memory_stats": {"usage": 300, "stats": {"inactive_file": 10, "total_inactive_file": 40}},
        }))
        .unwrap();
        let s = stats_de(v1);
        assert_eq!((s.cpus, s.memoire_cache), (2, 40));
    }

    #[test]
    fn sante_lue_dans_le_statut() {
        assert_eq!(sante_statut("Up 2 minutes (healthy)"), Some(Sante::Saine));
        assert_eq!(
            sante_statut("Up 1 second (unhealthy)"),
            Some(Sante::Malsaine)
        );
        assert_eq!(
            sante_statut("Up 1 second (health: starting)"),
            Some(Sante::Demarrage)
        );
        assert_eq!(sante_statut("Exited (0) 3 hours ago"), None);
    }

    async fn etats(m: &MoteurDocker, service: &str) -> Vec<Etat> {
        crate::services::actions::conteneurs_du_service(m, service)
            .await
            .unwrap()
            .into_iter()
            .map(|c| c.etat)
            .collect()
    }

    #[tokio::test]
    #[ignore = "demande un Docker Engine : cargo test -p quai -- --ignored"]
    async fn service_sur_un_vrai_docker() {
        use crate::services::{EtatVoulu, Service, actions};
        let socket = std::env::var("QUAI_TEST_DOCKER").unwrap_or("/var/run/docker.sock".into());
        let m = MoteurDocker::connecter(&socket).unwrap();
        let nom = format!("essai-{}", std::process::id());
        let s = Service {
            nom: nom.clone(),
            definition: serde_json::from_value(serde_json::json!({
                "image": "busybox",
                "tag": "1.37",
                "command": ["sleep", "600"],
                "stop_timeout_s": 1,
            }))
            .unwrap(),
            etat_voulu: EtatVoulu::Arrete,
            cree_le: String::new(),
            modifie_le: String::new(),
        };
        actions::demarrer(&m, &s, &Default::default(), None)
            .await
            .unwrap();
        assert_eq!(etats(&m, &nom).await, [Etat::EnCours]);
        actions::arreter(&m, &s).await.unwrap();
        assert_eq!(etats(&m, &nom).await, [Etat::Arrete]);
        actions::redemarrer(&m, &s, &Default::default(), None)
            .await
            .unwrap();
        assert_eq!(etats(&m, &nom).await, [Etat::EnCours]);
        let c = &actions::conteneurs_du_service(&m, &nom).await.unwrap()[0];
        let d = m.inspecter(&c.id).await.unwrap();
        assert_eq!(d.conteneur.nom, format!("quai-{nom}"));
        assert!(d.conteneur.gere());
        m.supprimer(&c.id, true).await.unwrap();
        assert!(etats(&m, &nom).await.is_empty());
    }
}
