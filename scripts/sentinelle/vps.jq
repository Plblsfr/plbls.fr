def texte: if type == "array" then implode else tostring end;
def ligne($e; $niveau; $genre; $message; $champs):
  {source: "vps", target: "vps", timestamp: ($e.__REALTIME_TIMESTAMP | tonumber / 1000000 | floor | todate), level: $niveau, genre: $genre, message: $message} + $champs;

def trier:
  . as $e | (.MESSAGE // "" | texte) as $m
  | if (.SYSLOG_IDENTIFIER // "" | startswith("sshd")) then
      ($m | capture("^Accepted (?<methode>\\S+) for (?<objet>\\S+) from (?<ip>\\S+) port [0-9]+ ssh2(?:: \\S+ (?<cle>SHA256:\\S+))?")
        | ligne($e; "INFO"; "ssh"; "connexion SSH"; . + {session: $e._PID, appareil: $appareils[0][.ip]} | with_entries(select(.value)))),
      ($m | capture("^pam_unix\\(sshd:session\\): session closed for user (?<objet>\\S+)")
        | ligne($e; "INFO"; "ssh_fin"; "fin de connexion SSH"; . + {session: $e._PID})),
      ($m | capture("^(?:Connection (?:closed|reset) by|Disconnected from|Disconnecting) (?:authenticating|invalid) user .* (?<rate>[0-9A-Fa-f.:]+) port [0-9]+(?::| \\[|$)"))
    else
      ($m | capture("^\\s*(?<objet>\\S+) : (?<suite>.*)$")
        | if .suite | test("incorrect password attempt|NOT in sudoers|not allowed") then ligne($e; "WARN"; "sudo"; "commande sudo refusée"; {objet})
          else (.objet as $qui | .suite | capture("USER=(?<vers>\\S+) ;.*?COMMAND=(?<programme>\\S+)") | ligne($e; "INFO"; "sudo"; "commande sudo"; {objet: $qui} + .)) end)
    end;

[inputs | trier] as $l
| ($l[] | select(.source)),
  ([$l[] | .rate // empty] | select(length > 0) | group_by(.) | map({ip: .[0], n: length}) | sort_by(-.n)
    | {source: "vps", target: "vps", level: "INFO", genre: "ssh_ratee", message: "connexions SSH ratées",
       nombre: (map(.n) | add), adresses: length, principales: (.[:5] | map("\(.ip) (\(.n))") | join(", "))})
