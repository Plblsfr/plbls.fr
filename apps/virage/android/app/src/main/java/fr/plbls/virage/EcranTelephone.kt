package fr.plbls.virage

import android.Manifest
import android.content.Intent
import android.content.res.Configuration
import android.net.Uri
import android.os.Build
import android.os.Bundle
import android.provider.Settings
import android.view.Gravity
import android.widget.Button
import android.widget.LinearLayout
import androidx.activity.ComponentActivity
import androidx.activity.enableEdgeToEdge
import androidx.activity.result.contract.ActivityResultContracts.RequestMultiplePermissions
import androidx.core.view.ViewCompat
import androidx.core.view.WindowInsetsCompat
import androidx.core.view.isVisible
import androidx.lifecycle.Lifecycle
import androidx.lifecycle.lifecycleScope
import androidx.lifecycle.repeatOnLifecycle
import kotlinx.coroutines.launch

class EcranTelephone : ComponentActivity() {
  private lateinit var carte: Carte
  private lateinit var refus: Button
  private lateinit var trajet: Button

  private val demande = registerForActivityResult(RequestMultiplePermissions()) {}

  override fun onCreate(savedInstanceState: Bundle?) {
    super.onCreate(savedInstanceState)
    enableEdgeToEdge()
    val nuit = resources.configuration.uiMode and Configuration.UI_MODE_NIGHT_MASK == Configuration.UI_MODE_NIGHT_YES
    carte = Carte(this, lifecycle, nuit)
    refus = bouton(R.string.position_refusee_telephone) {
      startActivity(Intent(Settings.ACTION_APPLICATION_DETAILS_SETTINGS, Uri.fromParts("package", packageName, null)))
    }
    trajet = bouton(R.string.demarrer) {
      if (ServiceTrajet.enCours.value) ServiceTrajet.arreter(this) else ServiceTrajet.demarrer(this)
    }
    val barre = LinearLayout(this).apply {
      orientation = LinearLayout.VERTICAL
      gravity = Gravity.CENTER_HORIZONTAL
      addView(refus)
      addView(bouton(R.string.recentrer) { carte.recentrer() })
      addView(trajet)
    }
    val racine = LinearLayout(this).apply {
      orientation = LinearLayout.VERTICAL
      addView(carte.vue, LinearLayout.LayoutParams(-1, 0, 1f))
      addView(barre, LinearLayout.LayoutParams(-1, -2))
    }
    ViewCompat.setOnApplyWindowInsetsListener(racine) { vue, marges ->
      val barres = marges.getInsets(WindowInsetsCompat.Type.systemBars())
      vue.setPadding(barres.left, barres.top, barres.right, barres.bottom)
      marges
    }
    setContentView(racine)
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
        refus.isVisible = !autorisee
        trajet.isEnabled = autorisee
        if (autorisee) virage.positions.collect(carte::placer)
      }
    }
    lifecycleScope.launch {
      ServiceTrajet.enCours.collect { trajet.setText(if (it) R.string.arreter else R.string.demarrer) }
    }
  }

  private fun bouton(texte: Int, action: () -> Unit) = Button(this).apply {
    setText(texte)
    setOnClickListener { action() }
  }
}
