package fr.plbls.virage

import android.app.AlertDialog
import android.widget.TextView

fun AlertDialog.Builder.ouvrir(): AlertDialog = show().apply {
  findViewById<TextView>(android.R.id.message)?.typeface = context.resources.getFont(R.font.instrument)
}
