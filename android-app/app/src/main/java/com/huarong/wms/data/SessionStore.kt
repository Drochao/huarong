package com.huarong.wms.data

import android.content.Context
import java.security.SecureRandom

/**
 * 本机会话与设备信息。口令永不落盘。
 * 会话 Cookie 与 CSRF token 来自后台登录响应，退出登录时一并清除。
 */
class SessionStore(context: Context) {

    private val prefs = context.getSharedPreferences("huarong_wms_session", Context.MODE_PRIVATE)

    var baseUrl: String
        get() = prefs.getString(KEY_BASE_URL, DEFAULT_BASE_URL) ?: DEFAULT_BASE_URL
        set(value) = prefs.edit().putString(KEY_BASE_URL, value.trim()).apply()

    var username: String
        get() = prefs.getString(KEY_USERNAME, "") ?: ""
        set(value) = prefs.edit().putString(KEY_USERNAME, value).apply()

    var cookies: String
        get() = prefs.getString(KEY_COOKIES, "") ?: ""
        set(value) = prefs.edit().putString(KEY_COOKIES, value).apply()

    var csrfToken: String
        get() = prefs.getString(KEY_CSRF, "") ?: ""
        set(value) = prefs.edit().putString(KEY_CSRF, value).apply()

    var userJson: String
        get() = prefs.getString(KEY_USER, "") ?: ""
        set(value) = prefs.edit().putString(KEY_USER, value).apply()

    var warehouseId: Long
        get() = prefs.getLong(KEY_WAREHOUSE, 0L)
        set(value) = prefs.edit().putLong(KEY_WAREHOUSE, value).apply()

    /** 后台暂无设备绑定/注册接口，本机生成并持久化设备码，仅用于展示与排查。 */
    val deviceCode: String
        get() {
            val saved = prefs.getString(KEY_DEVICE, "") ?: ""
            if (saved.isNotEmpty()) return saved
            val code = "HR-" + buildString {
                val random = SecureRandom()
                val chars = "0123456789ABCDEF"
                repeat(6) { append(chars[random.nextInt(chars.length)]) }
            }
            prefs.edit().putString(KEY_DEVICE, code).apply()
            return code
        }

    val hasSession: Boolean get() = cookies.isNotEmpty() && csrfToken.isNotEmpty()

    fun saveLogin(baseUrl: String, username: String, cookies: String, csrf: String, userJson: String) {
        prefs.edit()
            .putString(KEY_BASE_URL, baseUrl.trim())
            .putString(KEY_USERNAME, username)
            .putString(KEY_COOKIES, cookies)
            .putString(KEY_CSRF, csrf)
            .putString(KEY_USER, userJson)
            .apply()
    }

    fun clearSession() {
        prefs.edit()
            .remove(KEY_COOKIES)
            .remove(KEY_CSRF)
            .remove(KEY_USER)
            .apply()
    }

    companion object {
        const val DEFAULT_BASE_URL = "http://47.106.204.96"

        private const val KEY_BASE_URL = "base_url"
        private const val KEY_USERNAME = "username"
        private const val KEY_COOKIES = "cookies"
        private const val KEY_CSRF = "csrf"
        private const val KEY_USER = "user"
        private const val KEY_DEVICE = "device_code"
        private const val KEY_WAREHOUSE = "warehouse_id"
    }
}
