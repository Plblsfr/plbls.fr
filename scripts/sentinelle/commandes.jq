def paquets($n): range(0; length; $n) as $i | .[$i : $i + $n];
def alphabet: "ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
def chiffre: if . >= 97 then . - 87 elif . >= 65 then . - 55 else . - 48 end;
def octets: [explode | paquets(2) | (.[0] | chiffre) * 16 + (.[1] | chiffre)];
def base64: [paquets(3) | . as $o | (($o[0] * 65536) + (($o[1] // 0) * 256) + ($o[2] // 0)) as $n
  | [$n / 262144, $n / 4096, $n / 64, $n] | map(floor % 64 | alphabet[. : . + 1]) | .[: ($o | length) + 1] | add
  | . + "=="[: 3 - ($o | length)]] | add // "";
def valeur: if startswith("\"") then .[1:-1] elif test("^([0-9A-F]{2})+$") then (octets | base64 | @base64d) else . end;

def champs: [scan("([A-Za-z0-9_\\[\\]]+)=(\"[^\"]*\"|[^ \\x1d]+)") | {key: .[0], value: .[1]}] | from_entries;
def arguments:
  [to_entries[] | select(.key | test("^a[0-9]+(\\[[0-9]+\\])?$"))
    | (.key | capture("^a(?<n>[0-9]+)(?:\\[(?<m>[0-9]+)\\])?$")) as $r | {n: ($r.n | tonumber), m: ($r.m // "0" | tonumber), v: .value}]
  | sort_by(.n, .m) | group_by(.n) | map(map(.v) | if length > 1 then map(gsub("\""; "")) | add else .[0] end | valeur);

def masquer:
  ("(?:'[^']*'|\"[^\"]*\"|[^\\s\"']+)") as $valeur
  | gsub("(?<a>://[^/@:\\s]*:)[^@\\s]+@"; "\(.a)***@")
  | gsub("(?<a>(?:pass|pwd|token|secret|api_?key|private_?key|credential)[^\\s=:]*[=:]\\s*)" + $valeur; "\(.a)***"; "i")
  | gsub("(?<a>--?(?:pass|password|passwd|token|secret|api-?key)[a-z-]*\\s+)" + $valeur; "\(.a)***"; "i")
  | gsub("(?<a>\\b(?:bearer|basic)\\s+)" + $valeur; "\(.a)***"; "i")
  | gsub("(?<a>\\b(?:mysql|mysqldump|mysqladmin|mariadb|mariadb-dump)\\b[^|;&]*?\\s-p)" + $valeur; "\(.a)***")
  | gsub("(?<a>\\b(?:sshpass|(?:docker|podman) login\\b[^|;&]*?)\\s+-p\\s*)" + $valeur; "\(.a)***")
  | gsub("(?<a>\\bredis-cli\\b[^|;&]*?\\s-a\\s+)" + $valeur; "\(.a)***")
  | gsub("(?<a>\\bcurl\\b[^|;&]*?\\s(?:-u|--user)[\\s=]*[\"']?[^\\s:]+:)[^\\s\"']+"; "\(.a)***")
  | gsub("(?<a>[^\\s\"':]+:)[^\\s\"']+(?=.*\\bchpasswd\\b)"; "\(.a)***")
  | gsub("\\b(?:gh[pousr]_|github_pat_|sk-|xox[a-z]-|hvs\\.|glpat-|eyJ)[A-Za-z0-9_.-]{8,}"; "***");
def taire: map(if test("^[^\\s=]*(pass|pwd|token|secret|key|credential)[^\\s=]*="; "i") then sub("=.*"; "=***"; "s") else . end);

def ouverture: test("^(groups|dircolors -b|mesg n|tr \\\\n  |cat /dev/null /etc/debuginfod/.*|(/usr/bin/)?(clear_console -q|locale-check \\S+)|((/bin/sh|basename|dirname) )?/usr/bin/lesspipe)$");
def nom($clair; $id): if $clair then $clair | valeur else $id end;
def derniers($n): to_entries | sort_by(.value)[-$n:] | from_entries;
def coquilles: ["bash", "sh", "dash", "zsh", "fish", "ksh", "tcsh", "rbash"];

({sessions: {}, sshd: {}, programmes: {}, vus: {}, dernier: 0} + ($etat[0] // {})) as $avant
| [inputs | capture("^type=(?<type>[A-Z_]+) msg=audit\\((?<le>[0-9]+)\\.[0-9]+:(?<n>[0-9]+)\\): (?<suite>.*)$") | .id = "\(.le):\(.n)" | select($avant.vus[.id] | not)]
| group_by(.le, (.n | tonumber))
| reduce .[] as $e ($avant + {lignes: []};
    (reduce $e[] as $l ({}; if $l.type == "SYSCALL" or $l.type == "CWD" then . + ($l.suite | champs) elif $l.type == "EXECVE" then .argv = ($l.suite | champs | arguments) else . end)) as $c
    | if ($c.argv | length) == 0 or $c.cwd == null or $c.success != "yes" then . else
        .vus[$e[0].id] = ($e[0].le | tonumber) | .dernier = ([.dernier, ($e[0].le | tonumber)] | max) |
        ($c.exe | valeur | split("/")[-1]) as $programme
        | "\($e[0].le)\($e[0].n | ("0" * 12 + .)[-12:])" as $rang
        | ($c.tty == "(none)") as $muette
        | nom($c.AUID; $c.auid) as $compte
        | ($c.argv | join(" ")) as $texte
        | (coquilles | index($programme) != null) as $coquille
        | ($coquille and ($texte | sub("^\\S+"; "") | gsub(" (--rcfile|--init-file|[-+][oO]) \\S+"; "") | test("^( -(-[a-z-]+|[abd-zA-Z]*))*$"))) as $interactive
        | (if $coquille and $c.uid == $c.auid and (.sessions[$c.ses] | not) then
            .sessions[$c.ses] = $rang | if $interactive then . else .sshd[$c.ppid] = $rang end else . end)
        | (if $interactive or .programmes[$c.pid] or ($texte | ouverture) then false
           elif $muette then (.sshd[$c.ppid] != null) and ($automatiques | split(" ") | index($compte) | not)
           else .programmes[$c.ppid] == null end) as $garder
        | (if $interactive and $muette then .sshd[$c.pid] = $rang else . end)
        | (if $interactive then del(.programmes[$c.pid]) else .programmes[$c.pid] = $rang end)
        | if $garder then .lignes += [{source: "vps", target: "vps", level: "INFO", genre: "commande", timestamp: ($e[0].le | tonumber | todate), objet: $compte,
            message: ((if $coquille and $muette and $c.argv[1] == "-c" then $c.argv[2] else $c.argv | taire | join(" ") end) | masquer | .[:1000]),
            vers: (nom($c.UID; $c.uid) | if . == $compte or . == $c.auid then null else . end), dossier: ($c.cwd // "" | valeur)} | with_entries(select(.value))]
          else . end
      end)
| (.lignes[:$max][]),
  (if (.lignes | length) > $max then {source: "vps", target: "vps", level: "INFO", genre: "commandes_en_plus", message: "commandes non détaillées", nombre: ((.lignes | length) - $max)} else empty end),
  (.dernier as $dernier
  | {etat: {dernier: $dernier, vus: (.vus | with_entries(select(.value >= $dernier - $recul))), sessions: (.sessions | derniers(500)), sshd: (.sshd | derniers(500)), programmes: (.programmes | derniers(5000))}})
