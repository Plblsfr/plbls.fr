#!/usr/bin/env bash
set -euo pipefail
export LC_ALL=C

: "${SENTINELLE_TOKEN:?SENTINELLE_TOKEN manquant}"
url="${SENTINELLE_URL:-http://127.0.0.1:8103}"
etat="${STATE_DIRECTORY:-/var/lib/sentinelle-vps}"
racine="${SENTINELLE_RACINE:-}"
motif=taniere
duree=87600h
par_tour=50
travail="$(mktemp -d)"
trap 'rm -rf "$travail"' EXIT

photo() {
  local nom uid maison groupe membres fichier
  while IFS=: read -r nom _ uid _ _ maison _; do
    printf 'compte\t%s (uid %s)\t%s\n' "$nom" "$uid" "$(grep -h "^$nom:" "$racine/etc/"{passwd,shadow} | sha256sum)"
    for fichier in "$racine$maison/.ssh/authorized_keys" "$racine$maison/.ssh/authorized_keys2"; do
      [ ! -f "$fichier" ] || printf 'clés SSH autorisées\t%s\t%s\n' "${fichier#"$racine"}" "$(sha256sum <"$fichier")"
    done
  done <"$racine/etc/passwd"
  while IFS=: read -r groupe _ _ membres; do
    case "$groupe" in root | sudo | wheel | adm | docker) printf 'groupe\t%s\t%s\n' "$groupe" "$membres" ;; esac
  done <"$racine/etc/group"
  find "$racine"/etc/{ssh/sshd_config,ssh/sshd_config.d,sudoers,sudoers.d,pam.d,ld.so.preload,crontab,cron.d,cron.hourly,cron.daily,cron.weekly,cron.monthly,rc.local} \
    "$racine"/var/spool/cron -type f 2>/dev/null | while read -r fichier; do
    printf 'fichier sensible\t%s\t%s\n' "${fichier#"$racine"}" "$(sha256sum <"$fichier")"
  done || true
  find "$racine/etc/systemd/system" -type f \( -name '*.service' -o -name '*.timer' -o -name '*.conf' \) ! -name 'snap.*' 2>/dev/null | while read -r fichier; do
    printf 'service système\t%s\t%s\n' "${fichier#"$racine"}" "$(sha256sum <"$fichier")"
  done || true
}

ports() {
  local ephemeres
  ephemeres="$(cut -f1 /proc/sys/net/ipv4/ip_local_port_range)"
  ss -Htulnp | awk -v max="$ephemeres" '
    { n = split($5, a, ":"); port = a[n]; adresse = substr($5, 1, length($5) - length(port) - 1) }
    adresse ~ /^(127\.|\[::1\]|\[::ffff:127\.)/ || $1 == "udp" && port + 0 >= max { next }
    { programme = match($0, /"[^"]+"/) ? substr($0, RSTART + 1, RLENGTH - 2) : "?"; print adresse ":" port "/" $1 " (" programme ")" }'
}

ligne() {
  jq -nc --arg niveau "$1" --arg message "$2" --arg objet "$3" \
    '{source: "vps", target: "vps", level: $niveau, message: $message, objet: $objet}'
}

appareils() {
  timeout 5 tailscale status --json 2>/dev/null |
    jq -ce '[.Self, .Peer[]?] | map((.DNSName // "" | split(".")[0]) as $nom | {(.TailscaleIPs[]?): ($nom // .HostName)}) | add // {}' ||
    echo '{}'
}

envoyer() {
  curl --silent --show-error --fail --max-time 15 \
    --config <(printf 'header = "Authorization: Bearer %s"\n' "$SENTINELLE_TOKEN") \
    --header 'Content-Type: application/json' --data-binary @- "$url$1"
}

bloquees() {
  cscli decisions list --origin cscli --scenario "$motif" --limit 0 --output json |
    jq -r '.[].decisions[]?.value' | sort -u >"$travail/bloquees"
}

accorder() {
  jq -Rnc '{applied: [inputs]}' "$travail/bloquees" | envoyer /internal/bans |
    jq -r '.bans[] | select(test("^[0-9A-Fa-f.:]+(/64)?$"))' | sort -u >"$travail/voulues"
}

bannir() {
  local adresse portee
  command -v cscli >/dev/null || return 0
  bloquees && accorder || return 1
  ! cmp -s "$travail/bloquees" "$travail/voulues" || return 0
  comm -13 "$travail/bloquees" "$travail/voulues" | head -n "$par_tour" | while read -r adresse; do
    case "$adresse" in */*) portee=--range ;; *) portee=--ip ;; esac
    cscli decisions add "$portee" "$adresse" --duration "$duree" --reason "$motif" || true
  done
  comm -23 "$travail/bloquees" "$travail/voulues" | head -n "$par_tour" | while read -r adresse; do
    case "$adresse" in */*) portee=--range ;; *) portee=--ip ;; esac
    cscli decisions delete "$portee" "$adresse" --origin cscli --scenario "$motif" || true
  done
  bloquees && accorder
}

photo | sort -u >"$travail/photo"
ports | sort -u >"$travail/ports"
{
  jq -nc '{source: "vps", target: "battement"}'
  if [ -f "$etat/photo" ]; then
    awk -F'\t' '
      { cle = $1 FS $2 }
      NR == FNR { avant[cle] = $3; next }
      { vu[cle] = 1 }
      !(cle in avant) { print "ajout : " cle; next }
      avant[cle] != $3 { print "changement : " cle }
      END { for (c in avant) if (!(c in vu)) print "retrait : " c }' "$etat/photo" "$travail/photo" |
      while IFS=$'\t' read -r message objet; do ligne WARN "$message" "$objet"; done
    comm -13 "$etat/ports" "$travail/ports" | while read -r objet; do ligne WARN "ajout : port ouvert" "$objet"; done
    sort -u -o "$travail/ports" "$travail/ports" "$etat/ports"
  else
    ligne INFO "surveillance commencée" "$(wc -l <"$travail/photo") éléments, $(wc -l <"$travail/ports") ports"
  fi
} >"$travail/lignes"

appareils >"$travail/appareils"
if [ -f "$etat/curseur" ]; then cp "$etat/curseur" "$travail/curseur"; else journalctl --quiet --lines=1 --cursor-file="$travail/curseur" >/dev/null; fi
journalctl --quiet --output=json --cursor-file="$travail/curseur" _UID=0 -t sshd -t sshd-session -t sudo |
  jq -c -n --slurpfile appareils "$travail/appareils" -f "$(dirname "$0")/vps.jq" >>"$travail/lignes"

split -l 1000 "$travail/lignes" "$travail/lot."
for lot in "$travail"/lot.*; do
  jq -s . "$lot" | envoyer /internal/logs >/dev/null
done

for fichier in photo ports curseur; do
  [ ! -f "$travail/$fichier" ] || install -m 600 "$travail/$fichier" "$etat/$fichier"
done

bannir || echo "adresses bannies non accordées avec CrowdSec" >&2
