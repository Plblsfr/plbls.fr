#!/usr/bin/env bash
set -euo pipefail
set -E
umask 022
export LC_ALL=C DEBIAN_FRONTEND=noninteractive NEEDRESTART_SUSPEND=1

racine="$(cd "$(dirname "${BASH_SOURCE[0]}")/../.." && pwd)"
fichiers="$racine/deploy/vps"
# shellcheck source=../../deploy/vps/vps.env
. "${VPS_ENV:-$fichiers/vps.env}"

appliquer=non
en_service=non
port_ssh=
NOM_DOCKER='[A-Za-z0-9][A-Za-z0-9_.-]*'
manques=0
a_la_main=()
etape=démarrage
titre() { etape="$1"; printf '\n== %s\n' "$1"; }
bon() { printf '  bon      %s\n' "$1"; }
fait() { printf '  fait     %s\n' "$1"; }
manque() { manques=$((manques + 1)); printf '  manque   %s\n' "$1"; }
garde() { printf '  gardé    %s\n' "$1"; }
a_voir() { a_la_main+=("$1"); printf '  à voir   %s\n' "$1"; }
mourir() { trap - ERR; [ "$BASH_SUBSHELL" -eq 0 ] || exit 1; printf '\nArrêt pendant « %s » : %s\nCe qui est fait reste fait : relancer la même commande pour reprendre.\n' "$etape" "$1" >&2; exit 1; }
trap 'mourir "ligne $LINENO, $BASH_COMMAND"' ERR

confirmer() {
  local reponse
  printf '  %s [o/N] ' "$1"
  read -r reponse || reponse=
  [[ "$reponse" =~ ^[oOyY] ]]
}

garder_reponse() {
  local neuf
  neuf="$(mktemp "$CONF.XXXXXX")"
  { [ ! -f "$CONF" ] || grep -v "^$1=" "$CONF" || true; printf '%s=%q\n' "$1" "$2"; } >"$neuf"
  mv "$neuf" "$CONF"
}

demander() {
  local nom="$1" question="$2" propose="$3" motif="$4" reponse
  [ -z "${!nom+x}" ] || return 0
  while :; do
    printf '  %s%s : ' "$question" "${propose:+ [$propose]}"
    read -r reponse || mourir "pas de réponse pour $nom. Lancer dans un terminal, ou écrire $nom=… dans $CONF"
    reponse="${reponse:-$propose}"
    [[ ! "$reponse" =~ ^($motif)$ ]] || break
    echo "  Réponse refusée"
  done
  printf -v "$nom" '%s' "$reponse"
  garder_reponse "$nom" "$reponse"
}

reparer() {
  local niveau="$1" texte="$2"
  shift 2
  if [ "$appliquer" = non ]; then manque "$texte"; return; fi
  if [ "$en_service" = oui ]; then
    case "$niveau" in
      neuf) a_voir "$texte : à faire à la main, le serveur est en service"; return ;;
      choix) confirmer "$texte : le faire alors que le serveur est en service ?" || { garde "$texte : non fait"; return; } ;;
    esac
  fi
  "$@"
  fait "$texte"
}

poser() {
  local source="$1" cible="$2" droits="$3" copie
  if [ ! -e "$cible" ]; then
    if [ "$appliquer" = non ]; then manque "$cible"; return; fi
  elif cmp -s "$source" "$cible"; then
    bon "$cible"
    return
  else
    printf '  diffère  %s (- serveur, + dépôt)\n' "$cible"
    diff -u "$cible" "$source" | tail -n +3 | sed 's/^/    /' || true
    [ "$appliquer" = oui ] || return 0
    confirmer "Remplacer $cible ? L'ancien est gardé dans $SAUVEGARDES" || { garde "$cible"; return 0; }
    copie="$SAUVEGARDES/$(date +%Y%m%d-%H%M%S)$cible"
    install -d -m 700 "$SAUVEGARDES"
    mkdir -p "$(dirname "$copie")"
    cp -a "$cible" "$copie"
  fi
  mkdir -p "$(dirname "$cible")"
  install -m "$droits" "$source" "$cible.nouveau"
  mv "$cible.nouveau" "$cible"
  fait "$cible"
}

installer_depuis() {
  local script="$travail/installeur"
  curl -fsSL --retry 3 "$1" -o "$script"
  shift
  env "$@" bash "$script" </dev/null
}

installe() { [ "$(dpkg-query -W -f '${db:Status-Status}' "$1" 2>/dev/null || true)" = installed ]; }
docker_sans_bruit() { docker "$@" >/dev/null; }
docker_repond() { docker info >/dev/null 2>&1; }
conteneurs() { docker ps -a --format '{{.Names}}' | grep -vE '^coolify($|-)' || true; }

est_en_service() {
  if docker_repond; then
    [ -z "$(conteneurs)" ] || return 0
    [ -z "$(docker ps -q)" ] || return 1
  elif [ -n "$(ls -A /var/lib/docker/containers 2>/dev/null)" ]; then
    return 0
  fi
  [ -n "$(ss -ltnH '( sport = :80 or sport = :443 )')" ]
}

etape_paquets() {
  local p absents=() liste
  titre "Paquets et mises à jour de sécurité"
  if [ -n "$(dpkg --audit)" ]; then reparer choix "Terminer une installation de paquets interrompue" dpkg --configure -a; fi
  read -ra liste <<<"$PAQUETS"
  for p in "${liste[@]}"; do installe "$p" || absents+=("$p"); done
  if [ "${#absents[@]}" -eq 0 ]; then bon "tous les paquets"; else reparer sur "Paquets : ${absents[*]}" installer_paquets "${absents[@]}"; fi
  if [ -e /etc/apt/apt.conf.d/20auto-upgrades ]; then bon "mises à jour de sécurité automatiques"; else poser "$fichiers/mises-a-jour.conf" /etc/apt/apt.conf.d/20auto-upgrades 644; fi
}
installer_paquets() {
  apt-get -o DPkg::Lock::Timeout=300 update -q </dev/null >/dev/null
  apt-get -o DPkg::Lock::Timeout=300 install -y -q --no-upgrade "$@" </dev/null >/dev/null
}

etape_ssh() {
  local etat cible=/etc/ssh/sshd_config.d/00-plbls.conf
  titre "SSH"
  command -v sshd >/dev/null || { manque "serveur SSH"; return; }
  mkdir -p /run/sshd
  etat="$(sshd -T)"
  port_ssh="$(awk '$1 == "port" { print $2; exit }' <<<"$etat")"
  if grep -qx 'passwordauthentication no' <<<"$etat"; then
    bon "connexion par clé seulement"
  elif [ "$appliquer" = non ]; then
    manque "connexion par clé seulement (le mot de passe est accepté)"
  elif [ "$en_service" = oui ]; then
    a_voir "SSH accepte les mots de passe : une fois sûr de se connecter par clé, PasswordAuthentication no dans /etc/ssh/sshd_config.d/"
  elif confirmer "Couper la connexion par mot de passe ? Seulement si tu es connecté par clé en ce moment"; then
    poser "$fichiers/sshd.conf" "$cible" 644
    sshd -t || { rm -f "$cible"; mourir "réglage SSH refusé, retiré"; }
    systemctl try-reload-or-restart ssh
    fait "connexion par clé seulement"
  else
    a_voir "SSH accepte les mots de passe : ajouter sa clé (ssh-copy-id), puis relancer"
  fi
}

etape_docker() {
  titre "Docker"
  if docker_repond; then
    bon "Docker $(docker version -f '{{.Server.Version}}')"
  elif command -v docker >/dev/null; then
    reparer choix "Démarrer Docker, installé mais arrêté" systemctl enable --now docker
  else
    reparer choix "Installer Docker" installer_docker
  fi
}
installer_docker() {
  [ -e /etc/docker/daemon.json ] || poser "$fichiers/daemon.json" /etc/docker/daemon.json 644
  installer_depuis "$INSTALLEUR_DOCKER"
  systemctl enable --now docker
}

etape_verrou() {
  titre "Ports web réservés à Cloudflare"
  if systemctl is-enabled -q verrou-cloudflare 2>/dev/null && [[ "$(iptables -S DOCKER-USER 2>/dev/null || true)" == *"-j VERROU"* ]]; then
    bon "80 et 443 ouverts à Cloudflare seulement, Coolify fermé à Internet"
  else
    reparer neuf "Fermer 80 et 443 à tous sauf Cloudflare, et les ports de Coolify à Internet" installer_verrou
  fi
}
installer_verrou() {
  local v source
  mkdir -p /etc/verrou-cloudflare
  for v in 4 6; do
    source="CLOUDFLARE_V$v"
    curl -fsSL --retry 3 "${!source}" -o "$travail/v$v"
    if [ ! -s "$travail/v$v" ] || grep -qvE '^[0-9a-f:.]+/[0-9]+$' "$travail/v$v"; then mourir "liste d'adresses de Cloudflare illisible (${!source})"; fi
    install -m 644 "$travail/v$v" "/etc/verrou-cloudflare/v$v"
  done
  poser "$fichiers/verrou-cloudflare.sh" /usr/local/sbin/verrou-cloudflare.sh 755
  poser "$fichiers/verrou-cloudflare.service" /etc/systemd/system/verrou-cloudflare.service 644
  systemctl daemon-reload
  systemctl enable -q verrou-cloudflare
  systemctl restart verrou-cloudflare
}

etape_coolify() {
  titre "Coolify"
  if ! docker_repond; then
    manque "Coolify : Docker ne répond pas"
  elif [ -n "$(docker ps -q -f name='^coolify$')" ]; then
    bon "Coolify"
  else
    reparer choix "Installer ou relancer Coolify" installer_coolify
  fi
}
installer_coolify() {
  installer_depuis "$INSTALLEUR_COOLIFY"
  a_voir "Premier compte de Coolify : ssh -L 8000:localhost:8000 <serveur>, puis http://localhost:8000"
}

etape_reseaux() {
  local n noms connus
  titre "Réseaux Docker"
  docker_repond || { manque "réseaux : Docker ne répond pas"; return 0; }
  connus="$(docker network ls --format '{{.Name}}')"
  if [ "$appliquer" = oui ]; then
    demander PROXY_NETWORK "Réseau du proxy de Coolify" "$(grep -x coolify <<<"$connus" || true)" "$NOM_DOCKER"
    demander MEDIAS_NETWORK "Réseau de la stack média" "$(grep -m1 media <<<"$connus" || true)" "$NOM_DOCKER"
  fi
  noms="$(grep -hB1 'external: true' "$racine"/deploy/{socle,medias,applis}/*.yml | grep -oP '^  \K[a-z-]+-net(?=:)' | sort -u)"
  for n in $noms ${PROXY_NETWORK-} ${MEDIAS_NETWORK-}; do
    if grep -qx "$n" <<<"$connus"; then bon "$n"; else reparer sur "Réseau $n" docker_sans_bruit network create "$n"; fi
  done
}

etape_tailscale() {
  titre "Tailscale"
  if [ -n "$(tailscale ip -4 2>/dev/null || true)" ]; then bon "connecté"; return; fi
  if [ "$appliquer" = oui ]; then demander TAILSCALE "Tailscale, pour le NAS et les outils privés (oui ou non)" oui 'oui|non'; fi
  if [ "${TAILSCALE-}" = non ]; then garde "sans Tailscale"; return; fi
  reparer choix "Installer et connecter Tailscale" connecter_tailscale
}
connecter_tailscale() {
  command -v tailscale >/dev/null || installer_depuis "$INSTALLEUR_TAILSCALE"
  systemctl enable --now tailscaled
  tailscale up --accept-dns=false </dev/null
}

etape_nas() {
  local existant
  titre "NAS"
  existant="$(awk '!/^#/ && $3 ~ /^nfs/ { print $2; exit }' /etc/fstab)"
  if [ -n "$existant" ]; then
    if findmnt -n "$existant" >/dev/null; then bon "$existant"; else reparer choix "Remonter $existant" timeout 60 mount "$existant"; fi
    return
  fi
  if [ "$appliquer" = oui ]; then
    demander NAS_SOURCE "Partage NFS du NAS, adresse:/dossier (- si aucun)" "" '-|[A-Za-z0-9.-]+:/[^[:space:]]*'
    [ "$NAS_SOURCE" = - ] || demander NAS_DOSSIER "Où le monter sur ce serveur" "" '/[^[:space:]]+'
  fi
  if [ "${NAS_SOURCE-}" = - ]; then garde "sans NAS"; return; fi
  reparer choix "Monter le NAS" monter_nas
}
monter_nas() {
  mkdir -p "$NAS_DOSSIER"
  [ -z "$(ls -A "$NAS_DOSSIER")" ] || mourir "$NAS_DOSSIER n'est pas vide : le NAS cacherait son contenu"
  chattr +i "$NAS_DOSSIER" 2>/dev/null || true
  install -d -m 700 "$SAUVEGARDES"
  cp -a /etc/fstab "$SAUVEGARDES/fstab-$(date +%Y%m%d-%H%M%S)"
  { cat /etc/fstab; printf '%s %s nfs4 %s 0 0\n' "$NAS_SOURCE" "$NAS_DOSSIER" "$OPTIONS_NFS"; } >/etc/fstab.nouveau
  mv /etc/fstab.nouveau /etc/fstab
  systemctl daemon-reload
  systemctl start "$(systemd-escape -p --suffix=automount "$NAS_DOSSIER")"
  timeout 60 ls "$NAS_DOSSIER" >/dev/null || a_voir "Le NAS ne répond pas encore : vérifier son partage, puis ls $NAS_DOSSIER"
}

etape_donnees() {
  local v chemin noms
  titre "Dossiers et volumes de données"
  if [ "$en_service" = oui ]; then bon "laissés tels quels, le serveur est en service"; return; fi
  if [ "$appliquer" = non ]; then manque "dossiers et volumes, demandés avec --appliquer"; return; fi
  demander PUID "Numéro du compte à qui appartiennent les médias (id -u)" "${SUDO_UID:-}" '[0-9]+'
  demander PGID "Numéro de son groupe (id -g)" "${SUDO_GID:-}" '[0-9]+'
  demander POSTGRES_DONNEES "Dossier des bases PostgreSQL" "" '/[^[:space:]]+'
  demander CROSS_SEED_DOSSIER "Dossier de cross-seed" "" '/[^[:space:]]+'
  demander REDIS_VOLUME "Volume de Redis" "" "$NOM_DOCKER"
  demander MEDIAS_VOLUMES "Début du nom des volumes des outils médias" "" "$NOM_DOCKER"
  chemin="$(grep -oP '^REGIE_DEPOTS=\K.+' "$racine/plbls.env")"
  creer_dossier "$POSTGRES_DONNEES"
  creer_dossier "$CROSS_SEED_DOSSIER" -o "$PUID" -g "$PGID"
  creer_dossier "$chemin" -m 2775 -g "$PGID"
  docker_repond || { manque "volumes : Docker ne répond pas"; return; }
  noms="$(grep -hoP '\$\{MEDIAS_VOLUMES[^}]*\}\K_\w+' "$racine"/deploy/medias/*.yml | sort -u | sed "s/^/$MEDIAS_VOLUMES/")"
  for v in "$REDIS_VOLUME" $noms; do
    if docker volume inspect "$v" >/dev/null 2>&1; then bon "volume $v"; else reparer neuf "Volume $v" docker_sans_bruit volume create "$v"; fi
  done
}
creer_dossier() {
  local chemin="$1"
  shift
  if [ -d "$chemin" ]; then bon "$chemin"; else reparer neuf "$chemin" installer_dossier "$chemin" "$@"; fi
}
installer_dossier() {
  mkdir -p "$(dirname "$1")"
  install -d "${@:2}" "$1"
}

pare_feu_actif() { [[ "$(ufw status)" == "Status: active"* ]]; }
etape_pare_feu() {
  titre "Pare-feu"
  if ! command -v ufw >/dev/null; then manque "UFW"; return; fi
  if ! pare_feu_actif; then
    reparer neuf "Fermer tous les ports sauf SSH" activer_pare_feu
  elif [ "$appliquer" = oui ] && systemctl is-active -q plbls-filet.timer; then
    confirmer_pare_feu
  else
    bon "UFW actif"
  fi
}
activer_pare_feu() {
  local source reseau
  demander SSH_DEPUIS "Adresses autorisées en SSH, séparées par des espaces, ou toutes" toutes "toutes|[0-9a-fA-F:./ ]+"
  ufw default deny incoming >/dev/null
  ufw default allow outgoing >/dev/null
  if [ "$SSH_DEPUIS" = toutes ]; then ufw limit "$port_ssh/tcp" >/dev/null; else
    for source in $SSH_DEPUIS; do ufw allow proto tcp from "$source" to any port "$port_ssh" >/dev/null; done
  fi
  ufw allow in on tailscale0 to any port "$port_ssh" proto tcp >/dev/null
  for reseau in $(docker network inspect coolify -f '{{range .IPAM.Config}}{{.Subnet}} {{end}}' 2>/dev/null || true); do
    ufw allow proto tcp from "$reseau" to any port "$port_ssh" comment 'Coolify' >/dev/null
  done
  systemctl reset-failed plbls-filet.timer plbls-filet.service 2>/dev/null || true
  systemd-run --quiet --unit=plbls-filet --on-active="$FILET_PARE_FEU_SECONDES" ufw disable
  ufw --force enable >/dev/null
  confirmer_pare_feu
}
confirmer_pare_feu() {
  echo "  Pare-feu actif à l'essai : il se coupe seul dans $FILET_PARE_FEU_SECONDES secondes sans réponse."
  if confirmer "Ouvre une AUTRE connexion SSH maintenant. Est-ce qu'elle marche ?"; then
    systemctl stop plbls-filet.timer
    pare_feu_actif || mourir "réponse trop tardive, le pare-feu s'est coupé"
  else
    ufw disable >/dev/null
    systemctl stop plbls-filet.timer
    [ ! -f "$CONF" ] || sed -i '/^SSH_DEPUIS=/d' "$CONF"
    mourir "pare-feu coupé, l'accès SSH aurait été perdu"
  fi
}

etape_crowdsec() {
  local reglage=/etc/crowdsec/bouncers/crowdsec-firewall-bouncer.yaml
  titre "CrowdSec"
  if ! command -v cscli >/dev/null || [ ! -f "$reglage" ]; then
    reparer choix "Installer CrowdSec et son blocage par le pare-feu" installer_crowdsec
  elif grep -hqsE '^ *- *DOCKER-USER' "$reglage" "$reglage.local"; then
    bon "CrowdSec protège le serveur et les conteneurs"
  else
    reparer choix "Étendre CrowdSec aux conteneurs" etendre_crowdsec
  fi
}
installer_crowdsec() {
  installe crowdsec || { installer_depuis "$INSTALLEUR_CROWDSEC"; installer_paquets crowdsec; }
  installer_paquets crowdsec-firewall-bouncer-iptables
  etendre_crowdsec
}
etendre_crowdsec() {
  poser "$fichiers/bouncer.yaml" /etc/crowdsec/bouncers/crowdsec-firewall-bouncer.yaml.local 600
  systemctl restart crowdsec-firewall-bouncer
}

attendre_sentinelle() { a_voir "Agent de Sentinelle laissé tel quel, $1 : la déployer depuis Coolify, puis relancer"; }
etape_sentinelle() {
  local jeton
  titre "Agent de Sentinelle"
  case "$(curl -s -o /dev/null -w '%{http_code}' --max-time 5 --noproxy '*' "$SENTINELLE_AGENT" || true)" in
    '' | 000) attendre_sentinelle "Sentinelle n'est pas encore déployée"; return ;;
    404) attendre_sentinelle "la version de Sentinelle déployée est plus ancienne que l'agent du dépôt"; return ;;
  esac
  poser "$racine/scripts/sentinelle/vps.sh" /opt/sentinelle-vps/vps.sh 755
  poser "$racine/scripts/sentinelle/vps.jq" /opt/sentinelle-vps/vps.jq 644
  poser "$racine/scripts/sentinelle/commandes.jq" /opt/sentinelle-vps/commandes.jq 644
  poser "$fichiers/sentinelle-vps.rules" /etc/audit/rules.d/sentinelle-vps.rules 640
  if [[ "$(auditctl -l 2>/dev/null || true)" == *commandes* ]]; then
    bon "commandes suivies"
  elif [ "$appliquer" = non ]; then
    manque "suivi des commandes"
  elif augenrules --load >/dev/null 2>&1; then
    fait "suivi des commandes"
  else
    a_voir "Suivi des commandes refusé par auditd : sudo augenrules --load"
  fi
  poser "$fichiers/sentinelle-vps.service" /etc/systemd/system/sentinelle-vps.service 644
  poser "$fichiers/sentinelle-vps.timer" /etc/systemd/system/sentinelle-vps.timer 644
  if [ ! -s /etc/sentinelle-vps.env ]; then
    if [ "$appliquer" = non ]; then manque "/etc/sentinelle-vps.env"; return; fi
    printf '  SENTINELLE_TOKEN, le même que dans Vault (vide : plus tard) : '
    read -rs jeton || jeton=
    echo
    if [ -z "$jeton" ]; then a_voir "Agent de Sentinelle sans jeton : relancer avec SENTINELLE_TOKEN"; return; fi
    (umask 077 && printf 'SENTINELLE_TOKEN=%s\n' "$jeton" >/etc/sentinelle-vps.env)
    fait "/etc/sentinelle-vps.env"
  fi
  [ "$appliquer" = non ] || systemctl daemon-reload
  if systemctl is-enabled -q sentinelle-vps.timer 2>/dev/null; then bon "agent actif"; else reparer sur "Lancer l'agent chaque minute" systemctl enable -q --now sentinelle-vps.timer; fi
}

etape_prive() {
  local cible=/data/coolify/proxy/dynamic/prive.yaml domaine
  titre "Outils privés, par Tailscale"
  if [ -e "$cible" ]; then bon "$cible"; return; fi
  if [ "${TAILSCALE-}" = non ]; then garde "sans Tailscale"; return; fi
  if [ "$appliquer" = oui ] && [ ! -d "$(dirname "$cible")" ]; then a_voir "Démarrer le proxy dans Coolify, puis relancer pour les outils privés"; return; fi
  domaine="$(grep -oP '^DOMAINE=\K.+' "$racine/plbls.env")"
  sed "s/__DOMAINE__/$domaine/" "$fichiers/prive.yaml" >"$travail/prive.yaml"
  reparer choix "Routes privées de Coolify et des outils médias" poser "$travail/prive.yaml" "$cible" 644
}

etape_sante() {
  local plein pannes
  titre "État du serveur"
  plein="$(df --output=pcent / | tail -n 1 | tr -dc 0-9)"
  if [ "$plein" -lt "$DISQUE_ALERTE_POURCENT" ]; then bon "disque rempli à $plein %"; else a_voir "Disque rempli à $plein %"; fi
  pannes="$(systemctl --failed --no-legend --plain | awk '{ print $1 }' | paste -sd ' ')"
  if [ -z "$pannes" ]; then bon "aucun service en panne"; else a_voir "Services en panne : $pannes"; fi
}

principal() {
  case "${1-}" in
    '') ;;
    --appliquer) appliquer=oui ;;
    *) echo "Usage : sudo $0 [--appliquer]   (sans option : regarde sans rien changer)" >&2; exit 2 ;;
  esac
  [ "$(id -u)" -eq 0 ] || { echo "À lancer avec sudo" >&2; exit 1; }
  command -v apt-get >/dev/null || { echo "Prévu pour Ubuntu ou Debian" >&2; exit 1; }
  travail="$(mktemp -d)"
  trap 'rm -rf "$travail"' EXIT
  exec 9>/run/plbls-vps.lock
  flock -n 9 || { echo "Le script tourne déjà dans un autre terminal" >&2; exit 1; }
  if [ -f "$CONF" ]; then
    [ "$(stat -c %u "$CONF")" = 0 ] || { echo "$CONF n'appartient pas à root" >&2; exit 1; }
    # shellcheck source=/dev/null
    . "$CONF"
  fi

  if est_en_service; then en_service=oui; fi
  if [ "$en_service" = oui ]; then echo "Serveur en service : rien n'est redémarré, supprimé ni remplacé sans accord."; else echo "Serveur neuf, ou installation interrompue."; fi

  etape_paquets
  etape_ssh
  etape_docker
  etape_verrou
  etape_coolify
  etape_reseaux
  etape_tailscale
  etape_nas
  etape_donnees
  etape_pare_feu
  etape_crowdsec
  etape_sentinelle
  etape_prive
  etape_sante

  titre "Bilan"
  if [ "$appliquer" = non ]; then
    echo "  $manques élément(s) manquant(s). Rien n'a été changé. Pour les poser : sudo $0 --appliquer"
  elif [ "${#a_la_main[@]}" -eq 0 ]; then
    echo "  Terminé."
  else
    echo "  Terminé. Reste à voir :"
    printf '  - %s\n' "${a_la_main[@]}"
  fi
  if [ "$appliquer" = oui ] && [ "$en_service" = non ]; then echo "  Suite dans Coolify : deploy/vps/README.md"; fi
}

if [ "${BASH_SOURCE[0]}" = "$0" ]; then principal "$@"; fi
