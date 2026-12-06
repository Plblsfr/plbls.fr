param([string]$Sortie)
$ErrorActionPreference = 'Stop'

if (-not $Sortie -or -not $env:N) {
  Write-Host 'Ce menu est appelé par scripts\creer-tags.bat : lancer ce script-là.'
  exit 1
}

$services = @(for ($i = 1; $i -le [int]$env:N; $i++) {
  $nom = [Environment]::GetEnvironmentVariable("NOM_$i")
  $dernier = [Environment]::GetEnvironmentVariable("DERNIER_$i")
  $attendue = [Environment]::GetEnvironmentVariable("ATTENDUE_$i")
  $aLivrer = [bool]$attendue -and "$nom-v$attendue" -ne $dernier
  if (-not $dernier) { $dernier = '(aucun)' }
  [pscustomobject]@{ Numero = $i; Nom = $nom; Dernier = $dernier; Attendue = $attendue; ALivrer = $aLivrer; Coche = $aLivrer }
})
$aide = '  Flèches : se déplacer   Espace : cocher   A : tout ou rien   Entrée : valider   Échap : quitter'
$pos = 0
$message = ''

function Ligne([string]$texte) {
  $largeur = [Console]::WindowWidth - 1
  if ($texte.Length -gt $largeur) { $texte = $texte.Substring(0, $largeur) }
  $texte.PadRight($largeur)
}

function Afficher {
  [Console]::SetCursorPosition(0, $script:haut)
  for ($i = 0; $i -lt $services.Count; $i++) {
    $s = $services[$i]
    $case = if ($s.Coche) { '[x]' } else { '[ ]' }
    $marque = if ($s.ALivrer) { 'à livrer' } else { '' }
    $texte = Ligne ('  {0} {1,-15} {2,-22} {3,-9} {4}' -f $case, $s.Nom, $s.Dernier, $s.Attendue, $marque)
    if ($i -eq $script:pos) {
      Write-Host ('>' + $texte.Substring(1)) -ForegroundColor Black -BackgroundColor Gray
    } else {
      Write-Host $texte
    }
  }
  Write-Host (Ligne '')
  Write-Host (Ligne $aide) -ForegroundColor DarkGray
  Write-Host (Ligne $script:message) -ForegroundColor Yellow
}

Write-Host ('      {0,-15} {1,-22} {2}' -f 'Service', 'Dernier tag', '.version')
for ($i = 0; $i -lt $services.Count + 3; $i++) { Write-Host '' }
$haut = [Console]::CursorTop - $services.Count - 3
$curseurVisible = [Console]::CursorVisible
[Console]::CursorVisible = $false
$code = 1
$fini = $false
try {
  while (-not $fini) {
    Afficher
    $touche = [Console]::ReadKey($true)
    $message = ''
    switch ($touche.Key) {
      'UpArrow' { $pos = ($pos - 1 + $services.Count) % $services.Count }
      'DownArrow' { $pos = ($pos + 1) % $services.Count }
      'Home' { $pos = 0 }
      'End' { $pos = $services.Count - 1 }
      'Spacebar' { $services[$pos].Coche = -not $services[$pos].Coche }
      'A' {
        $tous = @($services | Where-Object { -not $_.Coche }).Count -gt 0
        foreach ($s in $services) { $s.Coche = $tous }
      }
      'Escape' { $fini = $true }
      'Q' { $fini = $true }
      'Enter' {
        $choix = @($services | Where-Object { $_.Coche } | ForEach-Object { $_.Numero })
        if ($choix.Count -eq 0) {
          $message = '  Aucun service coché.'
        } else {
          Set-Content -LiteralPath $Sortie -Value ($choix -join ' ') -Encoding Ascii
          $code = 0
          $fini = $true
        }
      }
    }
  }
} finally {
  [Console]::CursorVisible = $curseurVisible
}
exit $code
