package fr.plbls.taniere

fun explication(statut: Int?, vpn: Boolean, tailscale: Boolean, profilPro: Boolean) = when {
  statut != null -> R.string.absente_en_erreur
  vpn -> R.string.absente_muette
  !tailscale -> R.string.absente_installer
  profilPro -> R.string.absente_sans_vpn_pro
  else -> R.string.absente_sans_vpn
}
