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
cle_audit=commandes
commandes_max=500
recul_audit=60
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

commandes() {
  local depuis jour heure code=0
  command -v ausearch >/dev/null || return 0
  if [ -f "$etat/shells" ]; then cp "$etat/shells" "$travail/avant"; else : >"$travail/avant"; fi
  depuis="$(jq -n --slurpfile etat "$travail/avant" --argjson recul "$recul_audit" '($etat[0].dernier // now | floor) - $recul')"
  read -r jour heure < <(date -d "@$depuis" '+%x %X')
  ausearch --input-logs --key "$cle_audit" --format raw --start "$jour" "$heure" >"$travail/evenements" 2>"$travail/refus" || code=$?
  if [ "$code" -gt 1 ] || { [ "$code" -eq 1 ] && [ -s "$travail/refus" ] && ! grep -q '<no matches>' "$travail/refus"; }; then
    cat "$travail/refus" >&2
    return 1
  fi
  if ! timeout 25 jq -nRc --slurpfile etat "$travail/avant" --arg automatiques "${SENTINELLE_COMPTES_AUTOMATIQUES:-}" \
    --argjson max "$commandes_max" --argjson recul "$recul_audit" \
    -f "$(dirname "$0")/commandes.jq" "$travail/evenements" >"$travail/commandes"; then
    jq -n '{dernier: now | floor}' >"$travail/shells"
    return 1
  fi
  jq -c '.etat // empty' "$travail/commandes" >"$travail/shells"
  jq -c 'select(.etat | not)' "$travail/commandes" >>"$travail/lignes"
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

commandes || ligne WARN "commandes non relevées" "auditd" >>"$travail/lignes"
jq -nc '[inputs] | (map(select(.genre == "commande") | "\(.objet) \(.timestamp | fromdate)")) as $tapees
  | .[] | select(.genre != "sudo" or .level != "INFO"
    or ((.timestamp | fromdate) as $le | .objet as $qui | any(-1, 0, 1; . as $e | $tapees | index("\($qui) \($le + $e)")) | not))' "$travail/lignes" >"$travail/envoi"

split -l 1000 "$travail/envoi" "$travail/lot."
for lot in "$travail"/lot.*; do
  jq -s . "$lot" | envoyer /internal/logs >/dev/null
done

for fichier in photo ports curseur shells; do
  [ ! -f "$travail/$fichier" ] || install -m 600 "$travail/$fichier" "$etat/$fichier"
done

bannir || echo "adresses bannies non accordées avec CrowdSec" >&2
