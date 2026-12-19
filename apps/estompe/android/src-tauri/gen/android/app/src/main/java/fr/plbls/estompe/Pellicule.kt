package fr.plbls.estompe

import android.Manifest
import android.app.Activity
import android.app.PendingIntent
import android.app.job.JobInfo
import android.app.job.JobParameters
import android.app.job.JobScheduler
import android.app.job.JobService
import android.content.ComponentName
import android.content.ContentUris
import android.content.ContentValues
import android.content.Context
import android.content.Intent
import android.content.IntentSender
import android.content.pm.PackageManager
import android.database.sqlite.SQLiteDatabase
import android.database.sqlite.SQLiteOpenHelper
import android.net.Uri
import android.os.Build
import android.provider.MediaStore
import android.provider.Settings
import androidx.core.app.NotificationCompat
import androidx.core.app.NotificationManagerCompat
import org.json.JSONArray
import org.json.JSONException
import org.json.JSONObject
import java.io.IOException
import java.io.InputStream
import java.net.HttpURLConnection
import java.net.URL
import java.security.MessageDigest
import java.util.UUID
import java.util.concurrent.ConcurrentHashMap
import java.util.concurrent.atomic.AtomicBoolean
import kotlin.concurrent.thread

class PelliculeReglages(context: Context) {
  private val p = context.applicationContext.getSharedPreferences("pellicule", Context.MODE_PRIVATE)

  var actif: Boolean
    get() = p.getBoolean("actif", false)
    set(v) { p.edit().putBoolean("actif", v).apply() }
  var wifi: Boolean
    get() = p.getBoolean("wifi", true)
    set(v) { p.edit().putBoolean("wifi", v).apply() }
  var dossiers: Set<String>?
    get() = p.getStringSet("dossiers", null)?.toSet()
    set(v) { p.edit().apply { if (v == null) remove("dossiers") else putStringSet("dossiers", v) }.apply() }
  val appareil: String
    get() = p.getString("appareil", null) ?: UUID.randomUUID().toString().also { p.edit().putString("appareil", it).apply() }
  var revision: Long
    get() = p.getLong("revision", 0)
    set(v) { p.edit().putLong("revision", v).apply() }
  var derniere: Long
    get() = p.getLong("derniere", 0)
    set(v) { p.edit().putLong("derniere", v).apply() }
  var erreur: String
    get() = p.getString("erreur", "").orEmpty()
    set(v) { p.edit().putString("erreur", v).apply() }
  var aConfirmer: Set<String>
    get() = p.getStringSet("aConfirmer", null)?.toSet().orEmpty()
    set(v) { p.edit().putStringSet("aConfirmer", v).apply() }
  var aEffacer: Set<String>
    get() = p.getStringSet("aEffacer", null)?.toSet().orEmpty()
    set(v) { p.edit().putStringSet("aEffacer", v).apply() }
}

class PelliculeBase(context: Context) : SQLiteOpenHelper(context.applicationContext, "pellicule.db", null, 1) {
  override fun onCreate(db: SQLiteDatabase) {
    db.execSQL("CREATE TABLE envoyes (source TEXT PRIMARY KEY, media TEXT NOT NULL, video INTEGER NOT NULL)")
  }

  override fun onUpgrade(db: SQLiteDatabase, ancienne: Int, nouvelle: Int) {}

  fun envoyes(): Map<String, Boolean> = readableDatabase.rawQuery("SELECT source, video FROM envoyes", null).use { c ->
    val m = HashMap<String, Boolean>(c.count)
    while (c.moveToNext()) m[c.getString(0)] = c.getInt(1) == 1
    m
  }

  fun nombre(): Long = readableDatabase.compileStatement("SELECT count(*) FROM envoyes").simpleQueryForLong()

  fun ajouter(source: String, media: String, video: Boolean) {
    writableDatabase.insertWithOnConflict("envoyes", null, ContentValues().apply {
      put("source", source)
      put("media", media)
      put("video", if (video) 1 else 0)
    }, SQLiteDatabase.CONFLICT_REPLACE)
  }

  fun retirer(sources: Collection<String>) {
    val db = writableDatabase
    db.beginTransaction()
    try {
      for (s in sources) db.delete("envoyes", "source = ?", arrayOf(s))
      db.setTransactionSuccessful()
    } finally {
      db.endTransaction()
    }
  }
}

object Pellicule {
  const val JOB_CONTENU = 7101
  const val JOB_PERIODE = 7102
  const val JOB_MAINTENANT = 7103
  private const val NOTIF_CONFIRMER = 7110
  private const val NOTIF_EFFACER = 7111
  private const val PARTIEL = "android.permission.READ_MEDIA_VISUAL_USER_SELECTED"

  val occupe = AtomicBoolean(false)
  @Volatile var restants = 0
  @Volatile var fichier = ""
  @Volatile private var demandeEnCours = false

  fun disponible() = BuildConfig.PELLICULE_URL.isNotEmpty()

  private fun lecture(): List<String> = when {
    Build.VERSION.SDK_INT >= 33 -> listOf(Manifest.permission.READ_MEDIA_IMAGES, Manifest.permission.READ_MEDIA_VIDEO)
    else -> listOf(Manifest.permission.READ_EXTERNAL_STORAGE)
  }

  private fun accorde(ctx: Context, p: String) = ctx.checkSelfPermission(p) == PackageManager.PERMISSION_GRANTED

  fun acces(ctx: Context): String = when {
    lecture().all { accorde(ctx, it) } -> "ok"
    Build.VERSION.SDK_INT >= 34 && accorde(ctx, PARTIEL) -> "partiel"
    else -> "non"
  }

  fun demanderAcces(activity: Activity) {
    val p = lecture().toMutableList()
    if (Build.VERSION.SDK_INT >= 29) p.add(Manifest.permission.ACCESS_MEDIA_LOCATION)
    if (Build.VERSION.SDK_INT >= 33) p.add(Manifest.permission.POST_NOTIFICATIONS)
    activity.runOnUiThread { activity.requestPermissions(p.toTypedArray(), 7120) }
  }

  fun gestion(ctx: Context) = Build.VERSION.SDK_INT >= 31 && MediaStore.canManageMedia(ctx)

  fun demanderGestion(activity: Activity) {
    if (Build.VERSION.SDK_INT < 31) return
    activity.runOnUiThread { activity.startActivity(Intent(Settings.ACTION_REQUEST_MANAGE_MEDIA, Uri.parse("package:${activity.packageName}"))) }
  }

  private fun collection(video: Boolean): Uri = if (video) MediaStore.Video.Media.EXTERNAL_CONTENT_URI else MediaStore.Images.Media.EXTERNAL_CONTENT_URI

  fun uri(id: String, video: Boolean): Uri = ContentUris.withAppendedId(collection(video), id.toLong())

  fun locaux(ctx: Context): List<Local>? {
    val colonnes = arrayOf("_id", "_display_name", "mime_type", "_size", "datetaken", "date_added", "bucket_id", "bucket_display_name")
    val r = ArrayList<Local>()
    for (video in listOf(false, true)) {
      val c = try { ctx.contentResolver.query(collection(video), colonnes, null, null, null) } catch (e: SecurityException) { null } ?: return null
      c.use {
        while (it.moveToNext()) {
          val pris = it.getLong(4).takeIf { t -> t > 0 } ?: (it.getLong(5) * 1000)
          r.add(Local(it.getLong(0).toString(), it.getString(1).orEmpty(), it.getString(2).orEmpty(), it.getLong(3), pris, video, it.getString(6).orEmpty(), it.getString(7).orEmpty()))
        }
      }
    }
    return r
  }

  fun ouvrir(ctx: Context, l: Local): InputStream? {
    var u = uri(l.id, l.video)
    if (Build.VERSION.SDK_INT >= 29 && accorde(ctx, Manifest.permission.ACCESS_MEDIA_LOCATION)) u = MediaStore.setRequireOriginal(u)
    return try { ctx.contentResolver.openInputStream(u) } catch (e: Exception) { null }
  }

  private fun scheduler(ctx: Context) = ctx.getSystemService(JobScheduler::class.java)

  private fun job(ctx: Context, id: Int, r: PelliculeReglages) = JobInfo.Builder(id, ComponentName(ctx, PelliculeJob::class.java))
    .setRequiredNetworkType(if (r.wifi) JobInfo.NETWORK_TYPE_UNMETERED else JobInfo.NETWORK_TYPE_ANY)

  fun planifier(ctx: Context) {
    val js = scheduler(ctx)
    val r = PelliculeReglages(ctx)
    if (!r.actif || !disponible()) {
      listOf(JOB_CONTENU, JOB_PERIODE, JOB_MAINTENANT).forEach { js.cancel(it) }
      return
    }
    js.schedule(job(ctx, JOB_PERIODE, r).setPeriodic(3_600_000).setPersisted(true).build())
    planifierContenu(ctx)
  }

  fun planifierContenu(ctx: Context) {
    val r = PelliculeReglages(ctx)
    if (!r.actif || !disponible()) return
    val d = JobInfo.TriggerContentUri.FLAG_NOTIFY_FOR_DESCENDANTS
    scheduler(ctx).schedule(job(ctx, JOB_CONTENU, r)
      .addTriggerContentUri(JobInfo.TriggerContentUri(MediaStore.Images.Media.EXTERNAL_CONTENT_URI, d))
      .addTriggerContentUri(JobInfo.TriggerContentUri(MediaStore.Video.Media.EXTERNAL_CONTENT_URI, d))
      .setTriggerContentUpdateDelay(5_000).setTriggerContentMaxDelay(60_000).build())
  }

  fun assurer(ctx: Context) {
    if (!PelliculeReglages(ctx).actif || !disponible()) return
    val js = scheduler(ctx)
    if (js.getPendingJob(JOB_PERIODE) == null) planifier(ctx)
    else if (js.getPendingJob(JOB_CONTENU) == null && !occupe.get()) planifierContenu(ctx)
  }

  fun lancer(ctx: Context) {
    val r = PelliculeReglages(ctx)
    if (!r.actif || !disponible()) return
    scheduler(ctx).schedule(job(ctx, JOB_MAINTENANT, r).build())
  }

  fun etat(ctx: Context): JSONObject {
    val r = PelliculeReglages(ctx)
    return JSONObject().put("disponible", disponible()).put("actif", r.actif).put("wifi", r.wifi)
      .put("dossiers", r.dossiers?.let { JSONArray(it.sorted()) } ?: JSONObject.NULL)
      .put("acces", acces(ctx)).put("gestion", gestion(ctx)).put("gestionPossible", Build.VERSION.SDK_INT >= 31)
      .put("enCours", occupe.get()).put("restants", restants).put("fichier", fichier)
      .put("envoyes", PelliculeBase(ctx).nombre()).put("derniere", r.derniere).put("erreur", r.erreur)
      .put("aConfirmer", r.aConfirmer.size).put("aEffacer", r.aEffacer.size)
  }

  fun dossiers(ctx: Context): JSONArray {
    val l = (if (acces(ctx) == "ok") locaux(ctx) else null).orEmpty()
    return JSONArray(l.groupBy { it.dossier }.map { (id, m) ->
      JSONObject().put("id", id).put("label", m.first().nomDossier).put("nombre", m.size).put("parDefaut", PelliculeLogique.parDefaut(m.first().nomDossier))
    }.sortedByDescending { it.getInt("nombre") })
  }

  fun enregistrer(ctx: Context, json: String) {
    val j = try { JSONObject(json) } catch (e: JSONException) { return }
    val r = PelliculeReglages(ctx)
    r.actif = j.optBoolean("actif", r.actif)
    r.wifi = j.optBoolean("wifi", r.wifi)
    if (j.has("dossiers")) r.dossiers = j.optJSONArray("dossiers")?.let { a -> (0 until a.length()).map { a.getString(it) }.toSet() }
    planifier(ctx)
    if (r.actif) lancer(ctx)
  }

  fun repondre(ctx: Context, confirmer: Boolean) {
    thread {
      if (confirmer) Sauvegarde(ctx.applicationContext) { false }.confirmer()
      else {
        val r = PelliculeReglages(ctx)
        PelliculeBase(ctx).retirer(r.aConfirmer)
        r.aConfirmer = emptySet()
      }
      NotificationManagerCompat.from(ctx).cancel(NOTIF_CONFIRMER)
    }
  }

  fun notifier(ctx: Context, id: Int, titre: String, texte: String) {
    if (Build.VERSION.SDK_INT >= 33 && !accorde(ctx, Manifest.permission.POST_NOTIFICATIONS)) return
    ensureChannels(ctx)
    val ouvrir = PendingIntent.getActivity(ctx, id, Intent(ctx, MainActivity::class.java).addFlags(Intent.FLAG_ACTIVITY_SINGLE_TOP), PendingIntent.FLAG_IMMUTABLE or PendingIntent.FLAG_UPDATE_CURRENT)
    val n = NotificationCompat.Builder(ctx, "pellicule").setSmallIcon(R.drawable.ic_notification).setColor(ctx.getColor(R.color.notification_accent))
      .setContentTitle(titre).setContentText(texte).setStyle(NotificationCompat.BigTextStyle().bigText(texte)).setAutoCancel(true).setContentIntent(ouvrir).build()
    try { NotificationManagerCompat.from(ctx).notify(id, n) } catch (e: SecurityException) { }
  }

  fun notifierConfirmation(ctx: Context, n: Int) = notifier(ctx, NOTIF_CONFIRMER, "$n photos et vidéos supprimées du téléphone",
    "Pellicule attend ton accord pour les mettre aussi à sa corbeille : Paramètres › Sauvegarde des photos.")

  fun notifierEffacement(ctx: Context, n: Int) = notifier(ctx, NOTIF_EFFACER, "$n photos et vidéos supprimées dans Pellicule",
    "Ouvre l'app pour les retirer aussi du téléphone.")

  fun corbeilleTelephone(activity: Activity, lancer: (IntentSender) -> Unit) {
    if (Build.VERSION.SDK_INT < 30 || demandeEnCours) return
    val ctx = activity.applicationContext
    thread {
      val r = PelliculeReglages(ctx)
      val ids = r.aEffacer
      if (ids.isEmpty() || acces(ctx) != "ok") return@thread
      val types = PelliculeBase(ctx).envoyes()
      val presents = locaux(ctx)?.map { it.id }?.toSet() ?: return@thread
      val uris = ids.filter { it in presents && it in types }.map { uri(it, types.getValue(it)) }
      if (uris.isEmpty()) {
        r.aEffacer = emptySet()
        return@thread
      }
      val pi = try { MediaStore.createTrashRequest(ctx.contentResolver, uris, true) } catch (e: Exception) { return@thread }
      demandeEnCours = true
      activity.runOnUiThread {
        try { lancer(pi.intentSender) } catch (e: Exception) { demandeEnCours = false }
      }
      NotificationManagerCompat.from(ctx).cancel(NOTIF_EFFACER)
    }
  }

  fun corbeilleTraitee(ctx: Context) {
    demandeEnCours = false
    PelliculeReglages(ctx).aEffacer = emptySet()
  }
}

class PelliculeJob : JobService() {
  private val arrets = ConcurrentHashMap<Int, Boolean>()

  override fun onStartJob(params: JobParameters): Boolean {
    if (!Pellicule.occupe.compareAndSet(false, true)) return false
    val id = params.jobId
    arrets[id] = false
    thread {
      try {
        Sauvegarde(applicationContext) { arrets[id] == true }.executer()
      } finally {
        Pellicule.occupe.set(false)
        Pellicule.restants = 0
        Pellicule.fichier = ""
        val arrete = arrets.remove(id) == true
        if (!arrete) jobFinished(params, false)
        Pellicule.planifierContenu(applicationContext)
      }
    }
    return true
  }

  override fun onStopJob(params: JobParameters): Boolean {
    arrets[params.jobId] = true
    return params.jobId != Pellicule.JOB_CONTENU
  }
}

class Sauvegarde(private val ctx: Context, private val arret: () -> Boolean) {
  private val r = PelliculeReglages(ctx)
  private val base = PelliculeBase(ctx)
  private var jeton: String? = null

  private fun renouveler(): String? =
    Session(ctx).renouveler().takeIf { it.optInt("status") == 200 }?.optString("access_token")?.takeIf { it.isNotEmpty() }.also { jeton = it }

  private fun appel(methode: String, chemin: String, corps: ByteArray? = null, longueur: Int = corps?.size ?: 0, type: String = "application/json"): Pair<Int, String> {
    for (essai in 0..1) {
      val j = (if (essai == 0) jeton else null) ?: renouveler() ?: return 401 to ""
      val c = URL(BuildConfig.PELLICULE_URL + chemin).openConnection() as HttpURLConnection
      try {
        c.requestMethod = methode
        c.connectTimeout = 20_000
        c.readTimeout = 120_000
        c.setRequestProperty("Authorization", "Bearer $j")
        if (corps != null) {
          c.doOutput = true
          c.setRequestProperty("Content-Type", type)
          c.setFixedLengthStreamingMode(longueur)
          c.outputStream.use { it.write(corps, 0, longueur) }
        }
        val code = c.responseCode
        val texte = (if (code < 400) c.inputStream else c.errorStream)?.bufferedReader()?.use { it.readText() }.orEmpty()
        if (code == 401 && essai == 0) continue
        return code to texte
      } finally {
        c.disconnect()
      }
    }
    return 401 to ""
  }

  private fun json(o: JSONObject) = o.toString().toByteArray()

  private fun message(code: Int, texte: String) = try { JSONObject(texte).optString("message") } catch (e: JSONException) { "" }.ifEmpty { "Le serveur de Pellicule a répondu $code." }

  fun executer() {
    if (!Pellicule.disponible() || !r.actif) return
    if (Pellicule.acces(ctx) != "ok") {
      r.erreur = "Autorise l'accès à toutes les photos et vidéos."
      return
    }
    try {
      val (code, texte) = appel("GET", "/me")
      if (code == 401) {
        r.erreur = "Connecte-toi dans l'app pour sauvegarder tes photos."
        return
      }
      val acces = code == 200 && try { JSONObject(texte).optJSONObject("permissions")?.optBoolean("access") == true } catch (e: JSONException) { false }
      if (!acces) {
        r.erreur = if (code == 200 || code == 403) "Ton compte n'a pas accès à Pellicule." else message(code, texte)
        return
      }
      r.erreur = ""
      synchroniser()
      signalerDisparus()
      envoyer()
      if (!arret() && r.erreur.isEmpty()) r.derniere = System.currentTimeMillis()
    } catch (e: IOException) {
      r.erreur = "Réseau indisponible : nouvel essai plus tard."
    } catch (e: JSONException) {
      r.erreur = "Réponse inattendue du serveur de Pellicule."
    }
  }

  private fun chaine(o: JSONObject, k: String) = if (o.isNull(k)) "" else o.optString(k)

  private fun synchroniser() {
    var depuis = r.revision
    val envoyes = base.envoyes().keys
    var effacer = r.aEffacer
    do {
      val (code, texte) = appel("GET", "/sync?since=$depuis")
      if (code != 200) return
      val j = JSONObject(texte)
      val a = j.getJSONArray("media")
      val changements = (0 until a.length()).map { a.getJSONObject(it) }.map { Changement(chaine(it, "source_id"), chaine(it, "device"), !it.isNull("deleted_at")) }
      effacer = PelliculeLogique.aEffacer(effacer, changements, r.appareil, envoyes)
      depuis = j.optLong("revision", depuis)
    } while (j.optBoolean("more") && !arret())
    val nouveaux = effacer - r.aEffacer
    r.aEffacer = effacer
    r.revision = depuis
    if (nouveaux.isNotEmpty()) Pellicule.notifierEffacement(ctx, effacer.size)
  }

  private fun signalerDisparus() {
    val presents = Pellicule.locaux(ctx)?.map { it.id }?.toSet() ?: return
    val disparus = PelliculeLogique.disparus(base.envoyes().keys, presents)
    if (disparus.isNotEmpty()) retirer(disparus, false)
  }

  fun confirmer() {
    val ids = r.aConfirmer.toList()
    if (ids.isEmpty()) return
    try { retirer(ids, true) } catch (e: IOException) { r.erreur = "Réseau indisponible : nouvel essai plus tard." }
  }

  private fun retirer(ids: List<String>, confirme: Boolean) {
    for (lot in ids.chunked(10_000)) {
      val (code, texte) = appel("POST", "/devices/${r.appareil}/removed", json(JSONObject().put("source_ids", JSONArray(lot)).put("confirm", confirme)))
      if (code == 409) {
        val avant = r.aConfirmer
        r.aConfirmer = ids.toSet()
        if (avant != r.aConfirmer) Pellicule.notifierConfirmation(ctx, ids.size)
        return
      }
      if (code !in 200..299) {
        r.erreur = message(code, texte)
        return
      }
      base.retirer(lot)
    }
    r.aConfirmer = emptySet()
  }

  private fun envoyer() {
    val choix = r.dossiers
    val locaux = Pellicule.locaux(ctx) ?: return
    val retenus = locaux.filter { (if (choix == null) PelliculeLogique.parDefaut(it.nomDossier) else it.dossier in choix) && PelliculeLogique.typeDe(it.nom, it.type) != null }
    val file = PelliculeLogique.aEnvoyer(retenus, base.envoyes().keys)
    Pellicule.restants = file.size
    for (l in file) {
      if (arret()) return
      Pellicule.fichier = l.nom
      envoyerUn(l)
      Pellicule.restants = Pellicule.restants - 1
    }
  }

  private fun empreinte(l: Local): Pair<String, Long>? {
    val md = MessageDigest.getInstance("SHA-256")
    var n = 0L
    val f = Pellicule.ouvrir(ctx, l) ?: return null
    f.use {
      val b = ByteArray(1 shl 20)
      while (true) {
        if (arret()) return null
        val k = it.read(b)
        if (k < 0) break
        md.update(b, 0, k)
        n += k
      }
    }
    return PelliculeLogique.hex(md.digest()) to n
  }

  private fun sauter(f: InputStream, n: Long): Boolean {
    var reste = n
    while (reste > 0) {
      val k = f.skip(reste)
      if (k > 0) reste -= k else if (f.read() < 0) return false else reste--
    }
    return true
  }

  private fun remplir(f: InputStream, b: ByteArray): Int {
    var n = 0
    while (n < b.size) {
      val k = f.read(b, n, b.size - n)
      if (k < 0) break
      n += k
    }
    return n
  }

  private fun envoyerUn(l: Local) {
    val type = PelliculeLogique.typeDe(l.nom, l.type) ?: return
    val (sha, taille) = empreinte(l) ?: return
    val annonce = JSONObject().put("sha256", sha).put("name", l.nom).put("size", taille).put("type", type).put("device", r.appareil).put("source_id", l.id)
    PelliculeLogique.dateIso(l.prisLe)?.let { annonce.put("taken_at", it) }
    val (code, texte) = appel("POST", "/uploads", json(annonce))
    if (code !in 200..299) {
      r.erreur = "${l.nom} : ${message(code, texte)}"
      return
    }
    val j = JSONObject(texte)
    j.optJSONObject("media")?.let {
      base.ajouter(l.id, it.getString("id"), l.video)
      return
    }
    val envoi = j.getJSONObject("upload")
    val id = envoi.getString("id")
    var position = envoi.getLong("offset")
    val f = Pellicule.ouvrir(ctx, l) ?: return
    f.use {
      if (!sauter(it, position)) return
      val tampon = ByteArray(PelliculeLogique.MORCEAU)
      while (position < taille) {
        if (arret()) return
        val n = remplir(it, tampon)
        if (n <= 0) return
        val (c, t) = appel("PUT", "/uploads/$id?offset=$position", tampon, n, "application/octet-stream")
        if (c !in 200..299) {
          if (c != 409) r.erreur = "${l.nom} : ${message(c, t)}"
          return
        }
        position = JSONObject(t).getLong("offset")
      }
    }
    val (c, t) = appel("POST", "/uploads/$id/complete", json(JSONObject()))
    if (c in 200..299) base.ajouter(l.id, JSONObject(t).getString("id"), l.video)
    else r.erreur = "${l.nom} : ${message(c, t)}"
  }
}
