#!/bin/sh
set -eu

interface="$(ip -o route show default | awk '{ for (i = 1; i < NF; i++) if ($i == "dev") { print $(i + 1); exit } }')"
[ -n "$interface" ] || { echo "Aucune route par défaut : interface publique inconnue" >&2; exit 1; }

for t in iptables ip6tables; do
  if [ "$t" = iptables ]; then ensemble=cf4 famille=inet plages=/etc/verrou-cloudflare/v4; else ensemble=cf6 famille=inet6 plages=/etc/verrou-cloudflare/v6; fi
  ipset create "$ensemble" hash:net family "$famille" -exist
  while read -r plage || [ -n "$plage" ]; do [ -z "$plage" ] || ipset add "$ensemble" "$plage" -exist; done <"$plages"
  $t -N DOCKER-USER 2>/dev/null || true
  $t -N VERROU 2>/dev/null || $t -F VERROU
  $t -A VERROU -m conntrack --ctstate ESTABLISHED,RELATED -j RETURN
  for port in 8000 6001 6002; do $t -A VERROU -p tcp -m conntrack --ctorigdstport "$port" -j DROP; done
  $t -A VERROU -m set --match-set "$ensemble" src -j RETURN
  for port in 80 443; do $t -A VERROU -p tcp -m conntrack --ctorigdstport "$port" -j DROP; done
  $t -A VERROU -p udp -m conntrack --ctorigdstport 443 -j DROP
  $t -C DOCKER-USER -i "$interface" -j VERROU 2>/dev/null || $t -A DOCKER-USER -i "$interface" -j VERROU
done
