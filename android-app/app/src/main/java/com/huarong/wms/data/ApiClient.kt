package com.huarong.wms.data

import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.withContext
import kotlinx.serialization.json.Json
import java.net.HttpURLConnection
import java.net.URL
import java.net.URLEncoder

class ApiException(
    val status: Int,
    val code: String,
    override val message: String
) : Exception(message) {
    val unauthorized: Boolean get() = status == 401
}

/**
 * 生产后台 HTTP 客户端。
 *
 * 鉴权：登录响应下发 HttpOnly 会话 Cookie + CSRF token（双提交），
 * 这里自行保存 Cookie 并在写请求带 `X-CSRF-Token`。不引入额外网络库，
 * 使用 JDK 的 HttpURLConnection，便于离线构建。
 */
class ApiClient(private val store: SessionStore) {

    private val json = Json {
        ignoreUnknownKeys = true
        encodeDefaults = true
    }

    val baseUrl: String get() = store.baseUrl.trimEnd('/')

    /* ---------- 鉴权 ---------- */

    suspend fun login(baseUrl: String, username: String, password: String): LoginResponse =
        withContext(Dispatchers.IO) {
            val normalized = normalizeBase(baseUrl)
            val body = json.encodeToString(LoginRequest.serializer(), LoginRequest(username, password))
            val text = execute(normalized, "POST", "/api/v1/auth/login", body, withCsrf = false)
            val response = json.decodeFromString(LoginResponse.serializer(), text)
            store.saveLogin(
                baseUrl = normalized,
                username = username,
                cookies = store.cookies,
                csrf = response.csrfToken,
                userJson = json.encodeToString(UserView.serializer(), response.user)
            )
            response
        }

    suspend fun me(): UserView = withContext(Dispatchers.IO) {
        val text = execute(baseUrl, "GET", "/api/v1/auth/me", null, withCsrf = false)
        json.decodeFromString(MeResponse.serializer(), text).user
    }

    suspend fun logout() = withContext(Dispatchers.IO) {
        try {
            execute(baseUrl, "POST", "/api/v1/auth/logout", null, withCsrf = true)
        } finally {
            store.clearSession()
        }
    }

    /* ---------- 基础资料 ---------- */

    suspend fun dashboard(): DashboardSummary = get("/api/v1/dashboard/summary")

    suspend fun customers(): List<Customer> =
        get<Page<Customer>>("/api/v1/customers?page=1&pageSize=100").items

    suspend fun products(): List<Product> =
        get<Page<Product>>("/api/v1/products?page=1&pageSize=100").items

    suspend fun warehouses(): List<Warehouse> =
        get<Page<Warehouse>>("/api/v1/warehouses?page=1&pageSize=100").items

    suspend fun rates(customerId: Long): List<CustomerRate> =
        get("/api/v1/customers/$customerId/rates")

    suspend fun slots(warehouseId: Long): List<Slot> =
        get("/api/v1/warehouses/$warehouseId/slots")

    /* ---------- 库存与单据 ---------- */

    suspend fun stock(
        warehouseId: Long?,
        customerId: Long? = null,
        keyword: String = "",
        pageSize: Int = 100
    ): StockResponse {
        val query = buildString {
            append("/api/v1/stock?page=1&pageSize=").append(pageSize)
            if (warehouseId != null && warehouseId > 0) append("&warehouseId=").append(warehouseId)
            if (customerId != null && customerId > 0) append("&customerId=").append(customerId)
            if (keyword.isNotBlank()) append("&keyword=").append(enc(keyword.trim()))
        }
        return get(query)
    }

    suspend fun createInbound(request: InboundRequest): Batch =
        post("/api/v1/inbound", json.encodeToString(InboundRequest.serializer(), request))

    suspend fun createOutbound(request: OutboundRequest): Outbound =
        post("/api/v1/outbound", json.encodeToString(OutboundRequest.serializer(), request))

    /* ---------- 内部 ---------- */

    private suspend inline fun <reified T> get(path: String): T = withContext(Dispatchers.IO) {
        val text = execute(baseUrl, "GET", path, null, withCsrf = false)
        json.decodeFromString(text)
    }

    private suspend inline fun <reified T> post(path: String, body: String): T =
        withContext(Dispatchers.IO) {
            val text = execute(baseUrl, "POST", path, body, withCsrf = true)
            json.decodeFromString(text)
        }

    private fun normalizeBase(raw: String): String {
        var value = raw.trim()
        if (value.isEmpty()) value = SessionStore.DEFAULT_BASE_URL
        if (!value.startsWith("http://") && !value.startsWith("https://")) value = "http://$value"
        return value.trimEnd('/')
    }

    private fun execute(
        base: String,
        method: String,
        path: String,
        body: String?,
        withCsrf: Boolean
    ): String {
        val conn = (URL(base + path).openConnection() as HttpURLConnection).apply {
            requestMethod = method
            connectTimeout = 12_000
            readTimeout = 25_000
            instanceFollowRedirects = false
            setRequestProperty("Accept", "application/json")
            setRequestProperty("User-Agent", "HuarongWms-Android/1.1")
            if (store.cookies.isNotEmpty()) setRequestProperty("Cookie", store.cookies)
            if (withCsrf && store.csrfToken.isNotEmpty()) {
                setRequestProperty("X-CSRF-Token", store.csrfToken)
            }
            if (body != null) {
                doOutput = true
                setRequestProperty("Content-Type", "application/json; charset=utf-8")
            }
        }
        try {
            if (body != null) {
                conn.outputStream.use { it.write(body.toByteArray(Charsets.UTF_8)) }
            }
            val status = conn.responseCode
            captureCookies(conn)
            val stream = if (status in 200..299) conn.inputStream else conn.errorStream
            val text = stream?.bufferedReader(Charsets.UTF_8)?.use { it.readText() }.orEmpty()
            if (status !in 200..299) {
                val parsed = runCatching {
                    json.decodeFromString(ApiErrorBody.serializer(), text)
                }.getOrNull()
                throw ApiException(
                    status = status,
                    code = parsed?.code.orEmpty(),
                    message = parsed?.message?.takeIf { it.isNotBlank() }
                        ?: "请求失败（HTTP $status）"
                )
            }
            return text
        } catch (e: ApiException) {
            throw e
        } catch (e: Exception) {
            throw ApiException(0, "NETWORK", "无法连接服务器，请检查网络与服务器地址")
        } finally {
            conn.disconnect()
        }
    }

    private fun captureCookies(conn: HttpURLConnection) {
        val jar = linkedMapOf<String, String>()
        store.cookies.split(';').forEach { part ->
            val pair = part.trim().split('=', limit = 2)
            if (pair.size == 2 && pair[0].isNotEmpty()) jar[pair[0]] = pair[1]
        }
        conn.headerFields.forEach { (key, values) ->
            if (key != null && key.equals("Set-Cookie", ignoreCase = true)) {
                values.orEmpty().forEach { raw ->
                    val pair = raw.substringBefore(';').split('=', limit = 2)
                    if (pair.size == 2 && pair[0].isNotBlank()) {
                        if (pair[1].isEmpty()) jar.remove(pair[0]) else jar[pair[0]] = pair[1]
                    }
                }
            }
        }
        store.cookies = jar.entries.joinToString("; ") { "${it.key}=${it.value}" }
    }

    private fun enc(value: String): String = URLEncoder.encode(value, "UTF-8")
}
