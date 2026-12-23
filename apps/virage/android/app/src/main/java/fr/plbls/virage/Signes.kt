package fr.plbls.virage

import android.content.Context
import androidx.car.app.navigation.model.Maneuver

class Signe(val icone: Int, val voiture: Int)

fun signe(type: Int) = when (type) {
  in 4..6 -> Signe(R.drawable.ic_arrivee, Maneuver.TYPE_DESTINATION)
  9 -> Signe(R.drawable.ic_leger_droite, Maneuver.TYPE_TURN_SLIGHT_RIGHT)
  2, 10 -> Signe(R.drawable.ic_virer_droite, Maneuver.TYPE_TURN_NORMAL_RIGHT)
  11 -> Signe(R.drawable.ic_serre_droite, Maneuver.TYPE_TURN_SHARP_RIGHT)
  12 -> Signe(R.drawable.ic_demi_tour, Maneuver.TYPE_U_TURN_RIGHT)
  13 -> Signe(R.drawable.ic_demi_tour, Maneuver.TYPE_U_TURN_LEFT)
  14 -> Signe(R.drawable.ic_serre_gauche, Maneuver.TYPE_TURN_SHARP_LEFT)
  3, 15 -> Signe(R.drawable.ic_virer_gauche, Maneuver.TYPE_TURN_NORMAL_LEFT)
  16 -> Signe(R.drawable.ic_leger_gauche, Maneuver.TYPE_TURN_SLIGHT_LEFT)
  18 -> Signe(R.drawable.ic_leger_droite, Maneuver.TYPE_ON_RAMP_SLIGHT_RIGHT)
  19 -> Signe(R.drawable.ic_leger_gauche, Maneuver.TYPE_ON_RAMP_SLIGHT_LEFT)
  20 -> Signe(R.drawable.ic_leger_droite, Maneuver.TYPE_OFF_RAMP_SLIGHT_RIGHT)
  21 -> Signe(R.drawable.ic_leger_gauche, Maneuver.TYPE_OFF_RAMP_SLIGHT_LEFT)
  23 -> Signe(R.drawable.ic_leger_droite, Maneuver.TYPE_KEEP_RIGHT)
  24 -> Signe(R.drawable.ic_leger_gauche, Maneuver.TYPE_KEEP_LEFT)
  25 -> Signe(R.drawable.ic_tout_droit, Maneuver.TYPE_MERGE_SIDE_UNSPECIFIED)
  26 -> Signe(R.drawable.ic_rond_point, Maneuver.TYPE_ROUNDABOUT_ENTER_CCW)
  27 -> Signe(R.drawable.ic_rond_point, Maneuver.TYPE_ROUNDABOUT_EXIT_CCW)
  28 -> Signe(R.drawable.ic_tout_droit, Maneuver.TYPE_FERRY_BOAT)
  37 -> Signe(R.drawable.ic_leger_droite, Maneuver.TYPE_MERGE_RIGHT)
  38 -> Signe(R.drawable.ic_leger_gauche, Maneuver.TYPE_MERGE_LEFT)
  else -> Signe(R.drawable.ic_tout_droit, Maneuver.TYPE_STRAIGHT)
}

fun Context.titreConsigne(guidage: Guidage) = when {
  guidage.arrive -> getString(R.string.arrive)
  guidage.horsRoute -> getString(R.string.hors_route)
  else -> texteDistance(guidage.distanceM)
}

fun Context.texteConsigne(guidage: Guidage) = when {
  guidage.arrive -> virage.enRoute.value?.arrivee?.nom.orEmpty()
  guidage.horsRoute -> getString(R.string.recalcul)
  guidage.prochaine.sortie > 0 -> getString(R.string.sortie, guidage.prochaine.sortie, guidage.prochaine.nom)
  else -> guidage.prochaine.nom
}

fun Context.texteProche(proche: Proche) = when {
  !proche.dedans -> texteDistance(proche.distanceM)
  proche.resteM > 0 -> getString(R.string.encore, texteDistance(proche.resteM))
  else -> ""
}
