package com.huarong.wms.data

import android.content.Context
import kotlinx.serialization.json.Json
import java.io.File

class WmsRepository(private val context: Context) {

    private val json = Json {
        prettyPrint = false
        ignoreUnknownKeys = true
        encodeDefaults = true
    }
    private val file = File(context.filesDir, "wms_data.json")

    fun load(): AppData {
        return try {
            if (file.exists()) {
                json.decodeFromString(AppData.serializer(), file.readText())
            } else {
                SeedData.newAppData().also { save(it) }
            }
        } catch (e: Exception) {
            SeedData.newAppData().also { save(it) }
        }
    }

    fun save(data: AppData) {
        try {
            file.writeText(json.encodeToString(AppData.serializer(), data))
        } catch (_: Exception) {
        }
    }

    fun reset(): AppData {
        val data = SeedData.newAppData()
        save(data)
        return data
    }
}
