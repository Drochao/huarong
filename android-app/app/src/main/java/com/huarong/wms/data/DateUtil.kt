package com.huarong.wms.data

import java.text.SimpleDateFormat
import java.util.Calendar
import java.util.Date
import java.util.Locale

object DateUtil {
    private val fmt = SimpleDateFormat("yyyy-MM-dd", Locale.CHINA)

    fun today(): String = fmt.format(Date())

    fun parse(date: String): Date = fmt.parse(date) ?: Date()

    fun addDays(date: String, n: Int): String {
        val c = Calendar.getInstance()
        c.time = parse(date)
        c.add(Calendar.DAY_OF_MONTH, n)
        return fmt.format(c.time)
    }

    fun daysBetween(a: String, b: String): Int {
        val ms = parse(a).time - parse(b).time
        return Math.round(ms / 86400000.0).toInt()
    }

    fun weekdayCn(date: String): String {
        val c = Calendar.getInstance()
        c.time = parse(date)
        return when (c.get(Calendar.DAY_OF_WEEK)) {
            Calendar.MONDAY -> "星期一"
            Calendar.TUESDAY -> "星期二"
            Calendar.WEDNESDAY -> "星期三"
            Calendar.THURSDAY -> "星期四"
            Calendar.FRIDAY -> "星期五"
            Calendar.SATURDAY -> "星期六"
            else -> "星期日"
        }
    }

    fun nowTime(): String {
        val c = Calendar.getInstance()
        return String.format(Locale.CHINA, "%02d:%02d", c.get(Calendar.HOUR_OF_DAY), c.get(Calendar.MINUTE))
    }

    fun nowDateTime(): String {
        return today() + " " + nowTime()
    }
}
