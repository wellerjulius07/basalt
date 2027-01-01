package de.basalt.handy

import android.app.PendingIntent
import android.appwidget.AppWidgetManager
import android.appwidget.AppWidgetProvider
import android.content.ComponentName
import android.content.Context
import android.content.Intent
import android.os.Build
import android.util.SizeF
import android.view.View
import android.widget.RemoteViews
import java.time.LocalDate
import java.time.LocalDateTime
import java.time.format.DateTimeFormatter
import java.util.Locale

/** Der Tag auf dem Startbildschirm: groß als Liste zum Abhaken, klein nur das Nächste */
class DayWidget : AppWidgetProvider() {
    override fun onUpdate(c: Context, m: AppWidgetManager, ids: IntArray) {
        Store.refresh(c)
        show(c)
    }

    companion object {
        private fun me(c: Context) = ComponentName(c, DayWidget::class.java)

        fun show(c: Context) {
            val w = AppWidgetManager.getInstance(c)
            if (w.getAppWidgetIds(me(c)).isNotEmpty()) w.updateAppWidget(me(c), views(c, Store.model.value, LocalDateTime.now()))
        }

        fun pin(c: Context): Boolean = AppWidgetManager.getInstance(c).let { it.isRequestPinAppWidgetSupported && it.requestPinAppWidget(me(c), null, null) }

        /** Vorschau mit Beispielen für die Widget-Auswahl, ab Android 15 */
        fun preview(c: Context) {
            if (Build.VERSION.SDK_INT < 35) return
            val d = LocalDate.now()
            val ex = { h: Int, t: String, k: Kind -> Item(d, java.time.LocalTime.of(h, 0), t, k, false, "routine", null, true) }
            runCatching { AppWidgetManager.getInstance(c).setWidgetPreview(me(c), android.appwidget.AppWidgetProviderInfo.WIDGET_CATEGORY_HOME_SCREEN, large(c, Model(linked = true, items = listOf(ex(17, "Training", Kind.TRAINING), ex(19, "Lernen", Kind.LERNEN), ex(21, "Video posten", Kind.CONTENT))), d.atTime(16, 0))) }
        }

        fun views(c: Context, m: Model, now: LocalDateTime) = RemoteViews(mapOf(SizeF(110f, 40f) to small(c, m, now), SizeF(180f, 110f) to large(c, m, now)))

        fun small(c: Context, m: Model, now: LocalDateTime): RemoteViews {
            val v = RemoteViews(c.packageName, R.layout.widget_klein)
            val open = m.today(now.toLocalDate()).filter { it.open }
            val n = m.next(now) ?: open.firstOrNull()
            v.setTextViewText(R.id.text, n?.text ?: if (m.linked) "Alles erledigt" else "Noch nicht verbunden")
            v.setTextViewText(R.id.zeit, listOfNotNull(n?.time?.toString(), if (open.size > 1) "noch ${open.size}" else null).joinToString(" · "))
            v.setOnClickPendingIntent(R.id.log, screen(c, LogActivity::class.java))
            v.setOnClickPendingIntent(android.R.id.background, screen(c, MainActivity::class.java))
            return v
        }

        fun large(c: Context, m: Model, now: LocalDateTime): RemoteViews {
            val d = now.toLocalDate()
            val v = RemoteViews(c.packageName, R.layout.widget)
            v.setTextViewText(R.id.tag, d.format(DateTimeFormatter.ofPattern("EEEE, d. MMMM", Locale.GERMAN)))
            // nur wenn der PC länger weg war: so alt ist, was hier steht
            val old = m.stand?.atZone(java.time.ZoneId.systemDefault())?.toLocalDateTime()?.takeIf { it < now.minusHours(12) }
            v.setTextViewText(R.id.stand, old?.let { "Stand ${Words.day(it.toLocalDate(), d)} ${it.toLocalTime().toString().take(5)}" } ?: "")
            v.setViewVisibility(R.id.stand, if (old == null) View.GONE else View.VISIBLE)
            v.setOnClickPendingIntent(R.id.log, screen(c, LogActivity::class.java))
            v.setOnClickPendingIntent(R.id.tag, screen(c, MainActivity::class.java))
            v.setOnClickPendingIntent(android.R.id.background, screen(c, MainActivity::class.java))
            val open = m.today(d).filter { it.open }
            val b = RemoteViews.RemoteCollectionItems.Builder().setHasStableIds(true).setViewTypeCount(1)
            for (i in open) b.addItem(i.key.hashCode().toLong(), row(c, m, i, d))
            v.setRemoteAdapter(R.id.liste, b.build())
            v.setEmptyView(R.id.liste, R.id.leer)
            val next = m.items.filter { it.day == d.plusDays(1) && it.time != null }.minByOrNull { it.time!! }
            v.setTextViewText(R.id.leer, if (!m.linked) "Noch nicht verbunden" else "Alles erledigt" + (next?.let { "\nMorgen zuerst ${it.time} ${it.text}" } ?: ""))
            // veränderlich, weil jede Zeile ihren Eintrag ergänzt; das Ziel steht fest
            v.setPendingIntentTemplate(R.id.liste, PendingIntent.getBroadcast(c, 0, Intent(c, Events::class.java).setAction("haken"), PendingIntent.FLAG_MUTABLE or PendingIntent.FLAG_UPDATE_CURRENT))
            return v
        }

        fun row(c: Context, m: Model, i: Item, d: LocalDate): RemoteViews {
            val z = RemoteViews(c.packageName, R.layout.zeile)
            val late = i.day < d
            z.setTextViewText(R.id.text, i.text)
            z.setTextViewText(R.id.zeit, if (late) i.day.format(DateTimeFormatter.ofPattern("dd.MM.")) else i.time?.toString() ?: "")
            z.setTextColor(R.id.zeit, c.getColor(if (late) R.color.glut else R.color.leise))
            if (m.canTick(i, d)) {
                z.setImageViewResource(R.id.haken, R.drawable.offen)
                z.setContentDescription(R.id.haken, "${i.text} erledigt")
                z.setOnClickFillInIntent(R.id.haken, Intent().putExtra("key", i.key))
            } else {
                z.setImageViewResource(R.id.haken, R.drawable.punkt)
                z.setViewVisibility(R.id.haken, View.VISIBLE)
            }
            return z
        }
    }
}

/** Vier Knöpfe: ein Tipp öffnet das Eingabefeld gleich mit der richtigen Art */
class QuickWidget : AppWidgetProvider() {
    override fun onUpdate(c: Context, m: AppWidgetManager, ids: IntArray) = m.updateAppWidget(ids, views(c))

    companion object {
        fun views(c: Context): RemoteViews {
            val v = RemoteViews(c.packageName, R.layout.widget_schnell)
            for ((id, k) in listOf(R.id.a to Kind.TRAINING, R.id.b to Kind.KAJAK, R.id.c to Kind.GEWICHT, R.id.d to Kind.IDEE)) v.setOnClickPendingIntent(id, screen(c, LogActivity::class.java, if (k == Kind.GEWICHT) "gewicht" else "art-${k.id}"))
            return v
        }
    }
}
