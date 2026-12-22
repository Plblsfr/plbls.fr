package fr.plbls.virage

import android.Manifest
import android.content.Intent
import android.content.res.Configuration
import android.graphics.Rect
import android.net.Uri
import android.os.Build
import android.os.Bundle
import android.provider.Settings
import android.view.View
import android.widget.Button
import android.widget.FrameLayout
import android.widget.TextView
import androidx.activity.ComponentActivity
import androidx.activity.enableEdgeToEdge
import androidx.activity.result.contract.ActivityResultContracts.RequestMultiplePermissions
import androidx.core.view.ViewCompat
import androidx.core.view.WindowInsetsCompat
import androidx.core.view.isVisible
import androidx.core.view.updatePadding
import androidx.lifecycle.Lifecycle
import androidx.lifecycle.lifecycleScope
import androidx.lifecycle.repeatOnLifecycle
import kotlinx.coroutines.launch

class EcranTelephone : ComponentActivity() {
  private lateinit var carte: Carte

  private val demande = registerForActivityResult(RequestMultiplePermissions()) {}

  override fun onCreate(savedInstanceState: Bundle?) {
    super.onCreate(savedInstanceState)
    enableEdgeToEdge()
    window.isNavigationBarContrastEnforced = false
    val nuit = resources.configuration.uiMode and Configuration.UI_MODE_NIGHT_MASK == Configuration.UI_MODE_NIGHT_YES
    carte = Carte(this, lifecycle, nuit)
    setContentView(R.layout.telephone)
    val racine = findViewById<FrameLayout>(R.id.racine)
    val panneau = findViewById<View>(R.id.panneau)
    racine.addView(carte.vue, 0)
    findViewById<View>(R.id.recentrer).setOnClickListener { carte.recentrer() }
    findViewById<View>(R.id.refus).setOnClickListener {
      startActivity(Intent(Settings.ACTION_APPLICATION_DETAILS_SETTINGS, Uri.fromParts("package", packageName, null)))
    }
    findViewById<View>(R.id.trajet).setOnClickListener {
      if (ServiceTrajet.enCours.value) ServiceTrajet.arreter(this) else ServiceTrajet.demarrer(this)
    }
    var haut = 0
    val basPanneau = resources.getDimensionPixelSize(R.dimen.marge_panneau)
    ViewCompat.setOnApplyWindowInsetsListener(racine) { _, marges ->
      val barres = marges.getInsets(WindowInsetsCompat.Type.systemBars() or WindowInsetsCompat.Type.displayCutout())
      haut = barres.top
      panneau.updatePadding(bottom = basPanneau + barres.bottom)
      marges
    }
    racine.addOnLayoutChangeListener { _, _, _, _, _, _, _, _, _ ->
      carte.marges(Rect(0, haut, racine.width, racine.height - panneau.height), racine.width, racine.height)
    }
    if (savedInstanceState == null) {
      demande.launch(
        listOfNotNull(
          Manifest.permission.ACCESS_FINE_LOCATION,
          Manifest.permission.ACCESS_COARSE_LOCATION,
          Manifest.permission.POST_NOTIFICATIONS.takeIf { Build.VERSION.SDK_INT >= Build.VERSION_CODES.TIRAMISU },
        ).toTypedArray(),
      )
    }
    lifecycleScope.launch {
      repeatOnLifecycle(Lifecycle.State.RESUMED) {
        val autorisee = positionAutorisee()
        launch { ServiceTrajet.enCours.collect { afficher(autorisee, it) } }
        if (autorisee) virage.positions.collect(carte::placer)
      }
    }
  }

  private fun afficher(autorisee: Boolean, enRoute: Boolean) {
    val (titre, detail) = when {
      !autorisee -> R.string.position_coupee to R.string.position_coupee_detail
      enRoute -> R.string.trajet to R.string.en_route_detail
      else -> R.string.pret to R.string.pret_detail
    }
    findViewById<TextView>(R.id.titre).setText(titre)
    findViewById<TextView>(R.id.detail).setText(detail)
    findViewById<View>(R.id.refus).isVisible = !autorisee
    findViewById<Button>(R.id.trajet).apply {
      isVisible = autorisee
      setText(if (enRoute) R.string.arreter else R.string.demarrer)
      setTextColor(getColor(if (enRoute) R.color.danger else R.color.encre_inverse))
      backgroundTintList = getColorStateList(if (enRoute) R.color.danger_doux else R.color.encre)
    }
  }
}
