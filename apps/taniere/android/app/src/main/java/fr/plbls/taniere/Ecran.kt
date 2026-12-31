package fr.plbls.taniere

import android.annotation.SuppressLint
import android.content.ActivityNotFoundException
import android.content.Intent
import android.graphics.Bitmap
import android.net.http.SslError
import android.net.ConnectivityManager
import android.net.NetworkCapabilities
import android.os.Build
import android.os.Bundle
import android.os.Handler
import android.os.Looper
import android.os.SystemClock
import android.os.UserManager
import android.view.View
import android.webkit.CookieManager
import android.webkit.RenderProcessGoneDetail
import android.webkit.SslErrorHandler
import android.webkit.WebResourceError
import android.webkit.WebResourceRequest
import android.webkit.WebResourceResponse
import android.webkit.WebView
import android.webkit.WebViewClient
import android.widget.Button
import android.widget.TextView
import android.widget.Toast
import androidx.activity.ComponentActivity
import androidx.activity.OnBackPressedCallback
import androidx.activity.enableEdgeToEdge
import androidx.core.net.toUri
import androidx.core.view.ViewCompat
import androidx.core.view.WindowInsetsCompat
import androidx.core.view.isVisible
import androidx.webkit.WebSettingsCompat
import androidx.webkit.WebViewFeature

class Ecran : ComponentActivity() {
  private val adresses = Adresses(BuildConfig.TANIERE_URL, BuildConfig.GATEWAY_URL, BuildConfig.KEYCLOAK_ISSUER)
  private val pont = Pont(this)
  private val horloge = Handler(Looper.getMainLooper())
  private val tropLong = Runnable { montrerAbsente(enCours, getString(R.string.detail_delai, BuildConfig.TANIERE_APPLI_ATTENTE_SECONDES)) }
  private lateinit var page: WebView
  private lateinit var absente: View
  private lateinit var attente: View
  private var enCours = BuildConfig.TANIERE_URL
  private var quittee = 0L
  private var ratee = false

  private val retour = object : OnBackPressedCallback(false) {
    override fun handleOnBackPressed() = page.goBack()
  }

  @SuppressLint("SetJavaScriptEnabled")
  override fun onCreate(etat: Bundle?) {
    enableEdgeToEdge()
    super.onCreate(etat)
    if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.TIRAMISU) setRecentsScreenshotEnabled(false)
    setContentView(R.layout.ecran)
    page = findViewById(R.id.page)
    absente = findViewById(R.id.absente)
    attente = findViewById(R.id.attente)
    ViewCompat.setOnApplyWindowInsetsListener(findViewById(R.id.racine)) { vue, marges ->
      val bords = marges.getInsets(WindowInsetsCompat.Type.systemBars() or WindowInsetsCompat.Type.displayCutout() or WindowInsetsCompat.Type.ime())
      vue.setPadding(bords.left, bords.top, bords.right, bords.bottom)
      WindowInsetsCompat.CONSUMED
    }
    findViewById<Button>(R.id.reessayer).setOnClickListener { ouvrir() }
    onBackPressedDispatcher.addCallback(this, retour)
    page.settings.javaScriptEnabled = true
    page.settings.domStorageEnabled = true
    if (WebViewFeature.isFeatureSupported(WebViewFeature.WEB_AUTHENTICATION)) {
      WebSettingsCompat.setWebAuthenticationSupport(page.settings, WebSettingsCompat.WEB_AUTHENTICATION_SUPPORT_FOR_APP)
    }
    page.setBackgroundColor(getColor(R.color.papier))
    page.webViewClient = Navigation()
    pont.poser(page, adresses.origine)
    ouvrir()
  }

  override fun onStart() {
    super.onStart()
    val absence = SystemClock.elapsedRealtime() - quittee
    when {
      absente.isVisible -> ouvrir()
      quittee > 0 && absence >= BuildConfig.TANIERE_APPLI_VERROU_SECONDES * 1000 && adresses.deTaniere(page.url) -> {
        pont.nouvelleOuverture = true
        attente.isVisible = true
        page.visibility = View.INVISIBLE
        page.reload()
      }
    }
  }

  override fun onStop() {
    super.onStop()
    quittee = SystemClock.elapsedRealtime()
    CookieManager.getInstance().flush()
  }

  override fun onDestroy() {
    horloge.removeCallbacks(tropLong)
    page.destroy()
    super.onDestroy()
  }

  private fun ouvrir() {
    absente.isVisible = false
    attente.isVisible = true
    page.visibility = View.INVISIBLE
    page.loadUrl(page.url?.takeIf(adresses::deTaniere) ?: BuildConfig.TANIERE_URL)
  }

  private fun montrerAbsente(adresse: String, raison: String, statut: Int? = null) {
    horloge.removeCallbacks(tropLong)
    ratee = true
    page.stopLoading()
    val installe = packageManager.getLaunchIntentForPackage(getString(R.string.tailscale))
    findViewById<TextView>(R.id.explication).text = getString(explication(statut, vpn(), installe != null, getSystemService(UserManager::class.java).isManagedProfile), statut)
    findViewById<TextView>(R.id.detail).text = getString(R.string.detail, adresse.toUri().host, raison)
    findViewById<Button>(R.id.tailscale).apply {
      setText(if (installe != null) R.string.tailscale_ouvrir else R.string.tailscale_installer)
      setOnClickListener { lancer(installe ?: Intent(Intent.ACTION_VIEW, "market://details?id=${getString(R.string.tailscale)}".toUri())) }
    }
    attente.isVisible = false
    page.visibility = View.INVISIBLE
    absente.isVisible = true
  }

  private fun vpn() = getSystemService(ConnectivityManager::class.java).run {
    getNetworkCapabilities(activeNetwork)?.hasTransport(NetworkCapabilities.TRANSPORT_VPN) == true
  }

  private fun lancer(intention: Intent) = try {
    startActivity(intention)
  } catch (_: ActivityNotFoundException) {
    Toast.makeText(this, R.string.sans_appli, Toast.LENGTH_LONG).show()
  }

  private inner class Navigation : WebViewClient() {
    override fun shouldOverrideUrlLoading(vue: WebView, demande: WebResourceRequest): Boolean {
      if (!demande.isForMainFrame || adresses.dansLAppli(demande.url.toString())) return false
      if (demande.url.scheme in setOf("https", "http", "mailto")) lancer(Intent(Intent.ACTION_VIEW, demande.url))
      return true
    }

    override fun onPageStarted(vue: WebView, adresse: String, icone: Bitmap?) {
      ratee = false
      enCours = adresse
      horloge.removeCallbacks(tropLong)
      if (!adresses.dansLAppli(adresse)) {
        vue.loadUrl(BuildConfig.TANIERE_URL)
        return
      }
      horloge.postDelayed(tropLong, BuildConfig.TANIERE_APPLI_ATTENTE_SECONDES * 1000)
    }

    override fun onPageCommitVisible(vue: WebView, adresse: String) {
      horloge.removeCallbacks(tropLong)
      if (ratee) return
      attente.isVisible = false
      vue.visibility = View.VISIBLE
    }

    override fun onReceivedError(vue: WebView, demande: WebResourceRequest, erreur: WebResourceError) {
      if (demande.isForMainFrame) montrerAbsente(demande.url.toString(), erreur.description.toString())
    }

    override fun onReceivedHttpError(vue: WebView, demande: WebResourceRequest, reponse: WebResourceResponse) {
      if (demande.isForMainFrame && adresses.deTaniere(demande.url.toString())) montrerAbsente(demande.url.toString(), "HTTP ${reponse.statusCode}", reponse.statusCode)
    }

    override fun onReceivedSslError(vue: WebView, suite: SslErrorHandler, erreur: SslError) {
      suite.cancel()
      if (adresses.dansLAppli(erreur.url)) montrerAbsente(erreur.url, getString(R.string.detail_certificat, erreur.primaryError))
    }

    override fun doUpdateVisitedHistory(vue: WebView, adresse: String, rechargement: Boolean) {
      val precedente = vue.copyBackForwardList().run { getItemAtIndex(currentIndex - 1)?.url }
      retour.isEnabled = vue.canGoBack() && adresses.deTaniere(adresse) == adresses.deTaniere(precedente)
    }

    override fun onRenderProcessGone(vue: WebView, detail: RenderProcessGoneDetail): Boolean {
      recreate()
      return true
    }
  }
}
